//! Keyboard shortcuts, editor commands and the command/undo plumbing.
//!
//! All world mutation happens inside [`run_commands`], an exclusive system: the UI only
//! pushes [`EditorCommand`]s, which keeps panel code free of ECS borrows.

use bevy::prelude::*;
use bevy_egui::input::EguiWantsInput;

use crate::assets::AssetKind;
use crate::core::{EditorState, PlayMode, Selection, ToolMode};
use crate::entities::{LightPreset, MeshLibrary, PrimitiveShape};
use crate::persistence::{self, EntityClipboard, OpenScene};
use crate::scene;

/// Every action the menu bar, toolbar, outliner or shortcuts can trigger.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorCommand {
    NewScene,
    OpenScene(std::path::PathBuf),
    SaveScene,
    /// Opens the save-as dialog instead of writing straight to a derived file name.
    PromptSaveAs,
    SaveSceneAs(String),
    Duplicate,
    Copy,
    Paste,
    Delete,
    SpawnPrimitive(PrimitiveShape, String),
    SpawnLight(LightPreset),
    SpawnCamera,
    SpawnGroup,
    FrameSelection,
    ToggleFly,
    ResetCamera,
    Undo,
    Redo,
    SnapshotSave(String),
    Play,
    Pause,
    Stop,
    ToggleSnap,
    /// Rename an entity.
    Rename(Entity, String),
    /// Reparent an entity (or move it to the root when `None`).
    Reparent(Entity, Option<Entity>),
    /// Set an entity's visibility.
    SetVisibility(Entity, bool),
}

/// Queue of commands requested by the UI this frame.
#[derive(Resource, Default)]
pub struct CommandQueue {
    pub commands: Vec<EditorCommand>,
}

impl CommandQueue {
    pub fn push(&mut self, command: EditorCommand) {
        self.commands.push(command);
    }
}

/// One undo step: a full scene snapshot plus a label.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub label: String,
    pub doc: persistence::SceneDocument,
}

#[derive(Resource, Default)]
pub struct UndoStack {
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
}

impl UndoStack {
    pub fn push_undo(&mut self, snapshot: Snapshot) {
        self.undo.push(snapshot);
        if self.undo.len() > 64 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
}

/// Applies editor shortcuts: Q/W/E/R tools, F frame, G grid, Delete, Ctrl+D/C/V/S/Z.
pub fn keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    egui_wants: Res<EguiWantsInput>,
    mut state: ResMut<EditorState>,
    mut queue: ResMut<CommandQueue>,
    mut selection: ResMut<Selection>,
) {
    if egui_wants.wants_keyboard_input() {
        return;
    }
    let editing = state.play_mode.is_editing();

    // Playback controls work in every mode.
    if keys.just_pressed(KeyCode::Space) {
        if editing {
            queue.push(EditorCommand::Play);
        } else {
            queue.push(EditorCommand::Stop);
        }
    }
    if keys.just_pressed(KeyCode::F5) {
        queue.push(if editing {
            EditorCommand::Play
        } else {
            EditorCommand::Stop
        });
    }

    let ctrl = keys.pressed(KeyCode::ControlLeft)
        || keys.pressed(KeyCode::ControlRight)
        || keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);

    if ctrl {
        if keys.just_pressed(KeyCode::KeyS) {
            if keys.pressed(KeyCode::ShiftLeft) {
                queue.push(EditorCommand::PromptSaveAs);
            } else {
                queue.push(EditorCommand::SaveScene);
            }
        }
        if keys.just_pressed(KeyCode::KeyD) {
            queue.push(EditorCommand::SnapshotSave("Duplicate".into()));
            queue.push(EditorCommand::Duplicate);
        }
        if keys.just_pressed(KeyCode::KeyC) {
            queue.push(EditorCommand::Copy);
        }
        if keys.just_pressed(KeyCode::KeyV) {
            queue.push(EditorCommand::SnapshotSave("Paste".into()));
            queue.push(EditorCommand::Paste);
        }
        if keys.just_pressed(KeyCode::KeyZ) {
            if keys.pressed(KeyCode::ShiftLeft) {
                queue.push(EditorCommand::Redo);
            } else {
                queue.push(EditorCommand::Undo);
            }
        }
        if keys.just_pressed(KeyCode::KeyN) {
            queue.push(EditorCommand::NewScene);
        }
        return;
    }

    if keys.just_pressed(KeyCode::KeyQ) && editing {
        state.tool = ToolMode::Select;
    }
    if keys.just_pressed(KeyCode::KeyW) && editing {
        state.tool = ToolMode::Translate;
    }
    if keys.just_pressed(KeyCode::KeyE) && editing {
        state.tool = ToolMode::Rotate;
    }
    if keys.just_pressed(KeyCode::KeyR) && editing {
        state.tool = ToolMode::Scale;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        state.show_grid = !state.show_grid;
    }
    if keys.just_pressed(KeyCode::KeyX) {
        state.snap_enabled = !state.snap_enabled;
        state.status = format!("Snapping {}", if state.snap_enabled { "on" } else { "off" });
    }
    if keys.just_pressed(KeyCode::Escape) {
        selection.clear();
        state.status = "Selection cleared".into();
    }
    if editing && (keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::Backspace)) {
        queue.push(EditorCommand::SnapshotSave("Delete".into()));
        queue.push(EditorCommand::Delete);
    }
}

/// Executes queued commands. Exclusive system so it can freely mutate the world.
pub fn run_commands(world: &mut World) {
    let commands = std::mem::take(&mut world.resource_mut::<CommandQueue>().commands);
    for command in commands {
        execute_command(world, command);
    }
}

fn execute_command(world: &mut World, command: EditorCommand) {
    // Commands that change the document, as opposed to playing, framing or saving it.
    // (Kept as one predicate so the "modified" bullet can't drift from the command list.)
    let edits_scene = matches!(
        command,
        EditorCommand::Duplicate
            | EditorCommand::Paste
            | EditorCommand::Delete
            | EditorCommand::SpawnPrimitive(..)
            | EditorCommand::SpawnLight(_)
            | EditorCommand::SpawnCamera
            | EditorCommand::SpawnGroup
            | EditorCommand::Undo
            | EditorCommand::Redo
            | EditorCommand::Rename(..)
            | EditorCommand::Reparent(..)
            | EditorCommand::SetVisibility(..)
    );

    // Editing is disabled while the game is running or paused, apart from playback control.
    let play_mode = world.resource::<EditorState>().play_mode;
    if !play_mode.is_editing()
        && !matches!(
            command,
            EditorCommand::Play
                | EditorCommand::Pause
                | EditorCommand::Stop
                | EditorCommand::SnapshotSave(_)
                | EditorCommand::PromptSaveAs
        )
    {
        world.resource_mut::<EditorState>().status =
            "Stop playback to edit the scene".into();
        return;
    }

    match command {
        EditorCommand::NewScene => {
            persistence::clear_scene(world);
            {
                let mut open = world.resource_mut::<OpenScene>();
                open.name = "Untitled".into();
                open.path = None;
                open.modified = false;
                open.grace_frames = 2;
            }
            seed_starter_scene(world);
            world.resource_mut::<Selection>().clear();
            world.resource_mut::<EditorState>().status = "New scene".into();
        }
        EditorCommand::OpenScene(path) => match persistence::load_scene(world, &path) {
            Ok(document) => {
                {
                    let mut open = world.resource_mut::<OpenScene>();
                    open.name = document.name.clone();
                    open.path = Some(path.clone());
                    open.modified = false;
                    open.grace_frames = 2;
                }
                world.resource_mut::<Selection>().clear();
                world.resource_mut::<EditorState>().status = format!("Opened {}", document.name);
                remember_scene(&path);
            }
            Err(error) => bevy::log::error!("Failed to open {path:?}: {error}"),
        },
        EditorCommand::SaveScene => {
            let path = world.resource::<OpenScene>().path.clone();
            match path {
                Some(path) => match persistence::save_scene(world, &path) {
                    Ok(()) => {
                        {
                            let mut open = world.resource_mut::<OpenScene>();
                            open.modified = false;
                            open.grace_frames = 2;
                        }
                        world.resource_mut::<EditorState>().status =
                            format!("Saved {}", path.display());
                        remember_scene(&path);
                    }
                    Err(error) => bevy::log::error!("Save failed: {error}"),
                },
                // Never saved: ask where to put it rather than inventing a file name.
                None => {
                    world
                        .resource_mut::<CommandQueue>()
                        .push(EditorCommand::PromptSaveAs);
                }
            }
        }
        EditorCommand::PromptSaveAs => {
            let name = world.resource::<OpenScene>().name.clone();
            world.resource_mut::<crate::ui::UiState>().save_as_dialog = Some(name);
        }
        EditorCommand::SaveSceneAs(name) => {
            let path = persistence::scenes_dir().join(format!("{}.blossom", sanitize(&name)));
            match persistence::save_scene(world, &path) {
                Ok(()) => {
                    {
                        let mut open = world.resource_mut::<OpenScene>();
                        open.name = name;
                        open.path = Some(path.clone());
                        open.modified = false;
                        open.grace_frames = 2;
                    }
                    remember_scene(&path);
                    world.resource_mut::<EditorState>().status =
                        format!("Saved {}", path.display());
                }
                Err(error) => bevy::log::error!("Save failed: {error}"),
            }
        }
        EditorCommand::Duplicate => {
            let selection = world.resource::<Selection>().entities.clone();
            if selection.is_empty() {
                return;
            }
            let roots = persistence::duplicate(world, &selection, Vec3::new(0.8, 0.0, 0.8));
            if let Some(first) = roots.first() {
                world.resource_mut::<Selection>().set_single(*first);
            }
            world.resource_mut::<EditorState>().status =
                format!("Duplicated {} object(s)", selection.len());
        }
        EditorCommand::Copy => {
            let selection = world.resource::<Selection>().entities.clone();
            if selection.is_empty() {
                return;
            }
            let doc = persistence::copy_to_document(world, &selection);
            let count = selection.len();
            world.resource_mut::<EntityClipboard>().doc = Some(doc);
            world.resource_mut::<EditorState>().status = format!("Copied {count} object(s)");
        }
        EditorCommand::Paste => {
            let Some(doc) = world.resource::<EntityClipboard>().doc.clone() else {
                return;
            };
            let roots = persistence::paste_document(world, &doc, Vec3::new(0.8, 0.0, 0.8));
            if let Some(first) = roots.first() {
                world.resource_mut::<Selection>().set_single(*first);
            }
            world.resource_mut::<EditorState>().status = "Pasted".into();
        }
        EditorCommand::Delete => {
            let selection = world.resource::<Selection>().entities.clone();
            if selection.is_empty() {
                return;
            }
            let count = selection.len();
            let mut selected = world.remove_resource::<Selection>().unwrap_or_default();
            for entity in selection {
                scene::despawn_tree(world, entity, &mut selected);
            }
            world.insert_resource(selected);
            world.resource_mut::<EditorState>().status = format!("Deleted {count} object(s)");
        }
        EditorCommand::SpawnPrimitive(shape, material) => {
            if let Some(entity) = spawn_primitive(world, shape, &material) {
                world.resource_mut::<Selection>().set_single(entity);
                world.resource_mut::<EditorState>().status = format!("Added {}", shape.label());
            }
        }
        EditorCommand::SpawnLight(preset) => {
            if let Some(entity) = spawn_light(world, preset) {
                world.resource_mut::<Selection>().set_single(entity);
                world.resource_mut::<EditorState>().status = "Added light".into();
            }
        }
        EditorCommand::SpawnCamera => {
            if let Some(entity) = spawn_camera(world) {
                world.resource_mut::<Selection>().set_single(entity);
                world.resource_mut::<EditorState>().status = "Added camera".into();
            }
        }
        EditorCommand::SpawnGroup => {
            if let Some(entity) = spawn_group(world) {
                world.resource_mut::<Selection>().set_single(entity);
                world.resource_mut::<EditorState>().status = "Added group".into();
            }
        }
        EditorCommand::FrameSelection => {
            let primary = world.resource::<Selection>().primary();
            if let Some(entity) = primary {
                if let Some(global) = world.get::<GlobalTransform>(entity).copied() {
                    world.resource_mut::<crate::camera::CameraFocusRequest>().target =
                        Some((global.translation(), 1.6));
                    let name = world
                        .get::<Name>(entity)
                        .map(|n| n.as_str().to_string())
                        .unwrap_or_default();
                    world.resource_mut::<EditorState>().status = format!("Framed {name}");
                }
            } else {
                world.resource_mut::<crate::camera::EditorCamera>().reset();
            }
        }
        EditorCommand::ToggleFly => {
            let mut camera = world.resource_mut::<crate::camera::EditorCamera>();
            camera.fly = !camera.fly;
            let eye = camera.eye();
            camera.fly_position = eye;
            let message = if camera.fly { "Fly mode" } else { "Orbit mode" };
            drop(camera);
            world.resource_mut::<EditorState>().status = message.into();
        }
        EditorCommand::ResetCamera => {
            world.resource_mut::<crate::camera::EditorCamera>().reset();
            world.resource_mut::<EditorState>().status = "Camera reset".into();
        }
        EditorCommand::Undo => {
            let mut stack = world.remove_resource::<UndoStack>().unwrap_or_default();
            match stack.undo.pop() {
                Some(snapshot) => {
                    let current = persistence::snapshot(world, "redo");
                    stack.redo.push(Snapshot {
                        label: snapshot.label.clone(),
                        doc: current,
                    });
                    persistence::clear_scene(world);
                    if let Err(error) = persistence::instantiate(world, &snapshot.doc) {
                        bevy::log::error!("Undo failed: {error}");
                    }
                    world.resource_mut::<Selection>().clear();
                    world.resource_mut::<EditorState>().status =
                        format!("Undo: {}", snapshot.label);
                }
                None => {
                    world.resource_mut::<EditorState>().status = "Nothing to undo".into();
                }
            }
            world.insert_resource(stack);
        }
        EditorCommand::Redo => {
            let mut stack = world.remove_resource::<UndoStack>().unwrap_or_default();
            match stack.redo.pop() {
                Some(snapshot) => {
                    let current = persistence::snapshot(world, "undo");
                    stack.undo.push(Snapshot {
                        label: snapshot.label.clone(),
                        doc: current,
                    });
                    persistence::clear_scene(world);
                    if let Err(error) = persistence::instantiate(world, &snapshot.doc) {
                        bevy::log::error!("Redo failed: {error}");
                    }
                    world.resource_mut::<Selection>().clear();
                    world.resource_mut::<EditorState>().status = format!("Redo: {}", snapshot.label);
                }
                None => {
                    world.resource_mut::<EditorState>().status = "Nothing to redo".into();
                }
            }
            world.insert_resource(stack);
        }
        EditorCommand::SnapshotSave(label) => {
            let doc = persistence::snapshot(world, &label);
            world
                .resource_mut::<UndoStack>()
                .push_undo(Snapshot { label, doc });
        }
        EditorCommand::Play => {
            // No `SnapshotSave` here on purpose: playback is currently read-only (nothing in
            // the editor mutates the scene while it runs), so pushing a snapshot would only
            // clutter the undo stack and clear redo. Revisit if a runtime system starts
            // writing to components.
            let mut state = world.resource_mut::<EditorState>();
            state.play_mode = PlayMode::Playing;
            state.status = "Playing".into();
        }
        EditorCommand::Pause => {
            let mut state = world.resource_mut::<EditorState>();
            state.play_mode = match state.play_mode {
                PlayMode::Playing => PlayMode::Paused,
                _ => PlayMode::Playing,
            };
            state.status = match state.play_mode {
                PlayMode::Paused => "Paused".into(),
                _ => "Playing".into(),
            };
        }
        EditorCommand::Stop => {
            let mut state = world.resource_mut::<EditorState>();
            state.play_mode = PlayMode::Editing;
            state.status = "Stopped".into();
        }
        EditorCommand::ToggleSnap => {
            let mut state = world.resource_mut::<EditorState>();
            state.snap_enabled = !state.snap_enabled;
        }
        EditorCommand::Rename(entity, name) => {
            if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                entity_mut.insert(Name::new(name.clone()));
            }
            world.resource_mut::<EditorState>().status = format!("Renamed to {name}");
        }
        EditorCommand::Reparent(entity, parent) => {
            if scene::reparent(world, entity, parent) {
                world.resource_mut::<EditorState>().status = "Reparented".into();
            }
        }
        EditorCommand::SetVisibility(entity, visible) => {
            if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                entity_mut.insert(if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }

    if edits_scene {
        world.resource_mut::<OpenScene>().modified = true;
    }
}

/// Marks the open scene as modified when the inspector (or any other system) edits a
/// scene entity. Commands do this themselves, but direct component edits — dragging a
/// transform field, picking a material colour — bypass the command queue.
pub fn track_document_changes(
    mut open: ResMut<OpenScene>,
    edited: Query<Entity, Or<(Changed<Transform>, Changed<Name>)>>,
    helpers: Query<Entity, With<crate::persistence::NotInScene>>,
) {
    if open.grace_frames > 0 {
        open.grace_frames -= 1;
        return;
    }
    if open.modified || edited.is_empty() {
        return;
    }
    // Editor helpers (cameras, gizmo bodies) live outside the document; a transform change
    // on one of them is not an edit. Anything else counts.
    if edited.iter().any(|entity| !helpers.contains(entity)) {
        open.modified = true;
    }
}

// ---------------------------------------------------------------------------------------
// Spawn helpers (exclusive, so they can pull `Assets` out of the world temporarily).
// ---------------------------------------------------------------------------------------

fn spawn_primitive(world: &mut World, shape: PrimitiveShape, material: &str) -> Option<Entity> {
    let pivot = world.resource::<crate::camera::EditorCamera>().pivot;
    let mut meshes = world.remove_resource::<Assets<Mesh>>()?;
    let mut materials = world.remove_resource::<Assets<StandardMaterial>>()?;
    let mut library = world.remove_resource::<MeshLibrary>().unwrap_or_default();

    library.ensure(&mut meshes, &mut materials);
    let params = crate::entities::ShapeParams::new(shape);
    let mesh = meshes.add(params.build_mesh());
    let material_handle = library
        .material(material)
        .or_else(|| library.material("Blossom"))
        .expect("material presets are registered by `ensure`");

    let entity = world
        .spawn((
            Name::new(format!("{} {}", material, shape.label())),
            Transform::from_xyz(pivot.x, 0.5, pivot.z),
            Mesh3d(mesh),
            MeshMaterial3d(material_handle),
            params,
            crate::entities::ProceduralMesh::new(material),
            persistence::SceneUuid::default(),
        ))
        .id();

    world.insert_resource(meshes);
    world.insert_resource(materials);
    world.insert_resource(library);
    Some(entity)
}

fn spawn_light(world: &mut World, preset: LightPreset) -> Option<Entity> {
    let pivot = world.resource::<crate::camera::EditorCamera>().pivot;
    let entity = match preset {
        LightPreset::Point => world
            .spawn((
                Name::new("Point Light"),
                Transform::from_translation(pivot + Vec3::new(0.0, 4.0, 0.0)),
                PointLight {
                    intensity: 220_000.0,
                    shadows_enabled: true,
                    ..default()
                },
                persistence::SceneUuid::default(),
            ))
            .id(),
        LightPreset::Directional => world
            .spawn((
                Name::new("Directional Light"),
                Transform::from_xyz(5.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
                DirectionalLight {
                    illuminance: 12_000.0,
                    shadows_enabled: true,
                    ..default()
                },
                persistence::SceneUuid::default(),
            ))
            .id(),
        LightPreset::Spot => world
            .spawn((
                Name::new("Spot Light"),
                Transform::from_translation(pivot + Vec3::new(0.0, 6.0, 3.0))
                    .looking_at(pivot, Vec3::Y),
                SpotLight {
                    intensity: 180_000.0,
                    range: 40.0,
                    inner_angle: 0.28,
                    outer_angle: 0.6,
                    shadows_enabled: true,
                    ..default()
                },
                persistence::SceneUuid::default(),
            ))
            .id(),
    };
    Some(entity)
}

fn spawn_camera(world: &mut World) -> Option<Entity> {
    let pivot = world.resource::<crate::camera::EditorCamera>().pivot;
    Some(crate::entities::spawn_game_camera(world, pivot + Vec3::new(0.0, 2.0, 4.0)))
}

fn spawn_group(world: &mut World) -> Option<Entity> {
    let pivot = world.resource::<crate::camera::EditorCamera>().pivot;
    Some(world.spawn((
        Name::new("Group"),
        Transform::from_xyz(pivot.x, 0.0, pivot.z),
        Visibility::default(),
        persistence::SceneUuid::default(),
    )).id())
}

/// Builds the starter scene into an empty world.
pub fn seed_starter_scene(world: &mut World) {
    crate::entities::build_starter_scene(world);
}

/// Loads the previously opened scene at startup, or seeds the starter scene.
pub fn startup_scene(world: &mut World) {
    persistence::ensure_project_dirs();
    let settings = persistence::EditorSettings::load();
    if let Some(path) = settings.last_scene {
        match persistence::load_scene(world, &path) {
            Ok(document) => {
                let mut open = world.resource_mut::<OpenScene>();
                open.name = document.name.clone();
                open.path = Some(path);
                open.grace_frames = 2;
                drop(open);
                world.resource_mut::<EditorState>().status =
                    format!("Opened {}", document.name);
                return;
            }
            Err(error) => bevy::log::warn!("Could not reopen saved scene: {error}"),
        }
    }
    seed_starter_scene(world);
    world.resource_mut::<OpenScene>().grace_frames = 2;
    world.resource_mut::<EditorState>().status =
        format!("Welcome to BlossomEngine 0.1 — {} presets ready", AssetKind::all().len());
}

/// Remembers the scene as "last opened" so the editor reopens it next launch.
fn remember_scene(path: &std::path::Path) {
    let mut settings = persistence::EditorSettings::load();
    let stored = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if settings.last_scene.as_deref() == Some(stored.as_path()) {
        return;
    }
    settings.last_scene = Some(stored);
    settings.save();
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
