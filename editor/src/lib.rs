//! # BlossomEngine editor core
//!
//! A Bevy 3D viewport wrapped in a full egui editor shell: scene hierarchy, reflection
//! driven inspector, asset browser, console, world settings and an orbiting camera rig
//! with Q/W/E/R transform tools.
//!
//! `src/main.rs` boots Bevy + `bevy_egui` + [`EditorPlugin`]. Everything in this crate is
//! reusable from a headless build except [`ui`], which draws the egui shell.

pub mod assets;
pub mod camera;
pub mod console;
pub mod core;
pub mod editor;
pub mod entities;
pub mod gizmo_tools;
pub mod inspector;
pub mod log;
pub mod minimap;
pub mod persistence;
pub mod registry;
pub mod scene;
pub mod theme;
pub mod ui;
pub mod world;

use bevy::prelude::*;
use bevy::render::view::RenderLayers;
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};

pub use crate::core::{EditorState, PlayMode, Selection, ToolMode};
pub use crate::editor::{CommandQueue, EditorCommand};
pub use crate::log::ConsoleLogs;
/// Marks editor-only entities (never written to scene files).
pub use crate::persistence::NotInScene;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum EditorSet {
    /// Mirror the Bevy hierarchy into the UI-facing [`scene::SceneGraph`].
    SyncWorld,
    /// Shortcuts, camera input, manipulator interaction.
    Interaction,
    /// Execute queued commands (exclusive).
    Commands,
    /// Editor-only gizmos (grid, selection outline, manipulator).
    Gizmos,
}

/// The editor plugin.
pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            .init_resource::<Selection>()
            .init_resource::<scene::SceneGraph>()
            .init_resource::<scene::ScratchScene>()
            .init_resource::<camera::EditorCamera>()
            .init_resource::<camera::CameraFocusRequest>()
            .init_resource::<camera::ViewportRect>()
            .init_resource::<gizmo_tools::DragState>()
            .init_resource::<inspector::InspectorState>()
            .init_resource::<assets::AssetBrowserState>()
            .init_resource::<log::ConsoleLogs>()
            .init_resource::<ui::PanelSizes>()
            .init_resource::<ui::UiState>()
            .init_resource::<minimap::MinimapState>()
            .init_resource::<world::WorldSettings>()
            .init_resource::<editor::CommandQueue>()
            .init_resource::<editor::UndoStack>()
            .init_resource::<persistence::EntityClipboard>()
            .init_resource::<persistence::OpenScene>()
            .init_resource::<entities::MeshLibrary>()
            .init_resource::<console::ConsoleSummary>()
            .add_event::<scene::focus_request::FocusEntity>()
            .configure_sets(
                Update,
                (
                    EditorSet::SyncWorld,
                    EditorSet::Interaction,
                    EditorSet::Commands,
                    EditorSet::Gizmos,
                )
                    .chain(),
            );

        // egui gets its own full-window camera: the 3D camera is restricted to the
        // viewport rectangle, and bevy_egui sizes the UI to its host camera's viewport.
        // (`EguiPlugin` must be added first; the guard keeps a different order from panicking.)
        if let Some(mut settings) =
            app.world_mut().get_resource_mut::<EguiGlobalSettings>()
        {
            settings.auto_create_primary_context = false;
        }

        // Startup: cameras first, then either reopen the last scene or seed one.
        app.add_systems(
            Startup,
            (
                spawn_ui_camera,
                spawn_world_camera,
                editor::startup_scene,
                inspector::register_editor_types,
                |mut browser: ResMut<assets::AssetBrowserState>| browser.refresh(),
            )
                .chain(),
        );

        // Mirror the world first so the UI and outliner see this frame's state.
        app.add_systems(Update, scene::sync_scene_graph.in_set(EditorSet::SyncWorld));

        app.add_systems(
            Update,
            (
                editor::keyboard_shortcuts,
                camera::editor_camera_controller,
                gizmo_tools::begin_drag_from_pick,
                gizmo_tools::apply_drag,
                scene::apply_focus_request,
                // After the camera rig and the manipulator: pushes `EditorCamera` onto the
                // camera `Transform` so this frame's input is visible in the same frame.
                camera::sync_camera_resource,
            )
                .chain()
                .in_set(EditorSet::Interaction),
        );

        // Exclusive command executor: the egui panels only push commands.
        app.add_systems(Update, editor::run_commands.in_set(EditorSet::Commands));

        app.add_systems(
            Update,
            (
                gizmo_tools::draw_selection_gizmos,
                gizmo_tools::draw_grid_gizmo,
                minimap::draw_minimap_gizmo,
            )
                .in_set(EditorSet::Gizmos),
        );

        app.add_systems(
            Update,
            (
                inspector::apply_pending_mesh_edits,
                world::apply_world_settings,
                console::sync_summary,
                editor::track_document_changes,
                ui::sync_state_after_ui,
            ),
        );

        app.add_systems(PostUpdate, log::drain_logs);

        // The egui shell runs as an exclusive system inside bevy_egui's UI pass.
        ui::register(app);
    }
}

/// Full-window 2D camera that hosts the egui context.
///
/// It draws *after* the 3D camera and does not clear the target, so the editor UI is
/// composited on top of the rendered scene.
pub fn spawn_ui_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("Editor UI"),
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        PrimaryEguiContext,
        RenderLayers::none(),
        // Never listed in the outliner or touched by "New scene" / scene loading.
        persistence::NotInScene,
    ));
}

/// Spawns the editor's 3D camera (restricted to the viewport rectangle by the UI).
pub fn spawn_world_camera(mut commands: Commands) {
    commands.spawn((
        Name::new("Editor Camera"),
        Camera3d::default(),
        Camera {
            order: 0,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.086, 0.09, 0.106)),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            near: 0.05,
            far: 2000.0,
            fov: 60f32.to_radians(),
            ..default()
        }),
        Transform::from_xyz(9.0, 7.0, 12.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        camera::EditorCameraTag,
        persistence::NotInScene,
    ));
}
