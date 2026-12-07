//! BlossomEngine editor — Bevy 3D viewport with an egui editor shell.
//!
//! Run with `cargo run -p blossom-editor` from the workspace root, or `cargo run` from
//! this crate's directory.

use bevy::log::tracing;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use bevy_egui::EguiPlugin;

/// Minimal `tracing` layer that forwards engine logs into the editor console panel.
#[derive(Default)]
struct EditorConsoleLayer;

impl<S> tracing_subscriber::Layer<S> for EditorConsoleLayer
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let level = *event.metadata().level();
        let mut visitor = ConsoleVisitor::default();
        event.record(&mut visitor);
        blossom_editor::log::push(level, event.metadata().target(), &visitor.message);
    }
}

#[derive(Default)]
struct ConsoleVisitor {
    message: String,
}

impl tracing::field::Visit for ConsoleVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if !self.message.is_empty() {
            self.message.push(' ');
        }
        if field.name() == "message" {
            self.message.push_str(&format!("{value:?}"));
        } else {
            self.message.push_str(&format!("{}={:?}", field.name(), value));
        }
    }
}

fn main() -> AppExit {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "BlossomEngine — Editor".into(),
                        resolution: WindowResolution::new(1600.0, 950.0)
                            .with_scale_factor_override(1.0),
                        present_mode: PresentMode::AutoVsync,
                        ..default()
                    }),
                    ..default()
                })
                .set(bevy::log::LogPlugin {
                    filter: "wgpu=error,naga=error,bevy_render=warn,bevy_asset=warn,info".into(),
                    custom_layer: |_| {
                        Some(Box::new(EditorConsoleLayer) as bevy::log::BoxedLayer)
                    },
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .add_plugins(blossom_editor::EditorPlugin)
        .run()
}
