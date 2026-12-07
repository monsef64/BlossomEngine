//! Editor-wide state: current transform tool, play mode, selection and pick requests.

use bevy::prelude::*;

/// Which transform tool the viewport manipulator is currently using.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolMode {
    #[default]
    Select,
    Translate,
    Rotate,
    Scale,
}

impl ToolMode {
    pub fn glyph(self) -> &'static str {
        match self {
            ToolMode::Select => "⭘",
            ToolMode::Translate => "✥",
            ToolMode::Rotate => "↻",
            ToolMode::Scale => "⤢",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ToolMode::Select => "Select",
            ToolMode::Translate => "Move",
            ToolMode::Rotate => "Rotate",
            ToolMode::Scale => "Scale",
        }
    }

    pub fn shortcut(self) -> &'static str {
        match self {
            ToolMode::Select => "Q",
            ToolMode::Translate => "W",
            ToolMode::Rotate => "E",
            ToolMode::Scale => "R",
        }
    }

}

/// Play mode: "edit" shows editor gizmos and the grid, "play" hides editor-only overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayMode {
    #[default]
    Editing,
    Playing,
    Paused,
}

impl PlayMode {
    pub fn is_editing(self) -> bool {
        matches!(self, PlayMode::Editing)
    }
}

/// Coarse editor state shared across panels and systems.
#[derive(Resource, Default)]
pub struct EditorState {
    pub tool: ToolMode,
    pub play_mode: PlayMode,
    /// A ray, in world space, that should be resolved into a selection next frame.
    /// Filled by the UI (viewport click) and consumed by [`crate::gizmo_tools`].
    pub pick_request: Option<(Vec3, Vec3)>,
    /// World-space cursor position over the "floor" plane, computed each frame.
    pub cursor_world: Option<Vec3>,
    pub show_grid: bool,
    pub show_axes_overlay: bool,
    pub snap_enabled: bool,
    pub translate_snap: f32,
    pub rotate_snap_deg: f32,
    pub scale_snap: f32,
    /// Status-bar message, set by actions ("Spawned Cube", "Saved scene").
    pub status: String,
    /// Incremented whenever an action wants us to ask the user to save.
    pub dirty: bool,
    pub frame_count: u64,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            tool: ToolMode::Translate,
            play_mode: PlayMode::Editing,
            pick_request: None,
            cursor_world: None,
            show_grid: true,
            show_axes_overlay: true,
            snap_enabled: false,
            translate_snap: 0.25,
            rotate_snap_deg: 15.0,
            scale_snap: 0.1,
            status: "Ready".into(),
            dirty: false,
            frame_count: 0,
        }
    }
}

impl EditorState {
    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.dirty = true;
    }
}

/// The current selection. Multi-selection is supported by the outliner (ctrl-click)
/// though transform tools act on the primary entity.
#[derive(Resource, Default, Debug, Clone)]
pub struct Selection {
    pub entities: Vec<Entity>,
}

impl Selection {
    pub fn primary(&self) -> Option<Entity> {
        self.entities.first().copied()
    }

    pub fn set_single(&mut self, entity: Entity) {
        self.entities.clear();
        self.entities.push(entity);
    }

    pub fn toggle(&mut self, entity: Entity) {
        if let Some(idx) = self.entities.iter().position(|e| *e == entity) {
            self.entities.remove(idx);
        } else {
            self.entities.push(entity);
        }
    }

    pub fn contains(&self, entity: Entity) -> bool {
        self.entities.contains(&entity)
    }

    pub fn clear(&mut self) {
        self.entities.clear();
    }

    pub fn count(&self) -> usize {
        self.entities.len()
    }
}
