//! The scene hierarchy tree: selection, inline rename, drag & drop reparenting,
//! visibility toggles and a context menu.

use bevy::prelude::*;
use bevy_egui::egui::{self, RichText, Sense};

use crate::editor::EditorCommand;
use crate::scene::SceneGraph;

use super::EditorUi;

/// Payload used for drag-and-drop reparenting inside egui.
#[derive(Clone, Copy, Debug)]
struct DragEntity(Entity);

/// Draws the whole outliner panel body.
pub fn outliner(ui: &mut egui::Ui, editor: &mut EditorUi) {
    let theme = editor.ui.theme;

    // ---- header: search + create ----
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut editor.scratch.search)
                .hint_text("Search scene…")
                .desired_width(f32::INFINITY),
        );
    });

    let editing = editor.state.play_mode.is_editing();
    ui.horizontal(|ui| {
        ui.add_enabled_ui(editing, |ui| {
            ui.menu_button("＋ Create", |ui| {
                for shape in crate::entities::PrimitiveShape::all() {
                    if ui
                        .button(format!("{}  {}", shape.glyph(), shape.label()))
                        .clicked()
                    {
                        editor.push(EditorCommand::SpawnPrimitive(shape, "Blossom".into()));
                        ui.close();
                    }
                }
                ui.separator();
                for (preset, label) in [
                    (crate::entities::LightPreset::Point, "☀  Point light"),
                    (crate::entities::LightPreset::Directional, "☀  Directional light"),
                    (crate::entities::LightPreset::Spot, "🔦  Spot light"),
                ] {
                    if ui.button(label).clicked() {
                        editor.push(EditorCommand::SpawnLight(preset));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("▣  Camera").clicked() {
                    editor.push(EditorCommand::SpawnCamera);
                    ui.close();
                }
                if ui.button("▤  Empty group").clicked() {
                    editor.push(EditorCommand::SpawnGroup);
                    ui.close();
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count = format!("{} objects", editor.graph.len());
            ui.label(RichText::new(count).size(10.0).color(theme.text_weak()));
        });
    });

    ui.add_space(2.0);
    ui.separator();

    // ---- tree ----
    let search = editor.scratch.search.to_lowercase();
    let roots = editor.graph.roots.clone();

    let mut new_selection: Option<(Entity, bool)> = None;
    let mut rename_request: Option<(Entity, String)> = None;
    let mut reparent_request: Option<(Entity, Option<Entity>)> = None;
    let mut visibility_request: Option<(Entity, bool)> = None;
    let mut context_commands: Vec<EditorCommand> = Vec::new();

    egui::ScrollArea::vertical()
        .id_salt("outliner_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for root in &roots {
                draw_node(
                    ui,
                    editor,
                    root,
                    &search,
                    &mut new_selection,
                    &mut rename_request,
                    &mut reparent_request,
                    &mut visibility_request,
                    &mut context_commands,
                );
            }

            if editor.graph.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Empty scene")
                            .size(12.0)
                            .color(theme.text_weak()),
                    );
                    ui.label(
                        RichText::new("Use ＋ Create to add objects")
                            .size(10.0)
                            .color(theme.text_weak()),
                    );
                });
            }

            // Dropping on empty space moves the entity to the scene root.
            let background =
                ui.allocate_rect(ui.available_rect_before_wrap(), Sense::hover());
            if let Some(payload) = background.dnd_release_payload::<DragEntity>() {
                reparent_request = Some((payload.0, None));
            }
        });

    ui.separator();

    // ---- footer actions ----
    // Deleting and duplicating are refused by `run_commands` outside edit mode, so they are
    // greyed out while playing; framing only moves the camera and stays available.
    let has_selection = editor.selection.count() > 0;
    let can_edit = has_selection && editing;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(can_edit, egui::Button::new(RichText::new("⌦ Delete").size(11.0)))
            .clicked()
        {
            editor.push(EditorCommand::SnapshotSave("Delete".into()));
            editor.push(EditorCommand::Delete);
        }
        if ui
            .add_enabled(
                can_edit,
                egui::Button::new(RichText::new("⧉ Duplicate").size(11.0)),
            )
            .clicked()
        {
            editor.push(EditorCommand::SnapshotSave("Duplicate".into()));
            editor.push(EditorCommand::Duplicate);
        }
        if ui
            .add_enabled(has_selection, egui::Button::new(RichText::new("⌖ Frame").size(11.0)))
            .clicked()
        {
            editor.push(EditorCommand::FrameSelection);
        }
    });

    // ---- apply the requests ----
    if let Some((entity, additive)) = new_selection {
        if additive {
            editor.selection.toggle(entity);
        } else {
            editor.selection.set_single(entity);
        }
    }
    if let Some((entity, name)) = rename_request {
        editor.push(EditorCommand::Rename(entity, name));
    }
    if let Some((entity, parent)) = reparent_request {
        editor.push(EditorCommand::Reparent(entity, parent));
    }
    if let Some((entity, visible)) = visibility_request {
        editor.push(EditorCommand::SetVisibility(entity, visible));
    }
    for command in context_commands {
        editor.push(command);
    }
}

fn matches_search(graph: &SceneGraph, entity: Entity, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if graph.name(entity).to_lowercase().contains(needle) {
        return true;
    }
    if let Some(node) = graph.get(entity) {
        for child in node.children.clone() {
            if matches_search(graph, child, needle) {
                return true;
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn draw_node(
    ui: &mut egui::Ui,
    editor: &mut EditorUi,
    entity: &Entity,
    search: &str,
    clicked: &mut Option<(Entity, bool)>,
    renamed: &mut Option<(Entity, String)>,
    reparented: &mut Option<(Entity, Option<Entity>)>,
    visibility: &mut Option<(Entity, bool)>,
    commands: &mut Vec<EditorCommand>,
) {
    let theme = editor.ui.theme;
    let Some(node) = editor.graph.get(*entity).cloned() else {
        return;
    };
    if !matches_search(&editor.graph, *entity, search) {
        return;
    }
    let dim = !node.in_scene;
    let row_height = 21.0;
    let indent = node.depth as f32 * 13.0;

    // ---- inline rename ----
    if editor.scratch.renaming == Some(*entity) {
        let mut buffer = editor.scratch.rename_buffer.clone();
        let mut commit = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            ui.add_space(indent + 20.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut buffer)
                    .desired_width(ui.available_width() - 12.0),
            );
            response.request_focus();
            if response.changed() {
                editor.scratch.rename_buffer = buffer.clone();
            }
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
            if ui.input(|input| input.key_pressed(egui::Key::Enter)) || response.lost_focus() {
                commit = true;
            }
        });
        if commit && !cancel {
            let name = buffer.trim().to_string();
            if !name.is_empty() {
                *renamed = Some((*entity, name));
            }
        }
        if commit || cancel {
            editor.scratch.renaming = None;
        }
        return;
    }

    let selected = editor.selection.contains(*entity);
    let primary = editor.selection.primary() == Some(*entity);

    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_height),
        Sense::click_and_drag(),
    );

    // ---- row background ----
    if selected {
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(0.0, 1.0)),
            4.0,
            if primary {
                theme.accent_soft()
            } else {
                theme.panel_bg_alt()
            },
        );
    } else if response.hovered() {
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(0.0, 1.0)),
            4.0,
            theme.panel_bg_alt(),
        );
    }

    // ---- icon, arrow, name ----
    let has_children = !node.children.is_empty();
    let collapsed = editor.scratch.is_collapsed(*entity);
    let arrow = if !has_children {
        ""
    } else if collapsed {
        "▸"
    } else {
        "▾"
    };
    ui.painter().text(
        egui::pos2(rect.left() + indent + 6.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        arrow,
        egui::FontId::proportional(9.0),
        theme.text_weak(),
    );
    ui.painter().text(
        egui::pos2(rect.left() + indent + 20.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        node.kind.icon(),
        egui::FontId::proportional(13.0),
        if dim { theme.text_weak() } else { theme.accent() },
    );
    ui.painter().text(
        egui::pos2(rect.left() + indent + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &node.name,
        egui::FontId::proportional(12.0),
        if dim { theme.text_weak() } else { theme.text() },
    );
    // Visibility indicator on the far right.
    let eye_center = egui::pos2(rect.right() - 12.0, rect.center().y);
    ui.painter().text(
        eye_center,
        egui::Align2::CENTER_CENTER,
        if node.visible { "◉" } else { "◌" },
        egui::FontId::proportional(11.0),
        if node.visible {
            theme.text_weak()
        } else {
            crate::theme::palette::WARN
        },
    );

    // ---- interactions ----
    if response.clicked() {
        let additive = ui.input(|input| input.modifiers.shift || input.modifiers.command);
        *clicked = Some((*entity, additive));
    }
    if response.double_clicked() {
        editor.scratch.renaming = Some(*entity);
        editor.scratch.rename_buffer = node.name.clone();
    }

    let arrow_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + indent, rect.top()),
        egui::vec2(16.0, row_height),
    );
    if has_children
        && ui
            .interact(
                arrow_rect,
                ui.id().with(("arrow", entity.index())),
                Sense::click(),
            )
            .clicked()
    {
        editor.scratch.toggle_collapsed(*entity);
    }

    // Visibility click area.
    let eye_rect = egui::Rect::from_center_size(eye_center, egui::vec2(20.0, row_height));
    if ui
        .interact(eye_rect, ui.id().with(("eye", entity.index())), Sense::click())
        .clicked()
    {
        *visibility = Some((*entity, !node.visible));
    }

    // Drag & drop reparenting.
    if response.drag_started() {
        editor.scratch.drag_source = Some(*entity);
    }
    response.dnd_set_drag_payload(DragEntity(*entity));
    if let Some(payload) = response.dnd_hover_payload::<DragEntity>() {
        ui.painter().rect_stroke(
            rect.shrink2(egui::vec2(0.0, 1.0)),
            4.0,
            egui::Stroke::new(1.0, theme.accent()),
            egui::StrokeKind::Inside,
        );
        if ui.input(|input| input.pointer.any_released()) {
            *reparented = Some((payload.0, Some(*entity)));
        }
    }

    // Context menu. Everything that edits the document is greyed out while playing.
    let editing = editor.state.play_mode.is_editing();
    response.context_menu(|ui| {
        if ui.button("Frame selection").clicked() {
            editor.selection.set_single(*entity);
            commands.push(EditorCommand::FrameSelection);
            ui.close();
        }
        if ui
            .add_enabled(editing, egui::Button::new("Rename"))
            .clicked()
        {
            editor.scratch.renaming = Some(*entity);
            editor.scratch.rename_buffer = node.name.clone();
            ui.close();
        }
        if ui
            .add_enabled(editing, egui::Button::new("Duplicate"))
            .clicked()
        {
            editor.selection.set_single(*entity);
            commands.push(EditorCommand::SnapshotSave("Duplicate".into()));
            commands.push(EditorCommand::Duplicate);
            ui.close();
        }
        if ui
            .add_enabled(editing, egui::Button::new("Detach to root"))
            .clicked()
        {
            *reparented = Some((*entity, None));
            ui.close();
        }
        if ui
            .add_enabled(
                editing,
                egui::Button::new(if node.visible { "Hide" } else { "Show" }),
            )
            .clicked()
        {
            *visibility = Some((*entity, !node.visible));
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(editing, egui::Button::new("Delete"))
            .clicked()
        {
            editor.selection.set_single(*entity);
            commands.push(EditorCommand::SnapshotSave("Delete".into()));
            commands.push(EditorCommand::Delete);
            ui.close();
        }
    });

    // ---- children ----
    if !collapsed {
        for child in node.children.clone() {
            draw_node(
                ui,
                editor,
                &child,
                search,
                clicked,
                renamed,
                reparented,
                visibility,
                commands,
            );
        }
    }
}
