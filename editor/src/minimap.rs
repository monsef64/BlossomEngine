//! Top-down minimap drawn with egui (a dedicated gizmo layer also draws the camera
//! frustum in the world so the two views agree).

use bevy::prelude::*;
use bevy_egui::egui::{Align2, Color32, Stroke};

use crate::camera::EditorCameraTag;
use crate::scene::{EntityKind, SceneGraph};
use crate::theme::{palette, Theme};

#[derive(Resource, Clone, Debug)]
pub struct MinimapState {
    pub enabled: bool,
    /// World units covered by the square (half extent).
    pub extent: f32,
}

impl Default for MinimapState {
    fn default() -> Self {
        Self {
            enabled: true,
            extent: 18.0,
        }
    }
}

/// Paints the minimap into a square at `top_left`.
pub fn minimap(
    painter: &egui::Painter,
    top_left: egui::Pos2,
    graph: &SceneGraph,
    selection: &crate::core::Selection,
    state: &MinimapState,
    theme: Theme,
) {
    if !state.enabled {
        return;
    }
    let size = 136.0;
    let rect = egui::Rect::from_min_size(top_left, egui::vec2(size, size));
    painter.rect_filled(rect, 8.0, theme.panel_bg_alt().gamma_multiply(0.92));
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, theme.border()), egui::StrokeKind::Inside);

    let center = rect.center();
    let scale = size * 0.5 / state.extent;

    // Grid cross.
    painter.line_segment(
        [
            egui::pos2(rect.left(), center.y),
            egui::pos2(rect.right(), center.y),
        ],
        Stroke::new(1.0, palette::AXIS_Z.gamma_multiply(0.35)),
    );
    painter.line_segment(
        [
            egui::pos2(center.x, rect.top()),
            egui::pos2(center.x, rect.bottom()),
        ],
        Stroke::new(1.0, palette::AXIS_X.gamma_multiply(0.35)),
    );

    // Entities as dots, coloured by kind and by selection.
    for entity in graph.all_entities() {
        let Some(node) = graph.get(entity) else {
            continue;
        };
        if node.kind == EntityKind::Camera {
            continue;
        }
        let Some(position) = graph.positions.get(&entity).copied() else {
            continue;
        };
        let local = egui::pos2(
            center.x + position.x * scale,
            center.y + position.z * scale,
        );
        if !rect.contains(local) {
            continue;
        }
        let selected = selection.contains(entity);
        let color = if selected {
            theme.accent()
        } else {
            match node.kind {
                EntityKind::Light => Color32::from_rgb(255, 224, 130),
                EntityKind::Mesh => Color32::from_rgb(150, 180, 220),
                _ => theme.text_weak(),
            }
        };
        let radius = if selected { 3.2 } else { 2.0 };
        painter.circle_filled(local, radius, color);
    }

    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        "TOP VIEW",
        egui::FontId::proportional(8.0),
        theme.text_weak(),
    );
}

/// Draws the camera frustum + a faint ground rectangle in the world so the 3D view and
/// the minimap stay visually linked.
pub fn draw_minimap_gizmo(
    mut gizmos: Gizmos,
    minimap: Res<MinimapState>,
    state: Res<crate::core::EditorState>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCameraTag>>,
) {
    if !minimap.enabled || !state.play_mode.is_editing() {
        return;
    }
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    let extent = minimap.extent.min(40.0);
    // Outline of the minimap area, so the legend is self-explanatory.
    let corners = [
        Vec3::new(-extent, 0.02, -extent),
        Vec3::new(extent, 0.02, -extent),
        Vec3::new(extent, 0.02, extent),
        Vec3::new(-extent, 0.02, extent),
    ];
    for index in 0..4 {
        gizmos.line(
            corners[index],
            corners[(index + 1) % 4],
            Color::srgba(0.5, 0.62, 0.85, 0.22),
        );
    }

    // Camera frustum.
    let forward = transform.forward();
    let right = transform.right();
    let up = transform.up();
    let near = transform.translation() + *forward * 0.6;
    let far_distance = 3.2;
    let aspect = camera.logical_viewport_size().map(|s| s.x / s.y.max(1.0)).unwrap_or(1.6);
    let half_extent = far_distance * (60f32.to_radians() * 0.5).tan() * aspect;
    let far_center = transform.translation() + *forward * (0.6 + far_distance);
    let a = far_center + *right * half_extent + *up * half_extent / aspect;
    let b = far_center - *right * half_extent + *up * half_extent / aspect;
    let c = far_center - *right * half_extent - *up * half_extent / aspect;
    let d = far_center + *right * half_extent - *up * half_extent / aspect;
    let frustum_color = Color::srgba(0.95, 0.55, 0.72, 0.35);
    for corner in [a, b, c, d] {
        gizmos.line(transform.translation(), corner, frustum_color);
    }
    for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
        gizmos.line(from, to, frustum_color);
    }
}
