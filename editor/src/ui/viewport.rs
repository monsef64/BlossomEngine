//! The 3D viewport: reserves a rectangle for the Bevy render, updates the camera
//! viewport, draws overlay chrome and turns clicks into world-space picking rays.

use bevy::prelude::*;
use bevy_egui::egui::{self, Align2, Color32, Sense, Stroke};

use crate::camera::{screen_ray_world, EditorCamera, ViewportRect};
use crate::core::ToolMode;
use crate::theme::{palette, Theme};

use super::EditorUi;

/// Draws the viewport frame, records [`ViewportRect`] and handles picking.
pub fn viewport(ui: &mut egui::Ui, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;
    let available = ui.available_rect_before_wrap();
    let (response, painter) = ui.allocate_painter(available.size(), Sense::click_and_drag());
    let rect = response.rect;

    // Transparent: the Bevy render target shows through the egui layer.
    painter.rect_filled(rect, 0.0, Color32::TRANSPARENT);

    // ---- publish the viewport rectangle ----
    let scale = ui.ctx().pixels_per_point();
    let viewport_rect = ViewportRect {
        min: Vec2::new(rect.min.x, rect.min.y),
        size: Vec2::new(rect.width(), rect.height()),
    };
    if let Some(mut stored) = world.get_resource_mut::<ViewportRect>() {
        *stored = viewport_rect;
    } else {
        world.insert_resource(viewport_rect);
    }
    super::apply_camera_viewport(world, viewport_rect, scale);

    let camera = world.resource::<EditorCamera>().clone();

    // ---- hovered world position (raycast against the y=0 plane) ----
    // bevy's `Camera::viewport_to_world` subtracts the camera viewport origin itself, so the
    // pointer is passed in window space (egui points == window logical px here).
    if let Some(pointer) = response.hover_pos() {
        if rect.contains(pointer) {
            if let Some(ray) = screen_ray_world(world, Vec2::new(pointer.x, pointer.y)) {
                let (origin, direction) = ray;
                if direction.y.abs() > 1e-4 {
                    let t = -origin.y / direction.y;
                    if t > 0.0 {
                        editor.state.cursor_world = Some(origin + direction * t);
                    }
                }
            }
        }
    } else {
        editor.state.cursor_world = None;
    }

    // ---- click picking ----
    // A click that ended a gizmo drag must not also re-pick the object under the cursor.
    let dragging = world
        .get_resource::<crate::gizmo_tools::DragState>()
        .map(|drag| drag.axis.is_some())
        .unwrap_or(false);
    if response.clicked() && !dragging {
        if let Some(pointer) = response.interact_pointer_pos() {
            if let Some(hit) = pick(world, Vec2::new(pointer.x, pointer.y)) {
                let additive = ui.input(|input| input.modifiers.shift);
                if additive {
                    editor.selection.toggle(hit);
                } else {
                    editor.selection.set_single(hit);
                }
            } else if !ui.input(|input| input.modifiers.shift) {
                editor.selection.clear();
            }
        }
    }

    // ---- chrome ----
    draw_corner_marks(&painter, rect, theme);
    draw_compass(&painter, rect.right_top() + egui::vec2(-46.0, 46.0), &camera, theme);

    painter.text(
        rect.left_top() + egui::vec2(12.0, 9.0),
        Align2::LEFT_TOP,
        format!(
            "{} camera  ·  {} tool",
            if camera.fly { "Fly" } else { "Orbit" },
            editor.state.tool.label()
        ),
        egui::FontId::proportional(11.0),
        theme.text_weak(),
    );
    painter.text(
        rect.left_top() + egui::vec2(12.0, 25.0),
        Align2::LEFT_TOP,
        match editor.state.tool {
            ToolMode::Select => "Click an object to select it · shift-click to add",
            ToolMode::Translate => "Drag an axis arrow · slider moves the selection",
            ToolMode::Rotate => "Drag an axis ring to rotate around it",
            ToolMode::Scale => "Drag an axis handle to scale along it",
        },
        egui::FontId::proportional(10.0),
        theme.text_weak(),
    );

    // ---- play overlay ----
    if editor.state.play_mode != crate::core::PlayMode::Editing {
        let (label, color) = match editor.state.play_mode {
            crate::core::PlayMode::Paused => ("PAUSED", palette::PAUSE),
            _ => ("PLAYING", palette::PLAY),
        };
        painter.text(
            rect.center_top() + egui::vec2(0.0, 10.0),
            Align2::CENTER_TOP,
            label,
            egui::FontId::proportional(13.0),
            color,
        );
        painter.rect_stroke(
            rect.shrink(1.0),
            0.0,
            Stroke::new(1.5, color.gamma_multiply(0.75)),
            egui::StrokeKind::Inside,
        );
    }

    // ---- selection chip ----
    let count = editor.selection.count();
    if count > 0 {
        let text = format!("{count} selected");
        let galley = painter.layout_no_wrap(
            text,
            egui::FontId::proportional(10.0),
            theme.text_weak(),
        );
        let chip_rect = egui::Rect::from_min_size(
            rect.left_bottom() + egui::vec2(12.0, -galley.size().y - 12.0),
            galley.size() + egui::vec2(14.0, 8.0),
        );
        painter.rect_filled(chip_rect, 6.0, theme.panel_bg_alt().gamma_multiply(0.9));
        painter.galley(chip_rect.min + egui::vec2(7.0, 4.0), galley, theme.text_weak());
    }

    // ---- minimap ----
    let minimap_size = 136.0;
    let minimap_origin =
        rect.right_bottom() - egui::vec2(minimap_size + 12.0, minimap_size + 12.0);
    crate::minimap::minimap(
        &painter,
        minimap_origin,
        &editor.graph,
        &editor.selection,
        &editor.minimap,
        theme,
    );
}

/// Returns the closest entity hit by the ray from `point` (logical viewport coords).
fn pick(world: &mut World, point: Vec2) -> Option<Entity> {
    let (origin, direction) = screen_ray_world(world, point)?;

    let mut query = world.query_filtered::<
        (Entity, &GlobalTransform, Option<&crate::entities::ShapeParams>),
        (With<crate::entities::PrimitiveShape>, Without<crate::persistence::NotInScene>),
    >();
    let mut best: Option<(Entity, f32)> = None;
    for (entity, transform, params) in query.iter(world) {
        // The shape gives the local extent; scaling the entity scales the pick volume too.
        let scale = transform.scale().max_element().max(0.01);
        let radius = params
            .map(|params| params.bounding_radius())
            .unwrap_or(0.6)
            * scale;
        let center = transform.translation();
        // Ray/sphere intersection.
        let to_center = center - origin;
        let along = to_center.dot(direction);
        if along < 0.0 {
            continue;
        }
        let closest = origin + direction * along;
        let distance = (closest - center).length();
        if distance <= radius {
            if best.map(|(_, t)| along < t).unwrap_or(true) {
                best = Some((entity, along));
            }
        }
    }
    best.map(|(entity, _)| entity)
}

fn draw_corner_marks(painter: &egui::Painter, rect: egui::Rect, theme: Theme) {
    let stroke = Stroke::new(1.0, theme.border());
    let length = 14.0;
    for (corner, dx, dy) in [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.left_bottom(), 1.0, -1.0),
        (rect.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([corner, corner + egui::vec2(length * dx, 0.0)], stroke);
        painter.line_segment([corner, corner + egui::vec2(0.0, length * dy)], stroke);
    }
}

fn draw_compass(
    painter: &egui::Painter,
    center: egui::Pos2,
    camera: &EditorCamera,
    theme: Theme,
) {
    let radius = 24.0;
    painter.circle_filled(center, radius + 7.0, theme.panel_bg_alt().gamma_multiply(0.85));
    painter.circle_stroke(center, radius + 7.0, Stroke::new(1.0, theme.border()));

    let rotation = camera.rotation();
    for (axis, color, label) in [
        (Vec3::X, palette::AXIS_X, "X"),
        (Vec3::Y, palette::AXIS_Y, "Y"),
        (Vec3::Z, palette::AXIS_Z, "Z"),
    ] {
        let direction = rotation.inverse() * axis;
        let end = center + egui::vec2(direction.x, -direction.y) * radius;
        if direction.length_squared() < 1e-6 {
            continue;
        }
        painter.line_segment([center, end], Stroke::new(1.6, color));
        let normalized = (end - center).normalized();
        painter.text(
            center + normalized * (radius + 9.0),
            Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(9.0),
            color,
        );
    }
}
