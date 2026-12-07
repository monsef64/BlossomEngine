//! Persistence: stable entity ids, reflection-driven scene save/load and editor settings.
//!
//! Scenes are stored in RON (`assets/scenes/*.blossom`). Every component is written with
//! Bevy's `TypedReflectSerializer`, which means anything registered with `#[derive(Reflect)]
//! #[reflect(Component)]` is saved automatically — including components added by plugins.

use crate::assets::AssetKind;
use bevy::ecs::reflect::{AppTypeRegistry, ReflectComponent};
use bevy::prelude::*;
use bevy::reflect::serde::{ReflectSerializer, TypedReflectDeserializer};
use bevy::reflect::{ReflectFromReflect, TypeRegistration};
use serde::de::DeserializeSeed;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Stable identity that survives save/load, used for parent links and selection restore.
/// Deliberately *not* reflected: the scene document stores ids itself.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SceneUuid(pub Uuid);

impl Default for SceneUuid {
    fn default() -> Self {
        Self(Uuid::new_v4())
    }
}

/// Editor-only entities that must never be saved (gizmo helpers, probe shapes, ...).
#[derive(Component, Clone, Debug, Default, Reflect)]
#[reflect(Component, Default)]
pub struct NotInScene;

/// A serialized component: type path plus RON-encoded reflected value.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedComponent {
    pub type_path: String,
    pub ron: String,
}

/// One saved entity with its hierarchy link expressed through [`SceneUuid`]s.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedEntity {
    pub id: Uuid,
    pub parent: Option<Uuid>,
    pub label: String,
    pub components: Vec<SavedComponent>,
}

/// On-disk scene document.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SceneDocument {
    pub format: u32,
    pub name: String,
    pub entities: Vec<SavedEntity>,
}

impl SceneDocument {
    pub const FORMAT: u32 = 1;

    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format: Self::FORMAT,
            name: name.into(),
            entities: Vec::new(),
        }
    }
}

/// Components that are either runtime-only or owned by the editor.
fn skip_type(registration: &TypeRegistration) -> bool {
    let path = registration.type_info().type_path();
    path.starts_with("bevy_asset::handle::Handle")
        // Hierarchy & identity are represented by the document itself.
        || path.ends_with("hierarchy::ChildOf")
        || path.ends_with("hierarchy::Children")
        || path.ends_with("name::Name")
        || path.ends_with("persistence::SceneUuid")
        // Mesh/material handles are not serializable; they are rebuilt on load from the
        // saved `ShapeParams` + `ProceduralMesh` components.
        || path.ends_with("::Mesh3d")
        || path.contains("MeshMaterial3d")
        || path.ends_with("::ProceduralMesh")
        // Derived/cached transform data.
        || path.ends_with("transform::components::GlobalTransform")
        || path.contains("InheritedVisibility")
        || path.contains("ViewVisibility")
        || path.contains("bevy_picking")
}

/// Collects an entity and all of its descendants into `out`, depth-first.
pub fn collect_tree(world: &World, entity: Entity, out: &mut Vec<Entity>) {
    out.push(entity);
    if let Some(children) = world.get::<Children>(entity) {
        for child in children.iter().copied().collect::<Vec<_>>() {
            collect_tree(world, child, out);
        }
    }
}

/// Outliner roots: no parent and not editor-only.
pub fn outliner_roots(world: &World) -> Vec<Entity> {
    let mut out = Vec::new();
    // `query_filtered` needs `&mut World`; a manual scan keeps this signature `&World`.
    let mut entities = world.iter_entities().collect::<Vec<_>>();
    entities.sort_by_key(|e| e.id().index());
    for entity_ref in entities {
        if entity_ref.contains::<NotInScene>()
            || entity_ref.contains::<ChildOf>()
            || entity_ref.contains::<crate::camera::EditorCameraTag>()
        {
            continue;
        }
        out.push(entity_ref.id());
    }
    out
}

/// Serializes an entity and its subtree into `doc`, depth-first (parents first).
pub fn serialize_subtree(world: &World, root: Entity, doc: &mut SceneDocument) {
    let mut stack: Vec<(Entity, Option<Uuid>)> = vec![(root, None)];
    while let Some((entity, parent)) = stack.pop() {
        let Ok(entity_ref) = world.get_entity(entity) else {
            continue;
        };
        if entity_ref.contains::<NotInScene>()
            || entity_ref.contains::<crate::camera::EditorCameraTag>()
        {
            continue;
        }
        let id = entity_ref
            .get::<SceneUuid>()
            .map(|u| u.0)
            .unwrap_or_else(Uuid::new_v4);
        let label = entity_ref
            .get::<Name>()
            .map(|n| n.as_str().to_string())
            .unwrap_or_else(|| format!("Entity {}", entity.index()));

        let mut components = Vec::new();
        {
            // Clone the registry handle (an `Arc`) so the read guard does not borrow
            // `world` while the loop inserts components below.
            let registry = world.resource::<AppTypeRegistry>().clone();
            let registry = registry.read();
            for registration in registry.type_registry_iter() {
                if skip_type(registration) {
                    continue;
                }
                let Some(reflect_component) = registration.data::<ReflectComponent>() else {
                    continue;
                };
                let Some(value) = reflect_component.reflect(&entity_ref) else {
                    continue;
                };
                let serializer = ReflectSerializer::new(value, &registry);
                if let Ok(ron) = ron::ser::to_string(&serializer) {
                    components.push(SavedComponent {
                        type_path: registration.type_info().type_path().to_string(),
                        ron,
                    });
                }
            }
        }

        doc.entities.push(SavedEntity {
            id,
            parent,
            label,
            components,
        });

        if let Some(children) = entity_ref.get::<Children>() {
            // Reverse so popping yields declaration order.
            for child in children.iter().rev().copied().collect::<Vec<_>>() {
                stack.push((child, Some(id)));
            }
        }
    }
}

/// Instantiates a scene document, returning the root entities it created.
pub fn instantiate(world: &mut World, doc: &SceneDocument) -> Result<Vec<Entity>, String> {
    let mut roots = Vec::new();
    let mut by_uuid: HashMap<Uuid, Entity> = HashMap::new();

    // Records are written depth-first, so parents always appear before children.
    for saved in &doc.entities {
        let entity = world
            .spawn((SceneUuid(saved.id), Name::new(saved.label.clone())))
            .id();

        {
            // Clone the `Arc` handle first: `world.entity_mut(..)` inside the loop needs
            // mutable access, which a live `ReadGuard` borrow would forbid.
            let registry_handle = world.resource::<AppTypeRegistry>().clone();
            let registry = registry_handle.read();
            for component in &saved.components {
                let Some(registration) = registry.get_with_type_path(&component.type_path) else {
                    continue;
                };
                let Some(reflect_component) = registration.data::<ReflectComponent>() else {
                    continue;
                };
                let Some(reflect_from_reflect) = registration.data::<ReflectFromReflect>() else {
                    continue;
                };
                let Ok(mut deserializer) = ron::de::Deserializer::from_str(&component.ron) else {
                    continue;
                };
                let seed = TypedReflectDeserializer::new(registration, &registry);
                let Ok(dynamic) = seed.deserialize(&mut deserializer) else {
                    continue;
                };
                // `from_reflect` yields a concrete `dyn Reflect`; inserting it also runs the
                // component's own `FromReflect` logic instead of a raw field copy.
                let Ok(concrete) = reflect_from_reflect.from_reflect(dynamic.as_reflect()) else {
                    continue;
                };
                let mut entity_mut = world.entity_mut(entity);
                reflect_component.insert(&mut entity_mut, concrete.as_partial_reflect(), &registry);
            }
        }

        // Rebuild the mesh + material handles that were skipped while saving.
        rebuild_render_components(world, entity);

        match saved.parent {
            Some(parent_uuid) => match by_uuid.get(&parent_uuid) {
                Some(parent) => {
                    world.entity_mut(entity).insert(ChildOf(*parent));
                }
                // Orphaned record (torn file): keep it as a root so it stays reachable.
                None => roots.push(entity),
            },
            None => roots.push(entity),
        }
        by_uuid.insert(saved.id, entity);
    }

    Ok(roots)
}

/// Rebuilds `Mesh3d` / `MeshMaterial3d` for procedural entities from their saved shape
/// parameters, so a loaded scene renders exactly like it did when it was saved.
fn rebuild_render_components(world: &mut World, entity: Entity) {
    let params = world.get::<crate::entities::ShapeParams>(entity).copied();
    let material_name = world
        .get::<crate::entities::ProceduralMesh>(entity)
        .map(|procedural| procedural.material.clone());
    let Some(params) = params else {
        return;
    };

    let mesh = {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        meshes.add(params.build_mesh())
    };
    let material = {
        let mut library = world
            .remove_resource::<crate::entities::MeshLibrary>()
            .unwrap_or_default();
        let handle = {
            let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
            library.ensure(&mut materials);
            library
                .material(material_name.as_deref().unwrap_or("Blossom"))
                .or_else(|| library.material("Blossom"))
        };
        world.insert_resource(library);
        handle
    };

    let mut entity_mut = world.entity_mut(entity);
    entity_mut.insert(Mesh3d(mesh));
    if let Some(material) = material {
        entity_mut.insert(MeshMaterial3d(material));
    }
}

/// Read-only snapshot of every scene root.
pub fn snapshot(world: &World, name: &str) -> SceneDocument {
    let mut doc = SceneDocument::new(name);
    for root in outliner_roots(world) {
        serialize_subtree(world, root, &mut doc);
    }
    doc
}

/// Saves the current world to `path` (RON).
pub fn save_scene(world: &World, path: &Path) -> std::io::Result<()> {
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "scene".into());
    let doc = snapshot(world, &name);
    let text = ron::ser::to_string_pretty(&doc, ron::ser::PrettyConfig::default())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)
}

/// Replaces the current scene with the contents of `path`.
pub fn load_scene(world: &mut World, path: &Path) -> Result<SceneDocument, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc: SceneDocument = ron::from_str(&text).map_err(|e| e.to_string())?;
    clear_scene(world);
    instantiate(world, &doc)?;
    Ok(doc)
}

/// Despawns every scene entity (everything except the editor camera).
pub fn clear_scene(world: &mut World) {
    let entities = outliner_roots(world);
    for entity in entities {
        if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
            entity_mut.despawn();
        }
    }
}

/// Deep-copies a set of entities with fresh ids and returns the new roots.
pub fn duplicate(world: &mut World, entities: &[Entity], offset: Vec3) -> Vec<Entity> {
    let mut doc = SceneDocument::new("duplicate");
    for entity in entities {
        if world.get_entity(*entity).is_ok() {
            serialize_subtree(world, *entity, &mut doc);
        }
    }
    assign_fresh_ids(&mut doc);
    match instantiate(world, &doc) {
        Ok(roots) => {
            for root in &roots {
                if let Some(mut transform) = world.get_mut::<Transform>(*root) {
                    transform.translation += offset;
                }
            }
            roots
        }
        Err(_) => Vec::new(),
    }
}

/// Rewrites every id in the document, keeping parent links consistent.
fn assign_fresh_ids(doc: &mut SceneDocument) {
    let remap: HashMap<Uuid, Uuid> = doc
        .entities
        .iter()
        .map(|entity| (entity.id, Uuid::new_v4()))
        .collect();
    for entity in &mut doc.entities {
        entity.id = remap[&entity.id];
        entity.parent = entity.parent.and_then(|parent| remap.get(&parent).copied());
    }
}

/// Editor settings, persisted as JSON next to the project.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EditorSettings {
    pub last_scene: Option<PathBuf>,
    pub theme: String,
    pub panel_sizes: PanelSizesData,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PanelSizesData {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            last_scene: None,
            theme: "Midnight".into(),
            panel_sizes: PanelSizesData {
                left: 248.0,
                right: 330.0,
                bottom: 170.0,
            },
        }
    }
}

impl EditorSettings {
    pub fn load() -> Self {
        let path = settings_path();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let path = settings_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, text);
        }
    }
}

/// Directory that holds `assets/` and the editor settings file.
///
/// The editor can be launched from the workspace root (`cargo run -p blossom-editor`) or
/// from `editor/` (`cargo run`), so resolve the data directory at runtime instead of
/// hard-coding a relative path.
pub fn project_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    if manifest.join("assets").is_dir() {
        return manifest.to_path_buf();
    }
    // Running the binary from the workspace root or from `editor/`.
    for candidate in [Path::new("editor"), Path::new(".")] {
        if candidate.join("assets").is_dir() {
            return candidate.to_path_buf();
        }
    }
    manifest.to_path_buf()
}

/// Where scene files live: `<project>/assets/scenes`.
pub fn scenes_dir() -> PathBuf {
    project_dir().join("assets").join("scenes")
}

fn settings_path() -> PathBuf {
    project_dir().join("assets").join("editor_settings.json")
}

/// Creates the asset directories so the first save always succeeds.
pub fn ensure_project_dirs() {
    let _ = std::fs::create_dir_all(scenes_dir());
}

/// Scans `assets/scenes` for `.blossom` files.
pub fn list_scenes() -> Vec<(String, PathBuf)> {
    let dir = scenes_dir();
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some(AssetKind::Scenes.extension()) {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("scene")
                .to_string();
            out.push((name, path));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Clipboard for copy/paste of entity subtrees.
#[derive(Resource, Default)]
pub struct EntityClipboard {
    pub doc: Option<SceneDocument>,
}

/// Copies entities into a normalized document (roots have no parent).
pub fn copy_to_document(world: &World, entities: &[Entity]) -> SceneDocument {
    let mut doc = SceneDocument::new("clipboard");
    for entity in entities {
        if world.get_entity(*entity).is_ok() {
            serialize_subtree(world, *entity, &mut doc);
        }
    }
    doc
}

/// Pastes a document into the world with fresh ids and a small offset.
pub fn paste_document(world: &mut World, doc: &SceneDocument, offset: Vec3) -> Vec<Entity> {
    let mut doc = doc.clone();
    assign_fresh_ids(&mut doc);
    match instantiate(world, &doc) {
        Ok(roots) => {
            for root in &roots {
                if let Some(mut transform) = world.get_mut::<Transform>(*root) {
                    transform.translation += offset;
                }
            }
            roots
        }
        Err(_) => Vec::new(),
    }
}

/// The document currently open, plus its path (for Ctrl+S).
#[derive(Resource)]
pub struct OpenScene {
    pub name: String,
    pub path: Option<PathBuf>,
    pub modified: bool,
    /// Frames during which [`crate::editor::track_document_changes`] ignores component
    /// changes. Loading or seeding a scene spawns every entity at once, which would
    /// otherwise report the fresh document as modified on the very next frame.
    pub grace_frames: u8,
}

impl Default for OpenScene {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            path: None,
            modified: false,
            grace_frames: 0,
        }
    }
}

