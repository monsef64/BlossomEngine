//! Viewport interaction: click-to-select, viewport manipulator (Q/W/E/R) and the world
//! grid overlay.
//!
//! The manipulator is drawn with `bevy_gizmos` in world space and hit-tested against the
//! cursor, so it behaves like a normal editor transform gizmo without needing a custom
//! render pass.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::camera::{screen_ray, EditorCameraTag, ViewportRect};
use crate::core::{EditorState, Selection, ToolMode};
use crate::scene::SceneGraph;

/// Axis being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn color(self) -> Color {
        match self {
            Axis::X => Color::srgb(0.93, 0.33, 0.36),
            Axis::Y => Color::srgb(0.44, 0.85, 0.44),
            Axis::Z => Color::srgb(0.36, 0.60, 0.96),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        }
    }

    pub fn unit(self) -> Vec3 {
        match self {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        }
    }
}

/// In-flight manipulator drag.
#[derive(Resource, Default)]
pub struct DragState {
    pub axis: Option<Axis>,
    pub entity: Option<Entity>,
    pub start_transform: Option<Transform>,
    /// Pointer position at drag start, in logical points.
    pub start_pointer: Vec2,
    /// Axis point closest to the pointer at drag start (world space).
    pub start_anchor: Vec3,
    /// Last generated status string, to avoid re-setting it every frame.
    pub last_status: String,
}

const AXIS_LENGTH: f32 = 1.6;
const AXIS_HIT_RADIUS: f32 = 12.0;

/// Closest point on the infinite line `origin + axis * t` to the ray.
fn closest_point_on_axis(ray_origin: Vec3, ray_dir: Vec3, origin: Vec3, axis: Vec3) -> Option<Vec3> {
    let w0 = origin - ray_origin;
    let a = axis.dot(axis);
    let b = axis.dot(ray_dir);
    let c = ray_dir.dot(ray_dir);
    let d = axis.dot(w0);
    let e = ray_dir.dot(w0);
    let denom = a * c - b * b;
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = (b * e - c * d) / denom;
    Some(origin + axis * t)
}

/// Distance in screen space between the pointer and the projected axis segment.
fn screen_distance_to_axis(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    origin: Vec3,
    axis: Vec3,
    pointer: Vec2,
) -> Option<f32> {
    let start = camera.world_to_viewport(camera_transform, origin).ok()?;
    let end = camera
        .world_to_viewport(camera_transform, origin + axis * AXIS_LENGTH)
        .ok()?;
    let segment = end - start;
    let length_sq = segment.length_squared();
    if length_sq < 1e-3 {
        return None;
    }
    let t = ((pointer - start).dot(segment) / length_sq).clamp(0.0, 1.0);
    let closest = start + segment * t;
    Some((pointer - closest).length())
}

/// Picks the axis under the cursor, if any.
pub fn axis_under_cursor(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    origin: Vec3,
    pointer: Vec2,
    tool: ToolMode,
) -> Option<Axis> {
    if !matches!(tool, ToolMode::Translate | ToolMode::Rotate | ToolMode::Scale) {
        return None;
    }
    let mut best: Option<(f32, Axis)> = None;
    for axis in [Axis::X, Axis::Y, Axis::Z] {
        if let Some(distance) =
            screen_distance_to_axis(camera, camera_transform, origin, axis.unit(), pointer)
        {
            if distance < AXIS_HIT_RADIUS && best.map(|(d, _)| distance < d).unwrap_or(true) {
                best = Some((distance, axis));
            }
        }
    }
    best.map(|(_, axis)| axis)
}

/// Starts a manipulator drag when the user presses the left button over an axis.
pub fn begin_drag_from_pick(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    viewport: Option<Res<ViewportRect>>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCameraTag>>,
    selection: Res<Selection>,
    state: Res<EditorState>,
    transforms: Query<&GlobalTransform>,
    mut drag: ResMut<DragState>,
    mut commands_queue: ResMut<crate::editor::CommandQueue>,
    mut transforms_mut: Query<&mut Transform>,
) {
    if !buttons.just_pressed(MouseButton::Left) || drag.axis.is_some() {
        return;
    }
    if !state.play_mode.is_editing() {
        return;
    }
    let Some(entity) = selection.primary() else {
        return;
    };
    let Some(viewport) = viewport else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };
    let Some(pointer) = window.cursor_position() else {
        return;
    };
    // The viewport rectangle only covers the 3D area, so panels never overlap it;
    // egui's own pointer capture would otherwise swallow every viewport click.
    if !viewport.contains(pointer) {
        return;
    }
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };
    let Ok(global) = transforms.get(entity) else {
        return;
    };
    let origin = global.translation();
    let Some(axis) = axis_under_cursor(camera, camera_transform, origin, pointer, state.tool) else {
        return;
    };
    let Some((ray_origin, ray_dir)) = screen_ray(camera, camera_transform, pointer) else {
        return;
    };
    let Some(anchor) = closest_point_on_axis(ray_origin, ray_dir, origin, axis.unit()) else {
        return;
    };
    let Ok(start_transform) = transforms_mut.get_mut(entity) else {
        return;
    };
    // One undo entry per drag, recorded before the first mutation. The command runs after
    // this set, but on the press frame the drag delta is still zero, so the snapshot is
    // taken against the untouched transform.
    let label = match state.tool {
        ToolMode::Translate => "Move",
        ToolMode::Rotate => "Rotate",
        ToolMode::Scale => "Scale",
        ToolMode::Select => "Transform",
    };
    commands_queue.push(crate::editor::EditorCommand::SnapshotSave(label.into()));
    drag.axis = Some(axis);
    drag.entity = Some(entity);
    drag.start_transform = Some(*start_transform);
    drag.start_pointer = pointer;
    drag.start_anchor = anchor;
}

/// Applies the drag delta every frame while the left button is held.
pub fn apply_drag(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCameraTag>>,
    mut drag: ResMut<DragState>,
    mut state: ResMut<EditorState>,
    mut transforms: Query<&mut Transform>,
) {
    let (Some(axis), Some(entity), Some(start_transform)) =
        (drag.axis, drag.entity, drag.start_transform)
    else {
        return;
    };
    if !buttons.pressed(MouseButton::Left) {
        drag.axis = None;
        drag.entity = None;
        drag.start_transform = None;
        return;
    }
    let Ok(window) = window.single() else {
        return;
    };
    let Some(pointer) = window.cursor_position() else {
        return;
    };
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };
    let Ok(mut transform) = transforms.get_mut(entity) else {
        return;
    };

    let origin = start_transform.translation;
    let Some((ray_origin, ray_dir)) = screen_ray(camera, camera_transform, pointer) else {
        return;
    };
    let Some(anchor) = closest_point_on_axis(ray_origin, ray_dir, origin, axis.unit()) else {
        return;
    };
    let world_delta = anchor - drag.start_anchor;

    match state.tool {
        ToolMode::Translate => {
            let mut delta = world_delta;
            if state.snap_enabled {
                let snap = state.translate_snap.max(0.0001);
                delta = (delta / snap).round() * snap;
            }
            transform.translation = origin + delta;
            drag.last_status = format!(
                "{}  {:.2}, {:.2}, {:.2}",
                axis.label(),
                transform.translation.x,
                transform.translation.y,
                transform.translation.z
            );
        }
        ToolMode::Rotate => {
            // Map the axis drag to an angle around that axis.
            let amount = world_delta.dot(axis.unit()) * 2.2;
            let mut angle = amount;
            if state.snap_enabled {
                let snap = state.rotate_snap_deg.to_radians().max(0.0001);
                angle = (angle / snap).round() * snap;
            }
            let rotation = Quat::from_axis_angle(axis.unit(), angle);
            transform.rotation = rotation * start_transform.rotation;
            drag.last_status = format!(
                "{}  {:.0}°",
                axis.label(),
                angle.to_degrees()
            );
        }
        ToolMode::Scale => {
            let amount = 1.0 + world_delta.dot(axis.unit()) * 0.9;
            let mut scale = amount.max(0.01);
            if state.snap_enabled {
                let snap = state.scale_snap.max(0.0001);
                scale = (scale / snap).round() * snap;
            }
            let mut new_scale = start_transform.scale;
            match axis {
                Axis::X => new_scale.x = start_transform.scale.x * scale,
                Axis::Y => new_scale.y = start_transform.scale.y * scale,
                Axis::Z => new_scale.z = start_transform.scale.z * scale,
            }
            transform.scale = new_scale;
            drag.last_status = format!(
                "{}  {:.2}",
                axis.label(),
                scale
            );
        }
        ToolMode::Select => {}
    }

    if !drag.last_status.is_empty() && state.status != drag.last_status {
        state.status = drag.last_status.clone();
    }
}

/// Draws the manipulator for the selected entity plus its selection outline.
pub fn draw_selection_gizmos(
    mut gizmos: Gizmos,
    selection: Res<Selection>,
    state: Res<EditorState>,
    drag: Res<DragState>,
    transforms: Query<&GlobalTransform>,
    meshes: Query<(
        Option<&Mesh3d>,
        Option<&crate::entities::ShapeParams>,
        Option<&PointLight>,
        Option<&SpotLight>,
        Option<&DirectionalLight>,
    )>,
) {
    if !state.play_mode.is_editing() {
        return;
    }
    for entity in &selection.entities {
        let Ok(global) = transforms.get(*entity) else {
            continue;
        };
        let origin = global.translation();
        let selected = *entity == selection.primary().unwrap_or(*entity);
        let outline = if selected {
            Color::srgba(1.0, 0.62, 0.78, 0.95)
        } else {
            Color::srgba(1.0, 0.75, 0.86, 0.45)
        };

        match meshes.get(*entity) {
            Ok((_, Some(params), _, _, _)) => {
                let scale = global.scale();
                let half = Vec3::new(
                    params.a.max(0.05) * scale.x * 0.5,
                    params.b.max(0.05) * scale.y * 0.5,
                    params.a.max(0.05) * scale.z * 0.5,
                );
                let corners = [
                    Vec3::new(-1.0, -1.0, -1.0),
                    Vec3::new(1.0, -1.0, -1.0),
                    Vec3::new(1.0, -1.0, 1.0),
                    Vec3::new(-1.0, -1.0, 1.0),
                    Vec3::new(-1.0, 1.0, -1.0),
                    Vec3::new(1.0, 1.0, -1.0),
                    Vec3::new(1.0, 1.0, 1.0),
                    Vec3::new(-1.0, 1.0, 1.0),
                ];
                let points: Vec<Vec3> = corners
                    .iter()
                    .map(|c| global.affine().transform_point3(*c * half))
                    .collect();
                for i in 0..4 {
                    gizmos.line(points[i], points[(i + 1) % 4], outline);
                    gizmos.line(points[i + 4], points[(i + 1) % 4 + 4], outline);
                    gizmos.line(points[i], points[i + 4], outline);
                }
            }
            Ok((_, None, Some(light), _, _)) => {
                gizmos
                    .sphere(Isometry3d::new(origin, Quat::IDENTITY), 0.22, Color::srgb(1.0, 0.86, 0.4));
                // Tint the cross with the light's own colour so the type is readable at a glance.
                let tint = light.color.to_srgba();
                let tinted = Color::srgba(tint.red, tint.green, tint.blue, 0.75);
                for direction in [Vec3::X, Vec3::Y, Vec3::Z] {
                    gizmos.line(origin, origin + direction * 0.45, tinted);
                    gizmos.line(origin, origin - direction * 0.45, tinted);
                }
            }
            Ok((_, None, _, Some(_), _)) | Ok((_, None, _, _, Some(_))) => {
                gizmos
                    .sphere(Isometry3d::new(origin, global.rotation()), 0.24, Color::srgb(1.0, 0.9, 0.5));
            }
            _ => {
                gizmos
                    .sphere(Isometry3d::new(origin, Quat::IDENTITY), 0.18, outline)
                    .resolution(12);
            }
        }

        if selected && state.play_mode.is_editing() {
            draw_manipulator(&mut gizmos, &state, &drag, origin, global.rotation());
        }
    }
}

fn draw_manipulator(
    gizmos: &mut Gizmos,
    state: &EditorState,
    drag: &DragState,
    origin: Vec3,
    rotation: Quat,
) {
    let active = drag.axis;
    let length = AXIS_LENGTH * 0.62;
    for axis in [Axis::X, Axis::Y, Axis::Z] {
        let unit = rotation * axis.unit();
        let color = if active == Some(axis) {
            axis.color().with_alpha(1.0)
        } else {
            axis.color().with_alpha(0.8)
        };
        let tip = origin + unit * length;
        match state.tool {
            ToolMode::Translate => {
                gizmos.arrow(origin, tip, color).with_tip_length(0.18);
            }
            ToolMode::Rotate => {
                let normal = Isometry3d::new(origin, rotation * rotation_for_axis(axis));
                gizmos
                    .circle(normal, length * 0.85, color)
                    .resolution(48);
            }
            ToolMode::Scale => {
                gizmos.line(origin, tip, color);
                let size = 0.07;
                let side = rotation * if axis == Axis::X { Vec3::Y } else { Vec3::X };
                gizmos.line(tip - side * size, tip + side * size, color);
                gizmos.line(tip + unit * size, tip - side * size, color);
                gizmos.line(tip + unit * size, tip + side * size, color);
            }
            ToolMode::Select => {}
        }
    }
}

fn rotation_for_axis(axis: Axis) -> Quat {
    match axis {
        Axis::X => Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Axis::Y => Quat::IDENTITY,
        Axis::Z => Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
    }
}

/// World grid + origin axes, drawn only while editing.
pub fn draw_grid_gizmo(mut gizmos: Gizmos, state: Res<EditorState>) {
    if !state.show_grid || !state.play_mode.is_editing() {
        return;
    }
    let cell = 1.0;
    let count = 40u32;
    let half = cell * count as f32 * 0.5;

    for index in 0..=count {
        let offset = index as f32 * cell - half;
        let minor = Color::srgba(0.42, 0.45, 0.52, 0.16);
        gizmos.line(
            Vec3::new(offset, 0.0, -half),
            Vec3::new(offset, 0.0, half),
            minor,
        );
        gizmos.line(
            Vec3::new(-half, 0.0, offset),
            Vec3::new(half, 0.0, offset),
            minor,
        );
    }
    // Every fifth line brighter.
    for index in (0..=count).step_by(5) {
        let offset = index as f32 * cell - half;
        let major = Color::srgba(0.5, 0.54, 0.62, 0.28);
        gizmos.line(
            Vec3::new(offset, 0.0, -half),
            Vec3::new(offset, 0.0, half),
            major,
        );
        gizmos.line(
            Vec3::new(-half, 0.0, offset),
            Vec3::new(half, 0.0, offset),
            major,
        );
    }

    if state.show_axes_overlay {
        let axis_length = half * 0.5;
        gizmos.line(Vec3::ZERO, Vec3::X * axis_length, Axis::X.color());
        gizmos.line(Vec3::ZERO, Vec3::Z * axis_length, Axis::Z.color());
    }
}
