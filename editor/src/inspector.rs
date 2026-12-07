//! Reflection-driven component inspector.
//!
//! Every component registered with `#[derive(Reflect)] #[reflect(Component)]` shows up
//! here automatically: no per-component editor code required. Well-known components
//! (`Transform`, `Name`, materials, lights, procedural shapes) get custom widgets:
//! drag-vector fields, color pickers, shadow toggles, mesh parameter regeneration.

use bevy::ecs::reflect::{AppTypeRegistry, ReflectComponent};
use bevy::prelude::*;
use bevy::reflect::std_traits::ReflectDefault;
use bevy::reflect::{PartialReflect, ReflectRef};
use bevy_egui::egui::{self, Color32, DragValue, RichText, Ui};

use crate::entities::{PrimitiveShape, ProceduralMesh, ShapeParams};
use crate::scene::SceneGraph;
use crate::theme::Theme;

/// UI-only inspector state.
#[derive(Resource, Default)]
pub struct InspectorState {
    /// Component type paths collapsed by the user.
    pub collapsed: Vec<String>,
    /// Component type paths the user removed this frame (applied by the exclusive system).
    pub removed: Vec<String>,
    /// Type path of a component to insert (handled by the exclusive system).
    pub to_insert: Option<String>,
    pub add_component_search: String,
    pub show_advanced: bool,
}

impl InspectorState {
    pub fn is_collapsed(&self, type_path: &str) -> bool {
        self.collapsed.iter().any(|c| c == type_path)
    }

    pub fn toggle_collapsed(&mut self, type_path: &str) {
        if let Some(index) = self.collapsed.iter().position(|c| c == type_path) {
            self.collapsed.remove(index);
        } else {
            self.collapsed.push(type_path.to_string());
        }
    }
}

/// Components we never show in the inspector (noise).
const HIDDEN_COMPONENTS: &[&str] = &[
    "bevy_ecs::hierarchy::Children",
    "bevy_ecs::hierarchy::ChildOf",
    "bevy_render::view::visibility::InheritedVisibility",
    "bevy_render::view::visibility::ViewVisibility",
    "bevy_transform::components::transform::GlobalTransform",
    "bevy_picking::pointer::PointerInteraction",
    "bevy_ecs::name::Name",
];

/// Human-friendly label for a component type path.
fn component_label(type_path: &str) -> String {
    let short = type_path.rsplit("::").next().unwrap_or(type_path);
    match short {
        "Transform" => "Transform".into(),
        "Mesh3d" => "Mesh".into(),
        "MeshMaterial3d" => "Material".into(),
        "StandardMaterial" => "Material".into(),
        "Visibility" => "Visibility".into(),
        "Camera" => "Camera".into(),
        "Camera3d" => "3D Camera".into(),
        "PointLight" => "Point Light".into(),
        "DirectionalLight" => "Directional Light".into(),
        "SpotLight" => "Spot Light".into(),
        "ShapeParams" => "Shape".into(),
        other => {
            // Split CamelCase into words.
            let mut out = String::new();
            for (index, ch) in other.chars().enumerate() {
                if ch.is_uppercase() && index > 0 {
                    out.push(' ');
                }
                out.push(ch);
            }
            out
        }
    }
}

/// Icon shown next to a component header.
fn component_icon(type_path: &str) -> &'static str {
    let short = type_path.rsplit("::").next().unwrap_or(type_path);
    match short {
        "Transform" | "GlobalTransform" => "⤢",
        "Mesh3d" | "MeshMaterial3d" | "StandardMaterial" => "◈",
        "PointLight" | "DirectionalLight" | "SpotLight" | "AmbientLight" => "☀",
        "Camera" | "Camera3d" => "▣",
        "Visibility" => "◉",
        "ShapeParams" => "✧",
        _ => "⬡",
    }
}

/// Converts Bevy colors to egui.
fn color_to_egui(color: Color) -> Color32 {
    let srgba = color.to_srgba();
    Color32::from_rgba_unmultiplied(
        (srgba.red.clamp(0.0, 1.0) * 255.0) as u8,
        (srgba.green.clamp(0.0, 1.0) * 255.0) as u8,
        (srgba.blue.clamp(0.0, 1.0) * 255.0) as u8,
        (srgba.alpha.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn color_from_egui(color: Color32) -> Color {
    Color::srgba(
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
        color.a() as f32 / 255.0,
    )
}

/// Draws the inspector for the selected entity.
///
/// While playback is running the fields are read-only: editing components directly is a
/// document change, and the editor only allows those in edit mode.
pub fn draw_inspector(
    ui: &mut Ui,
    world: &mut World,
    theme: Theme,
    state: &mut InspectorState,
    selection: crate::core::Selection,
    graph: &SceneGraph,
    editable: bool,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("INSPECTOR")
                .size(11.0)
                .color(theme.text_weak())
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} selected", selection.count()))
                    .size(11.0)
                    .color(theme.text_weak()),
            );
        });
    });
    ui.add_space(2.0);

    let Some(entity) = selection.primary() else {
        empty_state(ui, theme);
        return;
    };

    // ---- header: name + kind ----
    let node = graph.get(entity);
    let name = node.map(|n| n.name.clone()).unwrap_or_else(|| "Entity".into());
    let kind = node.map(|n| n.kind).unwrap_or(crate::scene::EntityKind::Other);

    let mut new_name = name.clone();
    ui.horizontal(|ui| {
        ui.label(RichText::new(kind.icon()).size(16.0).color(theme.accent()));
        ui.add(
            egui::TextEdit::singleline(&mut new_name)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Body),
        );
        ui.label(
            RichText::new(format!("#{}", entity.index()))
                .size(10.0)
                .color(theme.text_weak()),
        );
    });
    if editable && new_name != name {
        if let Some(mut entity_name) = world.get_mut::<Name>(entity) {
            *entity_name = Name::new(new_name);
        } else {
            world.entity_mut(entity).insert(Name::new(new_name));
        }
    }
    ui.add_space(4.0);

    // ---- collect component paths ----
    // Clone the `Arc` so the read guard below borrows the registry handle, not `world`:
    // the panel needs mutable world access while the guard is still alive.
    let registry = world.resource::<AppTypeRegistry>().clone();
    let mut paths: Vec<String> = Vec::new();
    {
        let registry_read = registry.read();
        let entity_ref = world.get_entity(entity).ok();
        if let Some(entity_ref) = entity_ref {
            for registration in registry_read.iter() {
                let path = registration.type_info().type_path();
                if HIDDEN_COMPONENTS.iter().any(|hidden| *hidden == path) {
                    continue;
                }
                let Some(reflect_component) = registration.data::<ReflectComponent>() else {
                    continue;
                };
                if reflect_component.contains(&entity_ref) {
                    paths.push(path.to_string());
                }
            }
        }
    }
    // Transform first, then shape/material, then the rest alphabetically.
    paths.sort_by_key(|path| {
        let short = path.rsplit("::").next().unwrap_or(path);
        match short {
            "Transform" => 0,
            "ShapeParams" => 1,
            "Mesh3d" => 2,
            "MeshMaterial3d" => 3,
            "StandardMaterial" => 4,
            "PointLight" | "DirectionalLight" | "SpotLight" => 5,
            "Camera" | "Camera3d" => 6,
            _ => 10,
        }
    });

    let mut remove_request: Option<String> = None;

    egui::ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for path in &paths {
                let short = path.rsplit("::").next().unwrap_or(path).to_string();
                let collapsed = state.is_collapsed(path);
                ui.horizontal(|ui| {
                    let arrow = if collapsed { "▸" } else { "▾" };
                    let title = format!("{arrow}  {}  {}", component_icon(path), component_label(path));
                    let response = ui.add(
                        egui::Label::new(RichText::new(title).strong().color(theme.text()))
                            .sense(egui::Sense::click()),
                    );
                    if response.clicked() {
                        state.toggle_collapsed(path);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Never let the user delete Transform or the shape params.
                        if editable && short != "Transform" && short != "ShapeParams" {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("✕").size(11.0).color(theme.text_weak()),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Remove component")
                                .clicked()
                            {
                                remove_request = Some(path.clone());
                            }
                        }
                    });
                });

                if !collapsed {
                    // Component fields write straight into the world, so they are only
                    // interactive in edit mode (headers still collapse while playing).
                    ui.add_enabled_ui(editable, |ui| {
                        egui::Frame::new()
                            .fill(theme.panel_bg_alt())
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .corner_radius(egui::CornerRadius::same(8))
                            .show(ui, |ui| {
                                draw_component(ui, world, entity, path, &short, theme);
                            });
                    });
                }
                ui.add_space(4.0);
            }

            ui.add_enabled_ui(editable, |ui| {
                add_component_menu(ui, world, &registry, theme, state, entity);
            });
        });

    // ---- deferred world edits ----
    if let Some(path) = remove_request {
        remove_component(world, entity, &path);
    }
    if let Some(path) = state.to_insert.take() {
        insert_component(world, entity, &path);
    }
    for path in state.removed.drain(..) {
        remove_component(world, entity, &path);
    }
}

fn empty_state(ui: &mut Ui, theme: Theme) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("◇").size(34.0).color(theme.border()));
        ui.add_space(6.0);
        ui.label(
            RichText::new("Nothing selected")
                .size(13.0)
                .color(theme.text_weak()),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new("Click an object in the viewport or outliner\nto inspect its components.")
                .size(11.0)
                .color(theme.text_weak()),
        );
    });
}

/// Renders a single component, with custom widgets for the well known ones.
fn draw_component(
    ui: &mut Ui,
    world: &mut World,
    entity: Entity,
    path: &str,
    short: &str,
    theme: Theme,
) {
    match short {
        "Transform" => {
            draw_transform(ui, world, entity, theme);
            if world.get::<crate::entities::ShapeParams>(entity).is_some() {
                draw_shape_params(ui, world, entity, theme);
            }
            return;
        }
        "MeshMaterial3d" => {
            draw_material(ui, world, entity, theme);
            return;
        }
        "StandardMaterial" => {
            draw_standard_material(ui, world, entity, theme);
            return;
        }
        "PointLight" => {
            draw_point_light(ui, world, entity, theme);
            return;
        }
        "DirectionalLight" => {
            draw_directional_light(ui, world, entity, theme);
            return;
        }
        "SpotLight" => {
            draw_spot_light(ui, world, entity, theme);
            return;
        }
        "ShapeParams" => {
            draw_shape_params(ui, world, entity, theme);
            draw_shape_info(ui, world, entity, theme);
            return;
        }
        "Visibility" => {
            draw_visibility(ui, world, entity, theme);
            return;
        }
        "Camera" => {
            draw_camera(ui, world, entity, theme);
            return;
        }
        _ => {}
    }

    // ---- generic: reflect the component and walk its fields ----
    let registry = world.resource::<AppTypeRegistry>().clone();
    let snapshot = {
        let registry_read = registry.read();
        let Some(registration) = registry_read.get_with_type_path(path) else {
            ui.label(RichText::new("unregistered").color(theme.text_weak()));
            return;
        };
        let Some(reflect_component) = registration.data::<ReflectComponent>() else {
            return;
        };
        let Ok(entity_ref) = world.get_entity(entity) else {
            return;
        };
        reflect_component.reflect(&entity_ref).map(|v| v.clone_value())
    };
    let Some(mut value) = snapshot else {
        return;
    };
    let mut changed = false;
    draw_reflected(ui, value.as_partial_reflect_mut(), 0, theme, &mut changed);

    if changed {
        let registry_read = registry.read();
        if let Some(registration) = registry_read.get_with_type_path(path) {
            if let Some(reflect_component) = registration.data::<ReflectComponent>() {
                if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                    reflect_component.apply(&mut entity_mut, value.as_partial_reflect());
                }
            }
        }
    }
}

/// Generic recursive walk over a reflected value.
fn draw_reflected(
    ui: &mut Ui,
    value: &mut dyn PartialReflect,
    depth: usize,
    theme: Theme,
    changed: &mut bool,
) {
    // Bevy's `Color` is an enum; give it a color picker rather than raw variant data.
    if let Some(color) = value.try_downcast_mut::<Color>() {
        let mut egui_color = color_to_egui(*color);
        if ui.color_edit_button_srgba(&mut egui_color).changed() {
            *color = color_from_egui(egui_color);
            *changed = true;
        }
        return;
    }

    match value.reflect_ref() {
        ReflectRef::Struct(inner) => {
            // Snapshot the fields first: the `inner` borrow lives as long as this match
            // arm, and the write-back below needs `&mut *value`.
            let mut fields: Vec<(String, Box<dyn PartialReflect>)> = Vec::new();
            for index in 0..inner.field_len() {
                let name = inner.name_at(index).unwrap_or("?").to_string();
                if let Some(field) = inner.field_at(index) {
                    fields.push((name, field.clone_value()));
                }
            }
            for (index, (name, mut cloned)) in fields.into_iter().enumerate() {
                let mut field_changed = false;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(pretty_field(&name))
                            .size(11.0)
                            .color(theme.text_weak()),
                    );
                    draw_reflected(
                        ui,
                        cloned.as_partial_reflect_mut(),
                        depth + 1,
                        theme,
                        &mut field_changed,
                    );
                });
                if field_changed {
                    if let Ok(structure) = value.reflect_mut().as_struct() {
                        if let Some(target) = structure.field_at_mut(index) {
                            target.apply(cloned.as_partial_reflect());
                        }
                    }
                    *changed = true;
                }
            }
        }
        ReflectRef::TupleStruct(inner) => {
            // Same snapshot-then-write pattern as the struct arm above.
            let mut fields: Vec<Box<dyn PartialReflect>> = Vec::new();
            for index in 0..inner.field_len() {
                if let Some(field) = inner.field(index) {
                    fields.push(field.clone_value());
                }
            }
            for (index, mut cloned) in fields.into_iter().enumerate() {
                let mut field_changed = false;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("#{index}"))
                            .size(11.0)
                            .color(theme.text_weak()),
                    );
                    draw_reflected(
                        ui,
                        cloned.as_partial_reflect_mut(),
                        depth + 1,
                        theme,
                        &mut field_changed,
                    );
                });
                if field_changed {
                    if let Ok(structure) = value.reflect_mut().as_tuple_struct() {
                        if let Some(target) = structure.field_mut(index) {
                            target.apply(cloned.as_partial_reflect());
                        }
                    }
                    *changed = true;
                }
            }
        }
        ReflectRef::List(list) => {
            ui.label(
                RichText::new(format!("{} item(s)", list.len()))
                    .size(11.0)
                    .color(theme.text_weak()),
            );
        }
        ReflectRef::Map(map) => {
            ui.label(
                RichText::new(format!("{} entr(ies)", map.len()))
                    .size(11.0)
                    .color(theme.text_weak()),
            );
        }
        ReflectRef::Enum(inner) => {
            ui.label(
                RichText::new(inner.variant_name())
                    .size(11.0)
                    .color(theme.accent()),
            );
        }
        _ => draw_leaf(ui, value, theme, changed),
    }
}

fn pretty_field(name: &str) -> String {
    let mut out = String::new();
    for (index, ch) in name.chars().enumerate() {
        if index == 0 {
            out.extend(ch.to_uppercase());
        } else if ch == '_' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Leaf widgets for primitive reflected values.
fn draw_leaf(ui: &mut Ui, value: &mut dyn PartialReflect, theme: Theme, changed: &mut bool) {
    if let Some(number) = value.try_downcast_mut::<f32>() {
        let mut edited = *number;
        if ui.add(DragValue::new(&mut edited).speed(0.02).fixed_decimals(3)).changed() {
            *number = edited;
            *changed = true;
        }
        return;
    }
    if let Some(number) = value.try_downcast_mut::<f64>() {
        let mut edited = *number;
        if ui.add(DragValue::new(&mut edited).speed(0.02)).changed() {
            *number = edited;
            *changed = true;
        }
        return;
    }
    if let Some(flag) = value.try_downcast_mut::<bool>() {
        if ui.checkbox(flag, "").changed() {
            *changed = true;
        }
        return;
    }
    if let Some(number) = value.try_downcast_mut::<u32>() {
        let mut edited = *number;
        if ui.add(DragValue::new(&mut edited).speed(1.0).range(0..=1_000_000u32)).changed() {
            *number = edited;
            *changed = true;
        }
        return;
    }
    if let Some(number) = value.try_downcast_mut::<usize>() {
        let mut edited = *number;
        if ui.add(DragValue::new(&mut edited).speed(1.0).range(0..=1_000_000usize)).changed() {
            *number = edited;
            *changed = true;
        }
        return;
    }
    if let Some(number) = value.try_downcast_mut::<i32>() {
        let mut edited = *number;
        if ui.add(DragValue::new(&mut edited).speed(1.0)).changed() {
            *number = edited;
            *changed = true;
        }
        return;
    }
    if let Some(text) = value.try_downcast_mut::<String>() {
        if ui.text_edit_singleline(text).changed() {
            *changed = true;
        }
        return;
    }
    if let Some(vector) = value.try_downcast_mut::<Vec3>() {
        let mut components = [vector.x, vector.y, vector.z];
        ui.horizontal(|ui| {
            for (index, axis) in ['X', 'Y', 'Z'].iter().enumerate() {
                ui.label(RichText::new(axis.to_string()).size(10.0).color(axis_color(*axis)));
                if ui
                    .add(DragValue::new(&mut components[index]).speed(0.02).fixed_decimals(3))
                    .changed()
                {
                    *changed = true;
                }
            }
        });
        *vector = Vec3::from_array(components);
        return;
    }
    if let Some(vector) = value.try_downcast_mut::<Vec2>() {
        let mut components = [vector.x, vector.y];
        ui.horizontal(|ui| {
            for (index, axis) in ['X', 'Y'].iter().enumerate() {
                ui.label(RichText::new(axis.to_string()).size(10.0).color(axis_color(*axis)));
                if ui
                    .add(DragValue::new(&mut components[index]).speed(0.02).fixed_decimals(3))
                    .changed()
                {
                    *changed = true;
                }
            }
        });
        *vector = Vec2::from_array(components);
        return;
    }
    // Unknown leaf: show its type so the field is still discoverable.
    ui.label(
        RichText::new(value.reflect_type_path())
            .size(10.0)
            .color(theme.text_weak()),
    );
}

// ---------------------------------------------------------------------------------------
// Custom editors
// ---------------------------------------------------------------------------------------

fn axis_color(axis: char) -> Color32 {
    match axis {
        'X' => crate::theme::palette::AXIS_X,
        'Y' => crate::theme::palette::AXIS_Y,
        _ => crate::theme::palette::AXIS_Z,
    }
}

fn draw_transform(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut transform) = world.get_mut::<Transform>(entity) else {
        ui.label(RichText::new("No Transform").color(theme.text_weak()));
        return;
    };

    // Position. Editing through a `DragValue` on each component borrows the guard three
    // times inside one closure, so edit a plain copy and write it back afterwards.
    let mut translation = [transform.translation.x, transform.translation.y, transform.translation.z];
    let mut position_changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Position").size(11.0).color(theme.text_weak()));
        for (index, axis) in ['X', 'Y', 'Z'].iter().enumerate() {
            ui.label(RichText::new(axis.to_string()).size(10.0).color(axis_color(*axis)));
            if ui
                .add(
                    DragValue::new(&mut translation[index])
                        .speed(0.01)
                        .fixed_decimals(3)
                        .max_decimals(4),
                )
                .changed()
            {
                position_changed = true;
            }
        }
    });
    if position_changed {
        transform.translation = Vec3::from_array(translation);
    }

    // Rotation as Euler degrees.
    let (ex, ey, ez) = transform.rotation.to_euler(EulerRot::YXZ);
    let mut euler = [ey.to_degrees(), ex.to_degrees(), ez.to_degrees()];
    let original = euler;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Rotation").size(11.0).color(theme.text_weak()));
        for (index, label) in ["Y", "X", "Z"].iter().enumerate() {
            ui.label(
                RichText::new(*label)
                    .size(10.0)
                    .color(axis_color(label.chars().next().unwrap())),
            );
            ui.add(
                DragValue::new(&mut euler[index])
                    .speed(0.5)
                    .suffix("°")
                    .fixed_decimals(1),
            );
        }
    });
    if euler != original {
        transform.rotation = Quat::from_euler(
            EulerRot::YXZ,
            euler[0].to_radians(),
            euler[1].to_radians(),
            euler[2].to_radians(),
        );
    }

    // Scale with a reset button (same copy-then-write-back dance as the position row).
    let mut scale = [transform.scale.x, transform.scale.y, transform.scale.z];
    let mut scale_changed = false;
    let mut reset_scale = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Scale").size(11.0).color(theme.text_weak()));
        for (index, axis) in ['X', 'Y', 'Z'].iter().enumerate() {
            ui.label(RichText::new(axis.to_string()).size(10.0).color(axis_color(*axis)));
            if ui
                .add(DragValue::new(&mut scale[index]).speed(0.01).fixed_decimals(3))
                .changed()
            {
                scale_changed = true;
            }
        }
        if ui.small_button("1").on_hover_text("Reset scale").clicked() {
            reset_scale = true;
        }
    });
    if reset_scale {
        transform.scale = Vec3::ONE;
    } else if scale_changed {
        transform.scale = Vec3::from_array(scale);
    }
}

fn draw_shape_params(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut params) = world.get_mut::<ShapeParams>(entity).map(|p| *p) else {
        return;
    };
    let (label_a, _, label_b, _) = params.shape.defaults();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(params.shape.glyph()).size(14.0).color(theme.accent()));
        egui::ComboBox::from_id_salt(("shape", entity.index()))
            .selected_text(params.shape.label())
            .width(130.0)
            .show_ui(ui, |ui| {
                for shape in PrimitiveShape::all() {
                    if ui
                        .selectable_label(params.shape == shape, shape.label())
                        .clicked()
                    {
                        let (_, a, _, b) = shape.defaults();
                        params.shape = shape;
                        params.a = a;
                        params.b = b;
                        changed = true;
                    }
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(label_a).size(11.0).color(theme.text_weak()));
        if ui.add(DragValue::new(&mut params.a).speed(0.01).range(0.01..=200.0).fixed_decimals(3)).changed() {
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new(label_b).size(11.0).color(theme.text_weak()));
        if ui.add(DragValue::new(&mut params.b).speed(0.01).range(0.01..=200.0).fixed_decimals(3)).changed() {
            changed = true;
        }
    });

    if changed {
        if let Some(mut current) = world.get_mut::<ShapeParams>(entity) {
            *current = params;
        }
        // `apply_pending_mesh_edits` owns mesh regeneration for `ProceduralMesh` entities;
        // other entities with shape params get their geometry refreshed here.
        if world.get::<ProceduralMesh>(entity).is_none() {
            let new_mesh = {
                let mut meshes = world.resource_mut::<Assets<Mesh>>();
                meshes.add(params.build_mesh())
            };
            world.entity_mut(entity).insert(Mesh3d(new_mesh));
        }
    }
}

fn draw_shape_info(ui: &mut Ui, world: &World, entity: Entity, theme: Theme) {
    if let Some(mesh) = world.get::<Mesh3d>(entity) {
        ui.label(
            RichText::new(format!("Mesh handle {:?}", mesh.0.id()))
                .size(10.0)
                .color(theme.text_weak()),
        );
    }
}

fn draw_material(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let handle = world
        .get::<MeshMaterial3d<StandardMaterial>>(entity)
        .map(|m| m.0.clone());
    let Some(handle) = handle else {
        ui.label(RichText::new("No material").color(theme.text_weak()));
        return;
    };

    // Material preset switcher.
    ui.horizontal(|ui| {
        ui.label(RichText::new("Preset").size(11.0).color(theme.text_weak()));
        let current = world
            .resource::<crate::entities::MeshLibrary>()
            .materials
            .iter()
            .find(|(_, h)| **h == handle)
            .map(|(name, _)| name.clone())
            .unwrap_or_else(|| "Custom".into());
        egui::ComboBox::from_id_salt(("material_preset", entity.index()))
            .selected_text(current.clone())
            .width(140.0)
            .show_ui(ui, |ui| {
                let presets: Vec<(String, Handle<StandardMaterial>)> = world
                    .resource::<crate::entities::MeshLibrary>()
                    .materials
                    .iter()
                    .map(|(name, handle)| (name.clone(), handle.clone()))
                    .collect();
                for (name, preset_handle) in presets {
                    if ui.selectable_label(current == name, &name).clicked() {
                        world
                            .entity_mut(entity)
                            .insert(MeshMaterial3d(preset_handle));
                    }
                }
            });
    });

    // Color/shader fields of the actual material asset.
    let mut material = world
        .resource::<Assets<StandardMaterial>>()
        .get(&handle)
        .cloned();
    if let Some(material) = material.as_mut() {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Base").size(11.0).color(theme.text_weak()));
            let mut color = color_to_egui(material.base_color);
            if ui.color_edit_button_srgba(&mut color).changed() {
                material.base_color = color_from_egui(color);
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Metallic").size(11.0).color(theme.text_weak()));
            changed |= ui
                .add(egui::Slider::new(&mut material.metallic, 0.0..=1.0).show_value(false))
                .changed();
            ui.label(
                RichText::new(format!("{:.2}", material.metallic))
                    .size(10.0)
                    .color(theme.text_weak()),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Roughness").size(11.0).color(theme.text_weak()));
            changed |= ui
                .add(
                    egui::Slider::new(&mut material.perceptual_roughness, 0.0..=1.0)
                        .show_value(false),
                )
                .changed();
            ui.label(
                RichText::new(format!("{:.2}", material.perceptual_roughness))
                    .size(10.0)
                    .color(theme.text_weak()),
            );
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Emissive").size(11.0).color(theme.text_weak()));
            let mut emissive = color_to_egui(Color::LinearRgba(material.emissive));
            if ui.color_edit_button_srgba(&mut emissive).changed() {
                material.emissive = color_from_egui(emissive).to_linear();
                changed = true;
            }
        });
        if ui.checkbox(&mut material.unlit, "Unlit").changed() {
            changed = true;
        }
        if ui
            .checkbox(&mut material.double_sided, "Double sided")
            .changed()
        {
            changed = true;
        }

        if changed {
            if let Some(asset) = world
                .resource_mut::<Assets<StandardMaterial>>()
                .get_mut(&handle)
            {
                *asset = material.clone();
            }
        }
    } else {
        ui.label(RichText::new("Material asset missing").color(theme.text_weak()));
    }
}

fn draw_standard_material(ui: &mut Ui, _world: &mut World, _entity: Entity, theme: Theme) {
    ui.label(
        RichText::new("Edit the material through its preset above.")
            .size(11.0)
            .color(theme.text_weak()),
    );
}

fn draw_point_light(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut light) = world.get_mut::<PointLight>(entity) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color").size(11.0).color(theme.text_weak()));
        let mut color = color_to_egui(light.color);
        if ui.color_edit_button_srgba(&mut color).changed() {
            light.color = color_from_egui(color);
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Intensity").size(11.0).color(theme.text_weak()));
        ui.add(
            DragValue::new(&mut light.intensity)
                .speed(500.0)
                .range(0.0..=2_000_000.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Range").size(11.0).color(theme.text_weak()));
        ui.add(DragValue::new(&mut light.range).speed(0.1).range(0.0..=400.0));
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Radius").size(11.0).color(theme.text_weak()));
        ui.add(DragValue::new(&mut light.radius).speed(0.01).range(0.0..=10.0));
    });
    ui.checkbox(&mut light.shadows_enabled, "Cast shadows");
}

fn draw_directional_light(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut light) = world.get_mut::<DirectionalLight>(entity) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color").size(11.0).color(theme.text_weak()));
        let mut color = color_to_egui(light.color);
        if ui.color_edit_button_srgba(&mut color).changed() {
            light.color = color_from_egui(color);
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Illuminance").size(11.0).color(theme.text_weak()));
        ui.add(
            DragValue::new(&mut light.illuminance)
                .speed(50.0)
                .range(0.0..=200_000.0),
        );
    });
    ui.checkbox(&mut light.shadows_enabled, "Cast shadows");
}

fn draw_spot_light(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut light) = world.get_mut::<SpotLight>(entity) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color").size(11.0).color(theme.text_weak()));
        let mut color = color_to_egui(light.color);
        if ui.color_edit_button_srgba(&mut color).changed() {
            light.color = color_from_egui(color);
        }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Intensity").size(11.0).color(theme.text_weak()));
        ui.add(
            DragValue::new(&mut light.intensity)
                .speed(500.0)
                .range(0.0..=2_000_000.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("Inner").size(11.0).color(theme.text_weak()));
        ui.add(
            DragValue::new(&mut light.inner_angle)
                .speed(0.01)
                .range(0.0..=1.5),
        );
        ui.label(RichText::new("Outer").size(11.0).color(theme.text_weak()));
        ui.add(
            DragValue::new(&mut light.outer_angle)
                .speed(0.01)
                .range(0.0..=1.5),
        );
    });
    ui.checkbox(&mut light.shadows_enabled, "Cast shadows");
}

fn draw_visibility(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut visibility) = world.get_mut::<Visibility>(entity) else {
        return;
    };
    let visible = *visibility != Visibility::Hidden;
    let mut new_visible = visible;
    ui.checkbox(&mut new_visible, "Visible");
    if new_visible != visible {
        *visibility = if new_visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    ui.label(
        RichText::new(format!("{:?}", *visibility))
            .size(10.0)
            .color(theme.text_weak()),
    );
}

fn draw_camera(ui: &mut Ui, world: &mut World, entity: Entity, theme: Theme) {
    let Some(mut camera) = world.get_mut::<Camera>(entity) else {
        return;
    };
    ui.checkbox(&mut camera.is_active, "Active");
    ui.horizontal(|ui| {
        ui.label(RichText::new("Order").size(11.0).color(theme.text_weak()));
        ui.add(DragValue::new(&mut camera.order).speed(1.0));
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("HDR").size(11.0).color(theme.text_weak()));
        ui.checkbox(&mut camera.hdr, "");
    });
}

// ---------------------------------------------------------------------------------------
// Add / remove components
// ---------------------------------------------------------------------------------------

fn add_component_menu(
    ui: &mut Ui,
    world: &mut World,
    registry: &AppTypeRegistry,
    theme: Theme,
    state: &mut InspectorState,
    entity: Entity,
) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Add component").size(11.0).color(theme.text_weak()));
        ui.add(
            egui::TextEdit::singleline(&mut state.add_component_search)
                .hint_text("search…")
                .desired_width(140.0),
        );
    });

    let available: Vec<(String, String)> = {
        let registry = registry.read();
        let entity_ref = world.get_entity(entity).ok();
        let mut list = Vec::new();
        for registration in registry.iter() {
            let path = registration.type_info().type_path().to_string();
            if HIDDEN_COMPONENTS.iter().any(|hidden| *hidden == path) {
                continue;
            }
            let Some(reflect_component) = registration.data::<ReflectComponent>() else {
                continue;
            };
            if let Some(entity_ref) = entity_ref {
                if reflect_component.contains(&entity_ref) {
                    continue;
                }
            }
            // Only components that can be default-constructed are useful here.
            if registration.data::<ReflectDefault>().is_none() {
                continue;
            }
            let label = component_label(&path);
            if !state.add_component_search.is_empty()
                && !path
                    .to_lowercase()
                    .contains(&state.add_component_search.to_lowercase())
            {
                continue;
            }
            list.push((path, label));
        }
        list.sort_by(|a, b| a.1.cmp(&b.1));
        list
    };

    let mut to_insert = None;
    egui::ScrollArea::vertical()
        .id_salt("add_component")
        .max_height(140.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (path, label) in available {
                if ui.selectable_label(false, label).clicked() {
                    to_insert = Some(path);
                }
            }
        });
    if let Some(path) = to_insert {
        state.to_insert = Some(path);
    }
}

fn insert_component(world: &mut World, entity: Entity, path: &str) {
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry_read = registry.read();
    let Some(registration) = registry_read.get_with_type_path(path) else {
        return;
    };
    let Some(reflect_default) = registration.data::<ReflectDefault>() else {
        return;
    };
    let Some(reflect_component) = registration.data::<ReflectComponent>() else {
        return;
    };
    let default_value = reflect_default.default();
    if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
        reflect_component.insert(&mut entity_mut, default_value.as_partial_reflect(), &registry_read);
    }
}

fn remove_component(world: &mut World, entity: Entity, path: &str) {
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry_read = registry.read();
    let Some(registration) = registry_read.get_with_type_path(path) else {
        return;
    };
    let Some(reflect_component) = registration.data::<ReflectComponent>() else {
        return;
    };
    if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
        reflect_component.remove(&mut entity_mut);
    }
}

/// Registers the editor's own reflected component types (called at startup).
pub fn register_editor_types(mut commands: Commands) {
    commands.queue(crate::registry::register_types_cmd);
}

/// Applies queued inspector edits that need exclusive world access (mesh regeneration).
pub fn apply_pending_mesh_edits(world: &mut World) {
    let mut entities = Vec::new();
    {
        let mut query = world.query_filtered::<Entity, (With<ProceduralMesh>, Changed<ShapeParams>)>();
        entities.extend(query.iter(world));
    }
    for entity in entities {
        let params = world.get::<ShapeParams>(entity).copied();
        if let Some(params) = params {
            let mesh = world
                .resource_mut::<Assets<Mesh>>()
                .add(params.build_mesh());
            world.entity_mut(entity).insert(Mesh3d(mesh));
        }
    }
}

