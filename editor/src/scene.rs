//! A cheap, UI-friendly mirror of the Bevy hierarchy.
//!
//! egui needs a tree it can walk while panels are drawn, so once per frame we copy the
//! interesting bits (names, parent links, kinds, visibility) into plain data.

use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::*;
use std::collections::HashMap;

use crate::core::Selection;
use crate::persistence::NotInScene;

/// Broad entity category, used for outliner icons and inspector defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Empty,
    Camera,
    Mesh,
    Light,
    Group,
    Other,
}

impl EntityKind {
    pub fn icon(self) -> &'static str {
        match self {
            EntityKind::Empty => "◇",
            EntityKind::Camera => "▣",
            EntityKind::Mesh => "◈",
            EntityKind::Light => "☀",
            EntityKind::Group => "▤",
            EntityKind::Other => "•",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EntityKind::Empty => "Empty",
            EntityKind::Camera => "Camera",
            EntityKind::Mesh => "Mesh",
            EntityKind::Light => "Light",
            EntityKind::Group => "Group",
            EntityKind::Other => "Other",
        }
    }
}

/// One row in the outliner.
#[derive(Debug, Clone)]
pub struct SceneNode {
    pub entity: Entity,
    pub name: String,
    pub kind: EntityKind,
    pub parent: Option<Entity>,
    pub children: Vec<Entity>,
    pub visible: bool,
    pub depth: usize,
    /// True when the entity is part of the saved scene (not an editor helper).
    pub in_scene: bool,
}

/// Flat + tree representation of the world, rebuilt once per frame.
#[derive(Resource, Default)]
pub struct SceneGraph {
    pub nodes: HashMap<Entity, SceneNode>,
    pub roots: Vec<Entity>,
    /// Depth-first flattened order used by the outliner.
    pub flattened: Vec<Entity>,
    /// Cached translations, so the minimap and overlays can draw without a world query.
    pub positions: HashMap<Entity, Vec3>,
    pub revision: u64,
}

impl SceneGraph {
    pub fn get(&self, entity: Entity) -> Option<&SceneNode> {
        self.nodes.get(&entity)
    }

    pub fn name(&self, entity: Entity) -> String {
        self.nodes
            .get(&entity)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| format!("Entity {}", entity.index()))
    }

    /// Every entity in the graph, depth first.
    pub fn all_entities(&self) -> Vec<Entity> {
        let mut out = Vec::new();
        for root in &self.roots {
            self.collect(*root, &mut out);
        }
        out
    }

    fn collect(&self, entity: Entity, out: &mut Vec<Entity>) {
        if let Some(node) = self.nodes.get(&entity) {
            out.push(entity);
            for child in &node.children {
                self.collect(*child, out);
            }
        }
    }

    /// Total number of nodes, handy for the status bar.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// Transient UI state for the outliner (inline rename, drag & drop, filters).
#[derive(Resource, Default)]
pub struct ScratchScene {
    pub renaming: Option<Entity>,
    pub rename_buffer: String,
    pub drag_source: Option<Entity>,
    pub collapsed: Vec<Entity>,
    pub search: String,
}

impl ScratchScene {
    pub fn is_collapsed(&self, entity: Entity) -> bool {
        self.collapsed.contains(&entity)
    }

    pub fn toggle_collapsed(&mut self, entity: Entity) {
        if let Some(index) = self.collapsed.iter().position(|e| *e == entity) {
            self.collapsed.remove(index);
        } else {
            self.collapsed.push(entity);
        }
    }
}

fn classify(entity_ref: &EntityRef) -> EntityKind {
    if entity_ref.contains::<Camera>() {
        EntityKind::Camera
    } else if entity_ref.contains::<PointLight>()
        || entity_ref.contains::<DirectionalLight>()
        || entity_ref.contains::<SpotLight>()
    {
        EntityKind::Light
    } else if entity_ref.contains::<Mesh3d>() {
        EntityKind::Mesh
    } else if entity_ref.contains::<Children>() {
        EntityKind::Group
    } else if entity_ref.contains::<Transform>() {
        EntityKind::Other
    } else {
        EntityKind::Empty
    }
}

/// Rebuilds [`SceneGraph`] from the live world once per frame.
pub fn sync_scene_graph(world: &mut World) {
    let revision = world.resource::<SceneGraph>().revision.wrapping_add(1);
    let mut graph = SceneGraph {
        revision,
        ..Default::default()
    };

    let mut entities: Vec<Entity> = Vec::new();
    {
        let mut query = world.query_filtered::<Entity, With<Name>>();
        entities.extend(query.iter(world));
        let mut mesh_query = world.query_filtered::<Entity, (With<Mesh3d>, Without<Name>)>();
        entities.extend(mesh_query.iter(world));
        let mut light_query = world.query_filtered::<
            Entity,
            (
                Or<(With<PointLight>, With<DirectionalLight>, With<SpotLight>)>,
                Without<Name>,
            ),
        >();
        entities.extend(light_query.iter(world));
        let mut other_query = world.query_filtered::<
            Entity,
            (Or<(With<Transform>, With<Camera>)>, Without<Name>),
        >();
        entities.extend(other_query.iter(world));
    }
    entities.sort_by_key(|e| e.index());
    entities.dedup();

    for entity in entities {
        let Ok(entity_ref) = world.get_entity(entity) else {
            continue;
        };
        // Editor-only helpers (gizmo bodies, probe shapes) never appear in the outliner.
        if entity_ref.contains::<NotInScene>() {
            continue;
        }
        let kind = classify(&entity_ref);
        let name = entity_ref
            .get::<Name>()
            .map(|n| n.as_str().to_string())
            .unwrap_or_else(|| match kind {
                EntityKind::Mesh => format!("Mesh {}", entity.index()),
                EntityKind::Light => format!("Light {}", entity.index()),
                EntityKind::Camera => format!("Camera {}", entity.index()),
                _ => format!("Entity {}", entity.index()),
            });
        let parent = entity_ref.get::<ChildOf>().map(|c| c.parent());
        let children: Vec<Entity> = entity_ref
            .get::<Children>()
            .map(|c| c.iter().copied().collect())
            .unwrap_or_default();
        let position = entity_ref
            .get::<GlobalTransform>()
            .map(|transform| transform.translation());
        let visible = entity_ref
            .get::<Visibility>()
            .map(|v| *v != Visibility::Hidden)
            .unwrap_or(true);
        let in_scene = entity_ref.get::<NotInScene>().is_none();

        if let Some(position) = position {
            graph.positions.insert(entity, position);
        }
        graph.nodes.insert(
            entity,
            SceneNode {
                entity,
                name,
                kind,
                parent,
                children,
                visible,
                depth: 0,
                in_scene,
            },
        );
    }

    let mut roots: Vec<Entity> = graph
        .nodes
        .values()
        .filter(|node| node.parent.is_none())
        .map(|node| node.entity)
        .collect();
    roots.sort_by_key(|entity| graph.name(*entity).to_lowercase());

    let mut flattened = Vec::new();
    let mut depth_of: HashMap<Entity, usize> = HashMap::new();
    for root in &roots {
        flatten(&graph, *root, 0, &mut flattened, &mut depth_of);
    }
    for (entity, depth) in depth_of {
        if let Some(node) = graph.nodes.get_mut(&entity) {
            node.depth = depth;
        }
    }

    graph.roots = roots;
    graph.flattened = flattened;
    *world.resource_mut::<SceneGraph>() = graph;
}

fn flatten(
    graph: &SceneGraph,
    entity: Entity,
    depth: usize,
    out: &mut Vec<Entity>,
    depths: &mut HashMap<Entity, usize>,
) {
    let Some(node) = graph.nodes.get(&entity) else {
        return;
    };
    out.push(entity);
    depths.insert(entity, depth);
    for child in node.children.clone() {
        flatten(graph, child, depth + 1, out, depths);
    }
}

/// Despawns an entity and every descendant, dropping it from the selection.
pub fn despawn_tree(world: &mut World, entity: Entity, selection: &mut Selection) {
    let mut doomed = Vec::new();
    crate::persistence::collect_tree(world, entity, &mut doomed);
    for doomed_entity in &doomed {
        selection.entities.retain(|selected| selected != doomed_entity);
    }
    if let Ok(entity_mut) = world.get_entity_mut(entity) {
        entity_mut.despawn();
    }
}

/// Reparents `child` under `new_parent`, or to the scene root when `None`.
/// Rejects cycles.
pub fn reparent(world: &mut World, child: Entity, new_parent: Option<Entity>) -> bool {
    if let Some(parent) = new_parent {
        if parent == child {
            return false;
        }
        // Walking up from the new parent must never reach the child.
        let mut cursor = Some(parent);
        while let Some(current) = cursor {
            if current == child {
                return false;
            }
            cursor = world.get::<ChildOf>(current).map(|c| c.parent());
        }
        let Ok(mut entity_mut) = world.get_entity_mut(child) else {
            return false;
        };
        entity_mut.insert(ChildOf(parent));
        true
    } else if let Ok(mut entity_mut) = world.get_entity_mut(child) {
        entity_mut.remove::<ChildOf>();
        true
    } else {
        false
    }
}

/// Focus request plumbing: the UI asks the camera to frame an entity.
pub mod focus_request {
    use bevy::prelude::*;

    #[derive(Event)]
    pub struct FocusEntity(pub Entity);
}

pub fn apply_focus_request(
    mut events: EventReader<focus_request::FocusEntity>,
    graph: Res<SceneGraph>,
    mut state: ResMut<crate::EditorState>,
    mut selection: ResMut<Selection>,
    mut focus: ResMut<crate::camera::CameraFocusRequest>,
    transforms: Query<&GlobalTransform>,
) {
    for focus_request::FocusEntity(entity) in events.read() {
        let entity = *entity;
        if graph.get(entity).is_none() {
            continue;
        }
        selection.set_single(entity);
        if let Ok(transform) = transforms.get(entity) {
            focus.target = Some((transform.translation(), 1.4));
        }
        state.status = format!("Framed {}", graph.name(entity));
    }
}
