//! Menu bar, about dialog, shortcuts cheatsheet and the "save as" dialog.

use bevy::prelude::*;
use bevy_egui::egui::{self, RichText};

use crate::assets::AssetKind;
use crate::core::{PlayMode, ToolMode};
use crate::editor::EditorCommand;
use crate::entities::{LightPreset, PrimitiveShape};
use crate::theme::Theme;

use super::{EditorUi, LeftTab};

pub fn menu_bar(ctx: &egui::Context, editor: &mut EditorUi, _world: &mut World) {
    let theme = editor.ui.theme;
    egui::TopBottomPanel::top("menu_bar")
        .frame(
            egui::Frame::new()
                .fill(theme.panel_bg_alt())
                .inner_margin(egui::Margin::symmetric(8, 3)),
        )
        .show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.label(RichText::new("❀ Blossom").strong().color(theme.accent()));
                ui.separator();

                // ---- File ----
                ui.menu_button("File", |ui| {
                    if ui.button("New scene             Ctrl+N").clicked() {
                        editor.push(EditorCommand::NewScene);
                        ui.close();
                    }
                    if ui.button("Browse scenes…").clicked() {
                        editor.ui.left_tab = LeftTab::Assets;
                        editor.browser.kind = Some(AssetKind::Scenes);
                        editor.browser.refresh();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Save                   Ctrl+S").clicked() {
                        editor.push(EditorCommand::SaveScene);
                        ui.close();
                    }
                    if ui.button("Save as…").clicked() {
                        editor.ui.save_as_dialog = Some(editor.open_scene.name.clone());
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                // ---- Edit ----
                ui.menu_button("Edit", |ui| {
                    ui.set_enabled(editor.state.play_mode.is_editing());
                    if ui.button("Undo               Ctrl+Z").clicked() {
                        editor.push(EditorCommand::Undo);
                        ui.close();
                    }
                    if ui.button("Redo         Ctrl+Shift+Z").clicked() {
                        editor.push(EditorCommand::Redo);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Duplicate          Ctrl+D").clicked() {
                        editor.push(EditorCommand::SnapshotSave("Duplicate".into()));
                        editor.push(EditorCommand::Duplicate);
                        ui.close();
                    }
                    if ui.button("Copy                Ctrl+C").clicked() {
                        editor.push(EditorCommand::Copy);
                        ui.close();
                    }
                    if ui.button("Paste               Ctrl+V").clicked() {
                        editor.push(EditorCommand::SnapshotSave("Paste".into()));
                        editor.push(EditorCommand::Paste);
                        ui.close();
                    }
                    if ui.button("Delete                  Del").clicked() {
                        editor.push(EditorCommand::SnapshotSave("Delete".into()));
                        editor.push(EditorCommand::Delete);
                        ui.close();
                    }
                });

                // ---- Create / Edit are editing-only ----
                let editing = editor.state.play_mode.is_editing();
                ui.menu_button("Create", |ui| {
                    if !editing {
                        ui.label(
                            RichText::new("Stop playback to edit")
                                .size(11.0)
                                .color(theme.text_weak()),
                        );
                        ui.separator();
                    }
                    ui.set_enabled(editing);
                    ui.menu_button("Mesh", |ui| {
                        for shape in PrimitiveShape::all() {
                            if ui
                                .button(format!("{}  {}", shape.glyph(), shape.label()))
                                .clicked()
                            {
                                editor.push(EditorCommand::SpawnPrimitive(
                                    shape,
                                    "Blossom".into(),
                                ));
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Light", |ui| {
                        for (preset, label) in [
                            (LightPreset::Point, "Point light"),
                            (LightPreset::Directional, "Directional light"),
                            (LightPreset::Spot, "Spot light"),
                        ] {
                            if ui.button(label).clicked() {
                                editor.push(EditorCommand::SpawnLight(preset));
                                ui.close();
                            }
                        }
                    });
                    if ui.button("Camera").clicked() {
                        editor.push(EditorCommand::SpawnCamera);
                        ui.close();
                    }
                    if ui.button("Empty group").clicked() {
                        editor.push(EditorCommand::SpawnGroup);
                        ui.close();
                    }
                });

                // ---- View ----
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut editor.ui.show_left, "Hierarchy / Assets");
                    ui.checkbox(&mut editor.ui.show_right, "Inspector");
                    ui.checkbox(&mut editor.ui.show_console, "Console");
                    ui.separator();
                    ui.checkbox(&mut editor.state.show_grid, "World grid");
                    ui.checkbox(&mut editor.state.show_axes_overlay, "Origin axes");
                    ui.checkbox(&mut editor.minimap.enabled, "Minimap");
                    ui.separator();
                    ui.menu_button("Theme", |ui| {
                        for candidate in Theme::all() {
                            if ui
                                .selectable_label(editor.ui.theme == candidate, candidate.label())
                                .clicked()
                            {
                                editor.ui.theme = candidate;
                                candidate.apply(ui.ctx());
                                ui.close();
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Frame selection         F").clicked() {
                        editor.push(EditorCommand::FrameSelection);
                        ui.close();
                    }
                    if ui.button("Reset camera").clicked() {
                        editor.push(EditorCommand::ResetCamera);
                        ui.close();
                    }
                    if ui.button("Toggle fly mode").clicked() {
                        editor.push(EditorCommand::ToggleFly);
                        ui.close();
                    }
                });

                // ---- Tools ----
                ui.menu_button("Tools", |ui| {
                    for tool in [
                        ToolMode::Select,
                        ToolMode::Translate,
                        ToolMode::Rotate,
                        ToolMode::Scale,
                    ] {
                        if ui
                            .selectable_label(
                                editor.state.tool == tool,
                                format!("{}   {}", tool.label(), tool.shortcut()),
                            )
                            .clicked()
                        {
                            editor.state.tool = tool;
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut editor.state.snap_enabled, "Snapping   (X)");
                });

                // ---- Help ----
                ui.menu_button("Help", |ui| {
                    if ui.button("Keyboard shortcuts").clicked() {
                        editor.ui.shortcuts_open = true;
                        ui.close();
                    }
                    if ui.button("About BlossomEngine").clicked() {
                        editor.ui.show_about = true;
                        ui.close();
                    }
                });

                // ---- right side ----
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.0} fps", editor.ui.fps))
                            .size(11.0)
                            .color(theme.text_weak()),
                    );
                    ui.separator();
                    let modified = if editor.open_scene.modified { " •" } else { "" };
                    ui.label(
                        RichText::new(format!("{}{modified}", editor.open_scene.name))
                            .size(11.0)
                            .color(theme.text_weak()),
                    );
                    match editor.state.play_mode {
                        PlayMode::Playing => {
                            ui.label(
                                RichText::new("▶ Playing")
                                    .size(11.0)
                                    .strong()
                                    .color(crate::theme::palette::PLAY),
                            );
                        }
                        PlayMode::Paused => {
                            ui.label(
                                RichText::new("❚❚ Paused")
                                    .size(11.0)
                                    .strong()
                                    .color(crate::theme::palette::PAUSE),
                            );
                        }
                        PlayMode::Editing => {}
                    };
                });
            });
        });
}

/// Floating dialogs (about, shortcuts, save-as).
pub fn dialogs(ctx: &egui::Context, editor: &mut EditorUi, _world: &mut World) {
    let theme = editor.ui.theme;

    // ---- about ----
    if editor.ui.show_about {
        let mut open = true;
        egui::Window::new("About BlossomEngine")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new("❀").size(42.0).color(theme.accent()));
                    ui.label(RichText::new("BlossomEngine").size(20.0).strong());
                    ui.label(
                        RichText::new("a Bevy game engine editor, built with egui")
                            .size(12.0)
                            .color(theme.text_weak()),
                    );
                    ui.add_space(6.0);
                });
                ui.separator();
                ui.label(RichText::new("Built with").strong());
                ui.label("• Bevy 0.16 — ECS, 3D renderer, assets, gizmos");
                ui.label("• bevy_egui 0.36 — editor interface");
                ui.label("• egui 0.32 — immediate-mode widgets");
                ui.add_space(8.0);
                ui.label(RichText::new("Reflection driven").strong());
                ui.label(
                    "The inspector is generated from Bevy's type registry,\n\
                     so every registered component becomes editable.",
                );
                ui.add_space(8.0);
                if ui.button("Open bevy.org").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab("https://bevy.org"));
                }
            });
        if !open {
            editor.ui.show_about = false;
        }
    }

    // ---- shortcuts ----
    if editor.ui.shortcuts_open {
        let mut open = true;
        egui::Window::new("Keyboard shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                egui::Grid::new("shortcuts_grid")
                    .num_columns(2)
                    .spacing([28.0, 5.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (action, keys) in [
                            ("Select tool", "Q"),
                            ("Move tool", "W"),
                            ("Rotate tool", "E"),
                            ("Scale tool", "R"),
                            ("Frame selection", "F"),
                            ("Toggle grid", "G"),
                            ("Toggle snapping", "X"),
                            ("Orbit camera", "Right drag"),
                            ("Pan camera", "Middle drag / Shift+right drag"),
                            ("Zoom", "Mouse wheel"),
                            ("Move camera pivot", "W A S D  (Alt held, or fly mode)"),
                            ("Duplicate", "Ctrl + D"),
                            ("Copy / Paste", "Ctrl + C / Ctrl + V"),
                            ("Delete", "Del"),
                            ("Undo / Redo", "Ctrl + Z / Ctrl + Shift + Z"),
                            ("Save / save as", "Ctrl + S / Ctrl + Shift + S"),
                            ("New scene", "Ctrl + N"),
                            ("Play / stop playback", "Space or F5"),
                        ] {
                            ui.label(action);
                            ui.label(RichText::new(keys).monospace().color(theme.text_weak()));
                            ui.end_row();
                        }
                    });
            });
        if !open {
            editor.ui.shortcuts_open = false;
        }
    }

    // ---- save as ----
    if let Some(mut name) = editor.ui.save_as_dialog.clone() {
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("Save scene as")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Scene name");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text("my-scene")
                        .desired_width(260.0),
                );
                if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    confirm = true;
                }
                ui.label(
                    RichText::new(format!("Writes assets/scenes/{}.blossom", sanitized(&name)))
                        .size(11.0)
                        .color(theme.text_weak()),
                );
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Save").clicked() {
                        confirm = true;
                    }
                });
            });
        if confirm && !sanitized(&name).is_empty() {
            editor.push(EditorCommand::SaveSceneAs(name.clone()));
            editor.browser.refresh();
            editor.ui.save_as_dialog = None;
        } else if cancel || !open {
            editor.ui.save_as_dialog = None;
        } else {
            editor.ui.save_as_dialog = Some(name);
        }
    }
}

fn sanitized(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect()
}
