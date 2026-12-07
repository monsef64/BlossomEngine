//! Toolbar: tool switcher, snapping, play controls, camera mode, grid/frame, theme.

use bevy::prelude::*;
use bevy_egui::egui::{self, RichText, Sense};

use crate::core::{PlayMode, ToolMode};
use crate::editor::EditorCommand;
use crate::theme::Theme;

use super::EditorUi;

/// Small square toggle button, used for the tools.
fn tool_button(
    ui: &mut egui::Ui,
    glyph: &str,
    active: bool,
    tooltip: &str,
    theme: Theme,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(30.0, 25.0), Sense::click());
    let fill = if active {
        theme.accent_soft()
    } else if response.hovered() {
        theme.panel_bg_alt()
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    if active {
        ui.painter().rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, theme.accent()),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(15.0),
        if active { theme.accent() } else { theme.text() },
    );
    response.on_hover_text(tooltip).clicked()
}

/// Pill-shaped button for play/pause/stop.
fn pill(ui: &mut egui::Ui, text: &str, color: egui::Color32, filled: bool, theme: Theme) -> bool {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), egui::FontId::proportional(12.0), color);
    let size = galley.size() + egui::vec2(18.0, 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if filled {
        if response.hovered() {
            color.gamma_multiply(1.2)
        } else {
            color
        }
    } else if response.hovered() {
        theme.panel_bg_alt()
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, if filled { fill } else { theme.border() }),
        egui::StrokeKind::Inside,
    );
    let text_color = if filled {
        egui::Color32::from_rgb(14, 16, 20)
    } else {
        color
    };
    let text_galley = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(12.0),
        text_color,
    );
    ui.painter().galley(
        rect.center() - text_galley.size() / 2.0,
        text_galley,
        text_color,
    );
    response.clicked()
}

pub fn toolbar(ctx: &egui::Context, editor: &mut EditorUi, world: &mut World) {
    let theme = editor.ui.theme;
    let fly = world.resource::<crate::camera::EditorCamera>().fly;

    egui::TopBottomPanel::top("toolbar")
        .frame(
            egui::Frame::new()
                .fill(theme.panel_bg())
                .inner_margin(egui::Margin::symmetric(8, 5)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new("☰").size(14.0)).frame(false))
                    .on_hover_text("Toggle hierarchy panel")
                    .clicked()
                {
                    editor.ui.show_left = !editor.ui.show_left;
                }

                ui.add_space(2.0);
                ui.separator();

                // ---- tool strip ----
                for (tool, glyph) in [
                    (ToolMode::Select, "⭘"),
                    (ToolMode::Translate, "✥"),
                    (ToolMode::Rotate, "↻"),
                    (ToolMode::Scale, "⤢"),
                ] {
                    if tool_button(
                        ui,
                        glyph,
                        editor.state.tool == tool,
                        &format!("{}  ({})", tool.label(), tool.shortcut()),
                        theme,
                    ) {
                        editor.state.tool = tool;
                    }
                }

                ui.add_space(2.0);
                ui.separator();

                // ---- snapping + grid ----
                let snap_color = if editor.state.snap_enabled {
                    theme.accent()
                } else {
                    theme.text_weak()
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new("⌗").size(15.0).color(snap_color))
                            .frame(false),
                    )
                    .on_hover_text("Toggle snapping  (X)")
                    .clicked()
                {
                    editor.state.snap_enabled = !editor.state.snap_enabled;
                }
                let grid_color = if editor.state.show_grid {
                    theme.text()
                } else {
                    theme.text_weak()
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new("⊞").size(15.0).color(grid_color))
                            .frame(false),
                    )
                    .on_hover_text("Toggle grid  (G)")
                    .clicked()
                {
                    editor.state.show_grid = !editor.state.show_grid;
                }
                if ui
                    .add(egui::Button::new(RichText::new("⌖").size(15.0)).frame(false))
                    .on_hover_text("Frame selection  (F)")
                    .clicked()
                {
                    editor.push(EditorCommand::FrameSelection);
                }

                ui.add_space(2.0);
                ui.separator();

                // ---- play controls ----
                let playing = editor.state.play_mode == PlayMode::Playing;
                if pill(
                    ui,
                    if playing { "❚❚  Pause" } else { "▶  Play" },
                    if playing {
                        crate::theme::palette::PAUSE
                    } else {
                        crate::theme::palette::PLAY
                    },
                    true,
                    theme,
                ) {
                    editor.push(if playing {
                        EditorCommand::Pause
                    } else {
                        EditorCommand::Play
                    });
                }
                if pill(ui, "■  Stop", crate::theme::palette::STOP, false, theme)
                    && editor.state.play_mode != PlayMode::Editing
                {
                    editor.push(EditorCommand::Stop);
                }

                // ---- right side ----
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("☰").size(14.0)).frame(false))
                        .on_hover_text("Toggle inspector panel")
                        .clicked()
                    {
                        editor.ui.show_right = !editor.ui.show_right;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if editor.ui.show_console {
                                    "▤  Console"
                                } else {
                                    "▤"
                                })
                                .size(12.0)
                                .color(if editor.ui.show_console {
                                    theme.text()
                                } else {
                                    theme.text_weak()
                                }),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Toggle console")
                        .clicked()
                    {
                        editor.ui.show_console = !editor.ui.show_console;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if fly { "✈  Fly" } else { "🛰  Orbit" }).size(12.0),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Toggle fly / orbit camera")
                        .clicked()
                    {
                        editor.push(EditorCommand::ToggleFly);
                    }
                    egui::ComboBox::from_id_salt("theme_picker")
                        .selected_text(RichText::new(theme.label()).size(12.0))
                        .width(100.0)
                        .show_ui(ui, |ui| {
                            for candidate in Theme::all() {
                                if ui
                                    .selectable_label(theme == candidate, candidate.label())
                                    .clicked()
                                {
                                    editor.ui.theme = candidate;
                                    candidate.apply(ui.ctx());
                                    editor.sizes.last_theme = candidate;
                                }
                            }
                        });
                });
            });
        });
}
