//! Left dock (hierarchy + assets), right dock (inspector + world) and the status bar.

use bevy::prelude::*;
use bevy_egui::egui::{self, RichText};

use crate::assets::AssetKind;
use crate::camera::EditorCameraTag;
use crate::editor::EditorCommand;
use crate::entities::{LightPreset, PrimitiveShape};
use crate::inspector::draw_inspector;
use crate::theme::Theme;

use super::{outliner, EditorUi, LeftTab};

// ---------------------------------------------------------------------------------------
// Left dock
// ---------------------------------------------------------------------------------------

pub fn left_panel(ui: &mut egui::Ui, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for (tab, label) in [
            (LeftTab::Outliner, "Hierarchy"),
            (LeftTab::Assets, "Assets"),
        ] {
            let selected = editor.ui.left_tab == tab;
            let text = RichText::new(label).size(12.0).color(if selected {
                theme.accent()
            } else {
                theme.text_weak()
            });
            if ui
                .add(
                    egui::Button::new(text)
                        .frame(selected)
                        .min_size(egui::vec2(78.0, 22.0)),
                )
                .clicked()
            {
                editor.ui.left_tab = tab;
                if tab == LeftTab::Assets {
                    editor.browser.refresh();
                }
            }
        }
    });
    ui.add_space(4.0);

    match editor.ui.left_tab {
        LeftTab::Outliner => outliner::outliner(ui, editor),
        LeftTab::Assets => assets_browser(ui, editor, world),
    }
}

/// Asset browser: saved scenes, material presets, mesh prefabs and lights.
fn assets_browser(ui: &mut egui::Ui, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;

    ui.horizontal(|ui| {
        for kind in AssetKind::all() {
            let selected = editor.browser.active_kind() == *kind;
            let text = RichText::new(kind.label()).size(11.0).color(if selected {
                theme.accent()
            } else {
                theme.text_weak()
            });
            if ui.add(egui::Button::new(text).frame(selected)).clicked() {
                editor.browser.kind = Some(*kind);
                editor.browser.refresh();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Button::new(RichText::new("⟳").size(11.0)).frame(false))
                .on_hover_text("Rescan assets")
                .clicked()
            {
                editor.browser.refresh();
            }
        });
    });
    ui.add(
        egui::TextEdit::singleline(&mut editor.browser.search)
            .hint_text("Filter assets…")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);

    let kind = editor.browser.active_kind();
    egui::ScrollArea::vertical()
        .id_salt("assets_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| match kind {
            AssetKind::Scenes => scenes_tab(ui, editor),
            AssetKind::Materials => materials_tab(ui, editor),
            AssetKind::Primitives => primitives_tab(ui, editor),
            AssetKind::Lights => lights_tab(ui, editor),
        });

    let _ = world;
}

fn scenes_tab(ui: &mut egui::Ui, editor: &mut EditorUi) {
    let theme = editor.ui.theme;
    if editor.browser.scenes.is_empty() {
        ui.label(
            RichText::new("No scenes saved yet.\nUse File ▸ Save as… to create one.")
                .size(11.0)
                .color(theme.text_weak()),
        );
    }
    let scenes = editor.browser.scenes.clone();
    for scene in scenes {
        if !editor.browser.matches(&scene.name) {
            continue;
        }
        let response = ui.add(
            egui::Button::new(RichText::new(format!("▤  {}", scene.name)).size(12.0))
                .min_size(egui::vec2(ui.available_width(), 24.0))
                .frame(false),
        );
        if response.clicked() {
            editor.push(EditorCommand::OpenScene(scene.path.clone()));
        }
        response.context_menu(|ui| {
            if ui.button("Open scene").clicked() {
                editor.push(EditorCommand::OpenScene(scene.path.clone()));
                ui.close();
            }
            if ui.button("Save current scene here").clicked() {
                editor.push(EditorCommand::SaveSceneAs(scene.name.clone()));
                ui.close();
            }
        });
    }

    ui.add_space(8.0);
    ui.separator();
    ui.label(RichText::new("SAVE CURRENT SCENE").size(9.0).strong().color(theme.text_weak()));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut editor.browser.new_scene_name)
                .hint_text("scene name")
                .desired_width(ui.available_width() - 48.0),
        );
        if ui.button("Save").clicked() && !editor.browser.new_scene_name.is_empty() {
            let name = editor.browser.new_scene_name.clone();
            editor.browser.new_scene_name.clear();
            editor.push(EditorCommand::SaveSceneAs(name));
            editor.browser.refresh();
        }
    });
}

fn materials_tab(ui: &mut egui::Ui, editor: &mut EditorUi) {
    let theme = editor.ui.theme;
    let materials = editor.browser.materials.clone();
    egui::Grid::new("materials_grid")
        .num_columns(2)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            for material in materials {
                if !editor.browser.matches(&material.name) {
                    continue;
                }
                let (swatch, response) =
                    ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
                ui.painter().rect_filled(swatch, 5.0, bevy_color_to_egui(material.color));
                ui.painter().rect_stroke(
                    swatch,
                    5.0,
                    egui::Stroke::new(1.0, theme.border()),
                    egui::StrokeKind::Inside,
                );
                let label = ui.add(
                    egui::Button::new(RichText::new(&material.name).size(12.0))
                        .frame(false)
                        .min_size(egui::vec2(ui.available_width(), 22.0)),
                );
                if label.clicked() || response.clicked() {
                    editor.push(EditorCommand::SpawnPrimitive(
                        PrimitiveShape::Cube,
                        material.name.clone(),
                    ));
                }
                label.context_menu(|ui| {
                    for shape in [
                        PrimitiveShape::Cube,
                        PrimitiveShape::Sphere,
                        PrimitiveShape::Cylinder,
                    ] {
                        if ui.button(format!("Add {}", shape.label())).clicked() {
                            editor.push(EditorCommand::SpawnPrimitive(
                                shape,
                                material.name.clone(),
                            ));
                            ui.close();
                        }
                    }
                });
                ui.end_row();
            }
        });
}

fn primitives_tab(ui: &mut egui::Ui, editor: &mut EditorUi) {
    egui::Grid::new("primitives_grid")
        .num_columns(2)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for shape in PrimitiveShape::all() {
                if !editor.browser.matches(shape.label()) {
                    continue;
                }
                let label = format!("{}  {}", shape.glyph(), shape.label());
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).size(12.0))
                            .min_size(egui::vec2(112.0, 30.0)),
                    )
                    .clicked()
                {
                    editor.push(EditorCommand::SpawnPrimitive(shape, "Blossom".into()));
                }
            }
        });
}

fn lights_tab(ui: &mut egui::Ui, editor: &mut EditorUi) {
    for (preset, label, icon) in [
        (LightPreset::Point, "Point light", "💡"),
        (LightPreset::Directional, "Directional light", "☀"),
        (LightPreset::Spot, "Spot light", "🔦"),
    ] {
        if !editor.browser.matches(label) {
            continue;
        }
        if ui
            .add(
                egui::Button::new(RichText::new(format!("{icon}  {label}")).size(12.0))
                    .min_size(egui::vec2(ui.available_width(), 28.0)),
            )
            .clicked()
        {
            editor.push(EditorCommand::SpawnLight(preset));
        }
    }
    if ui
        .add(
            egui::Button::new(RichText::new("▣  Camera").size(12.0))
                .min_size(egui::vec2(ui.available_width(), 28.0)),
        )
        .clicked()
    {
        editor.push(EditorCommand::SpawnCamera);
    }
    if ui
        .add(
            egui::Button::new(RichText::new("▤  Empty group").size(12.0))
                .min_size(egui::vec2(ui.available_width(), 28.0)),
        )
        .clicked()
    {
        editor.push(EditorCommand::SpawnGroup);
    }
}

fn bevy_color_to_egui(color: Color) -> egui::Color32 {
    let srgba = color.to_srgba();
    egui::Color32::from_rgb(
        (srgba.red.clamp(0.0, 1.0) * 255.0) as u8,
        (srgba.green.clamp(0.0, 1.0) * 255.0) as u8,
        (srgba.blue.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

// ---------------------------------------------------------------------------------------
// Right dock
// ---------------------------------------------------------------------------------------

pub fn right_panel(ui: &mut egui::Ui, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let world_label = RichText::new("World").size(12.0).color(
            if editor.ui.show_world_settings {
                theme.accent()
            } else {
                theme.text_weak()
            },
        );
        if ui
            .add(
                egui::Button::new(world_label)
                    .frame(editor.ui.show_world_settings),
            )
            .clicked()
        {
            editor.ui.show_world_settings = !editor.ui.show_world_settings;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Button::new(RichText::new("⟲").size(11.0)).frame(false))
                .on_hover_text("Reset camera rig")
                .clicked()
            {
                editor.push(EditorCommand::ResetCamera);
            }
            let fly = world
                .resource::<crate::camera::EditorCamera>()
                .fly;
            if ui
                .add(egui::Button::new(RichText::new("✈").size(11.0)).frame(false))
                .on_hover_text(if fly { "Switch to orbit" } else { "Switch to fly" })
                .clicked()
            {
                editor.push(EditorCommand::ToggleFly);
            }
        });
    });
    ui.add_space(4.0);

    if editor.ui.show_world_settings {
        world_settings_panel(ui, editor, world);
        ui.add_space(6.0);
        ui.separator();
    }

    // Inspector (needs the world, so borrow order matters: selection cloned first).
    let selection = editor.selection.clone();
    draw_inspector(
        ui,
        world,
        theme,
        &mut editor.inspector,
        selection,
        &editor.graph,
    );
}

fn world_settings_panel(ui: &mut egui::Ui, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;
    egui::ScrollArea::vertical()
        .id_salt("world_settings")
        .max_height(330.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // ---- environment ----
            ui.label(
                RichText::new("ENVIRONMENT")
                    .size(9.0)
                    .strong()
                    .color(theme.text_weak()),
            );
            let mut ambient = world
                .get_resource::<AmbientLight>()
                .cloned()
                .unwrap_or_default();
            let mut ambient_changed = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Ambient").size(11.0).color(theme.text_weak()));
                let srgba = ambient.color.to_srgba();
                let mut color = egui::Color32::from_rgb(
                    (srgba.red.clamp(0.0, 1.0) * 255.0) as u8,
                    (srgba.green.clamp(0.0, 1.0) * 255.0) as u8,
                    (srgba.blue.clamp(0.0, 1.0) * 255.0) as u8,
                );
                if ui.color_edit_button_srgba(&mut color).changed() {
                    ambient.color = Color::srgb(
                        color.r() as f32 / 255.0,
                        color.g() as f32 / 255.0,
                        color.b() as f32 / 255.0,
                    );
                    ambient_changed = true;
                }
                if ui
                    .add(
                        egui::DragValue::new(&mut ambient.brightness)
                            .speed(5.0)
                            .range(0.0..=5000.0),
                    )
                    .changed()
                {
                    ambient_changed = true;
                }
            });
            if ambient_changed {
                world.insert_resource(ambient);
            }

            ui.horizontal(|ui| {
                ui.label(RichText::new("Sky").size(11.0).color(theme.text_weak()));
                let mut sky = [
                    (editor.world.sky_color[0] * 255.0) as u8,
                    (editor.world.sky_color[1] * 255.0) as u8,
                    (editor.world.sky_color[2] * 255.0) as u8,
                ];
                if ui.color_edit_button_srgb(&mut sky).changed() {
                    // The resource is re-inserted when the panel state is restored, and
                    // `world::apply_world_settings` copies it onto the renderer.
                    editor.world.sky_color = [
                        sky[0] as f32 / 255.0,
                        sky[1] as f32 / 255.0,
                        sky[2] as f32 / 255.0,
                    ];
                }
            });

            // ---- camera ----
            ui.add_space(6.0);
            ui.label(
                RichText::new("CAMERA")
                    .size(9.0)
                    .strong()
                    .color(theme.text_weak()),
            );
            let camera = world.resource::<crate::camera::EditorCamera>().clone();
            ui.label(
                RichText::new(format!(
                    "{} · pivot {:.1}, {:.1}, {:.1}",
                    if camera.fly { "Fly" } else { "Orbit" },
                    camera.pivot.x,
                    camera.pivot.y,
                    camera.pivot.z
                ))
                .size(11.0)
                .color(theme.text_weak()),
            );
            ui.label(
                RichText::new(format!(
                    "yaw {:.0}°  pitch {:.0}°  distance {:.1}",
                    camera.yaw.to_degrees(),
                    camera.pitch.to_degrees(),
                    camera.distance
                ))
                .size(10.0)
                .color(theme.text_weak()),
            );
            let mut fov = camera.fov_deg;
            if ui
                .add(egui::Slider::new(&mut fov, 20.0..=110.0).text("FOV"))
                .changed()
            {
                world.resource_mut::<crate::camera::EditorCamera>().fov_deg = fov;
            }
            ui.horizontal(|ui| {
                if ui.button("Frame selected").clicked() {
                    editor.push(EditorCommand::FrameSelection);
                }
                if ui.button("Reset").clicked() {
                    editor.push(EditorCommand::ResetCamera);
                }
            });

            // ---- minimap ----
            ui.add_space(6.0);
            ui.label(
                RichText::new("OVERLAYS")
                    .size(9.0)
                    .strong()
                    .color(theme.text_weak()),
            );
            ui.checkbox(&mut editor.minimap.enabled, "Minimap");
            ui.checkbox(&mut editor.state.show_grid, "World grid");
            ui.checkbox(&mut editor.state.show_axes_overlay, "Origin axes");

            // ---- snapping ----
            ui.add_space(6.0);
            ui.label(
                RichText::new("SNAPPING")
                    .size(9.0)
                    .strong()
                    .color(theme.text_weak()),
            );
            ui.checkbox(&mut editor.state.snap_enabled, "Enabled (X)");
            ui.horizontal(|ui| {
                ui.label(RichText::new("Move").size(11.0).color(theme.text_weak()));
                ui.add(
                    egui::DragValue::new(&mut editor.state.translate_snap)
                        .speed(0.01)
                        .range(0.01..=10.0),
                );
                ui.label(RichText::new("Rotate").size(11.0).color(theme.text_weak()));
                ui.add(
                    egui::DragValue::new(&mut editor.state.rotate_snap_deg)
                        .speed(0.5)
                        .range(1.0..=90.0),
                );
            });

            // ---- stats ----
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "{} objects · {} selected",
                    editor.graph.len(),
                    editor.selection.count()
                ))
                .size(10.0)
                .color(theme.text_weak()),
            );
            let camera_count = {
                let mut query = world.query_filtered::<Entity, With<EditorCameraTag>>();
                query.iter(world).count()
            };
            ui.label(
                RichText::new(format!(
                    "{camera_count} view camera · {} items in scene",
                    editor.graph.all_entities().len()
                ))
                .size(10.0)
                .color(theme.text_weak()),
            );
        });
}

// ---------------------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------------------

pub fn status_bar(ctx: &egui::Context, editor: &EditorUi, _world: &mut World) {
    let theme = editor.ui.theme;
    egui::TopBottomPanel::bottom("status_bar")
        .exact_height(24.0)
        .frame(
            egui::Frame::new()
                .fill(theme.panel_bg_alt())
                .inner_margin(egui::Margin::symmetric(10, 2)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&editor.state.status)
                        .size(11.0)
                        .color(theme.text_weak()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0} fps", editor.fps))
                            .size(10.0)
                            .color(theme.text_weak()),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!("{} selected", editor.selection.count()))
                            .size(10.0)
                            .color(theme.text_weak()),
                    );
                    ui.separator();
                    let cursor = editor
                        .state
                        .cursor_world
                        .map(|point| {
                            format!("x {:.2}   y {:.2}   z {:.2}", point.x, point.y, point.z)
                        })
                        .unwrap_or_else(|| "x —   y —   z —".into());
                    ui.label(
                        RichText::new(cursor)
                            .size(10.0)
                            .monospace()
                            .color(theme.text_weak()),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "{} · snap {}",
                            editor.state.tool.label(),
                            if editor.state.snap_enabled { "on" } else { "off" }
                        ))
                        .size(10.0)
                        .color(theme.text_weak()),
                    );
                    ui.separator();
                    let scene = &editor.open_scene;
                    let modified = if scene.modified { " •" } else { "" };
                    ui.label(
                        RichText::new(format!("{}{modified}", scene.name))
                            .size(10.0)
                            .color(theme.text_weak()),
                    );
                });
            });
        });
}
