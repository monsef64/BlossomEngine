//! World-level editor settings: sky color, render toggles, stats.
//!
//! Kept separate from [`crate::core::EditorState`] because these map onto actual engine
//! resources (`ClearColor`, `AmbientLight`, wireframe configuration).

use bevy::prelude::*;

/// Settings for the rendered world rather than the editor UI.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct WorldSettings {
    /// Viewport sky color (linear-ish sRGB components).
    pub sky_color: [f32; 3],
    pub ambient_brightness: f32,
    pub show_shadows: bool,
    pub wireframe_enabled: bool,
}

impl Default for WorldSettings {
    fn default() -> Self {
        Self {
            sky_color: [0.086, 0.09, 0.106],
            ambient_brightness: 420.0,
            show_shadows: true,
            wireframe_enabled: false,
        }
    }
}

impl WorldSettings {
    pub fn sky(&self) -> Color {
        Color::srgb(self.sky_color[0], self.sky_color[1], self.sky_color[2])
    }
}

/// Applies [`WorldSettings`] to the renderer when they change.
pub fn apply_world_settings(
    settings: Res<WorldSettings>,
    mut clear: ResMut<ClearColor>,
    ambient: Option<ResMut<AmbientLight>>,
    mut cameras: Query<&mut Camera, With<crate::camera::EditorCameraTag>>,
) {
    if !settings.is_changed() {
        return;
    }
    clear.0 = settings.sky();
    if let Some(mut ambient) = ambient {
        ambient.brightness = settings.ambient_brightness;
    }
    for mut camera in &mut cameras {
        camera.clear_color = ClearColorConfig::Custom(settings.sky());
    }
}
