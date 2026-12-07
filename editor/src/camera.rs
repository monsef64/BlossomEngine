//! Controllable camera: [`EditorCamera`] is either an orbit rig around a pivot or a
//! free-flying first-person camera. Both are driven by mouse and keyboard and mirrored
//! into a resource so egui panels can read the pivot/speed/orientation.

use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::input::EguiWantsInput;

use crate::core::{EditorState, Selection};
use crate::scene::SceneGraph;

/// Marks the camera the editor drives (there is exactly one).
#[derive(Component)]
pub struct EditorCameraTag;

/// Orbit / fly parameters. The `Transform` of the tagged camera is derived from these
/// every frame, so UI edits and keyboard input share a single source of truth.
#[derive(Resource, Clone, Debug)]
pub struct EditorCamera {
    /// Point the orbit rig looks at.
    pub pivot: Vec3,
    /// Horizontal angle in radians.
    pub yaw: f32,
    /// Vertical angle in radians (positive = looking down).
    pub pitch: f32,
    /// Orbit radius.
    pub distance: f32,
    /// Perspective field of view in degrees.
    pub fov_deg: f32,
    /// Fly speed in units/second.
    pub speed: f32,
    /// When `true` the camera flies freely instead of orbiting.
    pub fly: bool,
    /// Eye position while flying.
    pub fly_position: Vec3,
}

impl Default for EditorCamera {
    fn default() -> Self {
        Self {
            pivot: Vec3::new(0.0, 1.0, 0.0),
            yaw: 0.62,
            pitch: 0.36,
            distance: 15.0,
            fov_deg: 60.0,
            speed: 9.0,
            fly: false,
            fly_position: Vec3::new(9.0, 7.0, 12.0),
        }
    }
}

impl EditorCamera {
    /// Position of the eye for the current parameters.
    pub fn eye(&self) -> Vec3 {
        if self.fly {
            return self.fly_position;
        }
        self.pivot + self.offset(self.distance)
    }

    fn offset(&self, distance: f32) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // Positive pitch looks down at the pivot from above.
        Vec3::new(cp * sy, sp, cp * cy) * distance
    }

    pub fn rotation(&self) -> Quat {
        let forward = (self.pivot - self.eye()).normalize_or_zero();
        if self.fly {
            Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0)
        } else if forward == Vec3::ZERO {
            Quat::IDENTITY
        } else {
            Transform::default().looking_to(forward, Vec3::Y).rotation
        }
    }

    pub fn view_transform(&self) -> Transform {
        Transform::from_translation(self.eye()).with_rotation(self.rotation())
    }

    /// Applies the rig to a camera `Transform` (shared by startup and the input system).
    pub fn apply(&self, transform: &mut Transform, projection: Option<&mut Projection>) {
        let target = self.view_transform();
        transform.translation = target.translation;
        transform.rotation = target.rotation;
        if let Some(Projection::Perspective(perspective)) = projection {
            perspective.fov = self.fov_deg.to_radians();
        }
    }

    /// Sets the pivot and radius so `radius` fits the view.
    pub fn frame(&mut self, center: Vec3, radius: f32) {
        self.pivot = center;
        self.distance = (radius * 2.6).clamp(0.6, 800.0);
        self.pitch = 0.32;
        if self.fly {
            self.fly_position = center + self.offset(self.distance);
        }
    }

    pub fn reset(&mut self) {
        *self = EditorCamera::default();
    }
}

/// Filled by the UI (or shortcuts) when the viewport should frame something.
#[derive(Resource, Default)]
pub struct CameraFocusRequest {
    pub target: Option<(Vec3, f32)>,
}

/// Keeps the camera `Transform` and `Projection` in sync with the resource.
pub fn sync_camera_resource(
    camera: Res<EditorCamera>,
    mut query: Query<(&mut Transform, &mut Projection), With<EditorCameraTag>>,
) {
    let Ok((mut transform, mut projection)) = query.single_mut() else {
        return;
    };

    camera.apply(&mut transform, Some(projection.as_mut()));
}

/// Half-extents lookup for framing a selection.
fn entity_radius(
    graph: &SceneGraph,
    entity: Entity,
    transform: &GlobalTransform,
    params: Option<&crate::entities::ShapeParams>,
) -> f32 {
    let base = match params {
        Some(params) => params.bounding_radius(),
        None => match graph.get(entity).map(|n| n.kind) {
            Some(crate::scene::EntityKind::Light) => 0.6,
            _ => 1.0,
        },
    };
    base * transform.scale().max_element().max(0.2)
}

/// Applies input and UI requests to [`EditorCamera`].
pub fn editor_camera_controller(
    time: Res<Time>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    window: Query<&Window, With<PrimaryWindow>>,
    egui_wants: Res<EguiWantsInput>,
    mut camera: ResMut<EditorCamera>,
    mut focus: ResMut<CameraFocusRequest>,
    mut state: ResMut<EditorState>,
    selection: Res<Selection>,
    graph: Res<SceneGraph>,
    transforms: Query<(&GlobalTransform, Option<&crate::entities::ShapeParams>)>,
    // The viewport rect reported by the UI, in logical points (0-size = no viewport).
    viewport: Option<Res<ViewportRect>>,
) {
    // ---- frame requests ----
    if let Some((center, radius)) = focus.target.take() {
        camera.frame(center, radius);
    }

    let (vp_min, vp_size) = viewport
        .as_ref()
        .map(|v| (v.min, v.size))
        .unwrap_or((Vec2::ZERO, Vec2::ZERO));
    let cursor_over_viewport = window
        .single()
        .ok()
        .and_then(|w| w.cursor_position())
        .map(|pos| {
            vp_size.x > 1.0
                && vp_size.y > 1.0
                && pos.x >= vp_min.x
                && pos.y >= vp_min.y
                && pos.x <= vp_min.x + vp_size.x
                && pos.y <= vp_min.y + vp_size.y
        })
        .unwrap_or(false);

    // ---- mouse deltas / scroll, accumulated ----
    let mut delta = Vec2::ZERO;
    for event in motion.read() {
        delta += event.delta;
    }
    let mut scroll = 0.0;
    for event in wheel.read() {
        scroll += event.y;
    }

    let zooming = scroll != 0.0 && cursor_over_viewport;
    if zooming {
        if camera.fly {
            camera.speed = (camera.speed * (1.0 + scroll * 0.12)).clamp(0.5, 120.0);
        } else {
            camera.distance = (camera.distance * (1.0 - scroll * 0.1)).clamp(0.4, 800.0);
        }
    }

    // Middle-drag pans. Right-drag orbits (or shift+right pans).
    let pan = buttons.pressed(MouseButton::Middle);
    let orbit = buttons.pressed(MouseButton::Right) && !keys.pressed(KeyCode::ShiftLeft);
    let shift_pan = buttons.pressed(MouseButton::Right) && keys.pressed(KeyCode::ShiftLeft);

    if cursor_over_viewport || buttons.pressed(MouseButton::Middle) {
        if pan || shift_pan {
            let scale = camera.distance * 0.0018;
            let right = camera.rotation() * Vec3::X;
            let up = camera.rotation() * Vec3::Y;
            let offset = -right * delta.x * scale + up * delta.y * scale;
            if camera.fly {
                camera.fly_position += offset;
            } else {
                camera.pivot += offset;
            }
        } else if orbit {
            // `rotation()` derives the view from yaw/pitch for both rigs, so the same drag
            // orbits around the pivot or free-looks in place depending on the mode.
            camera.yaw -= delta.x * 0.005;
            camera.pitch = (camera.pitch + delta.y * 0.005).clamp(-1.45, 1.45);
        }
    }

    // ---- keyboard ----
    let typing = egui_wants.wants_keyboard_input();

    // Transform tools share Q/W/E/R with camera movement; only move the camera in fly mode
    // or when Alt is held, so orbiting an object doesn't drift the view.
    let camera_keys =
        camera.fly || keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    let mut fly_axis = Vec3::ZERO;
    if !typing && camera_keys {
        if keys.pressed(KeyCode::KeyW) {
            fly_axis.z -= 1.0;
        }
        if keys.pressed(KeyCode::KeyS) {
            fly_axis.z += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) {
            fly_axis.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) {
            fly_axis.x += 1.0;
        }
        if keys.pressed(KeyCode::KeyE) {
            fly_axis.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyQ) {
            fly_axis.y -= 1.0;
        }
    }
    let boost = if keys.pressed(KeyCode::ShiftLeft) { 3.5 } else { 1.0 };
    if fly_axis != Vec3::ZERO {
        let rotation = camera.rotation();
        let move_delta = rotation * fly_axis.normalize() * camera.speed * boost * time.delta_secs();
        if camera.fly {
            camera.fly_position += move_delta;
        } else {
            // Orbit mode: WASD nudges the pivot (like Blender's numpad-less panning).
            camera.pivot += move_delta;
        }
    }

    // ---- frame selection with F ----
    if keys.just_pressed(KeyCode::KeyF) && !typing {
        if let Some(entity) = selection.primary() {
            if let Ok((transform, params)) = transforms.get(entity) {
                let radius = entity_radius(&graph, entity, transform, params);
                camera.frame(transform.translation(), radius);
            }
        } else {
            camera.reset();
        }
        state.status = "Framed view".into();
    }
}

/// The rectangle the egui viewport occupies, in logical points.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct ViewportRect {
    pub min: Vec2,
    pub size: Vec2,
}

impl ViewportRect {
    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.min.x
            && point.y >= self.min.y
            && point.x <= self.min.x + self.size.x
            && point.y <= self.min.y + self.size.y
    }

    pub fn center(&self) -> Vec2 {
        self.min + self.size * 0.5
    }
}

/// Ray for a screen-space pointer position in logical points, converted through the
/// camera's viewport. Returns `(origin, direction)` so it can be stored in resources.
pub fn screen_ray(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    screen: Vec2,
) -> Option<(Vec3, Vec3)> {
    camera
        .viewport_to_world(camera_transform, screen)
        .ok()
        // `Ray3d::direction` is a `Dir3`; unwrap it to a plain `Vec3` so the ray can be
        // stored in a resource and fed back into the drag maths.
        .map(|ray| (ray.origin, *ray.direction))
}

/// Convenience wrapper that looks the editor camera up in the world.
pub fn screen_ray_world(world: &mut World, screen: Vec2) -> Option<(Vec3, Vec3)> {
    let mut query = world.query_filtered::<(&Camera, &GlobalTransform), With<EditorCameraTag>>();
    query
        .iter(world)
        .next()
        .and_then(|(camera, transform)| screen_ray(camera, transform, screen))
}
