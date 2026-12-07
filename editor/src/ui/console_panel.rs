//! The console drawer: severity filters, text filter, copy-all and clear.

use bevy_egui::egui::{self, RichText};

use crate::log::{ConsoleLogs, Severity};
use crate::theme::{palette, Theme};

/// Draws the console panel.
pub fn console(ui: &mut egui::Ui, logs: &mut ConsoleLogs, theme: Theme, open: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("CONSOLE")
                .size(10.0)
                .strong()
                .color(theme.text_weak()),
        );
        ui.separator();
        // Read the counts before taking `&mut logs`: the label is built first, and both
        // borrows cannot be live at once.
        let error_count = logs.error_count();
        let warn_count = logs.warn_count();
        ui.toggle_value(
            &mut logs.show_error,
            RichText::new(format!("{error_count} errors"))
                .size(11.0)
                .color(palette::ERROR),
        );
        ui.toggle_value(
            &mut logs.show_warn,
            RichText::new(format!("{warn_count} warnings"))
                .size(11.0)
                .color(palette::WARN),
        );
        ui.toggle_value(
            &mut logs.show_info,
            RichText::new("info")
                .size(11.0)
                .color(palette::INFO),
        );
        ui.add(
            egui::TextEdit::singleline(&mut logs.filter)
                .hint_text("filter…")
                .desired_width(180.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").on_hover_text("Close console").clicked() {
                *open = false;
            }
            if ui
                .small_button("⌫")
                .on_hover_text("Clear console")
                .clicked()
            {
                logs.clear();
            }
            if ui
                .small_button("⧉")
                .on_hover_text("Copy visible lines")
                .clicked()
            {
                let text = logs
                    .entries
                    .iter()
                    .filter(|entry| logs.matches_filters(entry))
                    .map(|entry| {
                        format!(
                            "[{}] {:<5} {}: {}",
                            entry.timestamp,
                            entry.severity.label(),
                            entry.target,
                            entry.message
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(text);
            }
        });
    });
    ui.separator();

    let needle = logs.filter.to_lowercase();
    let (show_error, show_warn, show_info) =
        (logs.show_error, logs.show_warn, logs.show_info);
    let entries = logs.entries.clone();

    egui::ScrollArea::vertical()
        .id_salt("console_scroll")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let mut shown = 0usize;
            for entry in &entries {
                let severity_ok = match entry.severity {
                    Severity::Error => show_error,
                    Severity::Warn => show_warn,
                    _ => show_info,
                };
                if !severity_ok {
                    continue;
                }
                if !needle.is_empty()
                    && !entry.message.to_lowercase().contains(&needle)
                    && !entry.target.to_lowercase().contains(&needle)
                {
                    continue;
                }
                shown += 1;
                let color = match entry.severity {
                    Severity::Error => palette::ERROR,
                    Severity::Warn => palette::WARN,
                    Severity::Info => palette::INFO,
                    Severity::Debug | Severity::Trace => palette::DEBUG,
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(&entry.timestamp)
                            .monospace()
                            .size(10.0)
                            .color(theme.text_weak()),
                    );
                    ui.label(
                        RichText::new(entry.severity.label())
                            .monospace()
                            .size(10.0)
                            .color(color),
                    );
                    ui.label(
                        RichText::new(&entry.message)
                            .monospace()
                            .size(11.0)
                            .color(if entry.severity == Severity::Error {
                                color
                            } else {
                                theme.text()
                            }),
                    );
                    if entry.repeat > 1 {
                        ui.label(
                            RichText::new(format!("×{}", entry.repeat))
                                .monospace()
                                .size(10.0)
                                .color(theme.text_weak()),
                        );
                    }
                });
            }
            if shown == 0 {
                ui.label(
                    RichText::new(if entries.is_empty() {
                        "No log output yet."
                    } else {
                        "No entries match the current filter."
                    })
                    .size(11.0)
                    .color(theme.text_weak()),
                );
            }
        });

    logs.unread = 0;
}
