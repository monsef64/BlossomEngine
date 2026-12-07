//! The egui editor shell.
//!
//! Layout (all panels are resizable):
//!
//! ```text
//! ┌──────────────────────────────── menu bar ─────────────────────────────────┐
//! │ toolbar: tools · snap · play · camera · theme                             │
//! ├──────────────┬──────────────────────────────────┬─────────────────────────┤
//! │ hierarchy    │                                  │ inspector               │
//! │ + assets     │          3D viewport             │ + world settings        │
//! ├──────────────┴──────────────────────────────────┴─────────────────────────┤
//! │ console                                                                   │
//! ├───────────────────────────────────────────────────────────────────────────┤
//! │ status bar                                                                │
//! └───────────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! [`draw_editor_ui`] is an exclusive system: it temporarily takes the editor's UI
//! resources out of the `World`, draws the shell with full `&mut World` access (so the
//! inspector edits components in place), and puts the resources back afterwards.

pub mod console_panel;
pub mod menu;
pub mod outliner;
pub mod panels;
pub mod toolbar;
pub mod viewport;

use bevy::prelude::*;
use bevy_egui::{egui, EguiContext, EguiPrimaryContextPass, PrimaryEguiContext};

use crate::assets::AssetBrowserState;
use crate::camera::{CameraFocusRequest, EditorCamera, ViewportRect};
use crate::core::{EditorState, Selection};
use crate::editor::{CommandQueue, EditorCommand};
use crate::inspector::InspectorState;
use crate::log::ConsoleLogs;
use crate::minimap::MinimapState;
use crate::persistence::OpenScene;
use crate::scene::{SceneGraph, ScratchScene};
use crate::theme::Theme;
use crate::world::WorldSettings;

/// All editor state that is UI-facing. Taken out of the world while the shell draws.
#[derive(Default)]
pub struct EditorUi {
    pub ui: UiState,
    pub sizes: PanelSizes,
    pub selection: Selection,
    pub graph: SceneGraph,
    pub scratch: ScratchScene,
    pub state: EditorState,
    pub inspector: InspectorState,
    pub browser: AssetBrowserState,
    pub logs: ConsoleLogs,
    pub world: WorldSettings,
    pub minimap: MinimapState,
    pub open_scene: OpenScene,
    /// Commands produced by this frame's UI.
    pub commands: Vec<EditorCommand>,
    pub fps: f64,
}

impl EditorUi {
    /// Temporarily removes the UI resources from the world.
    pub fn extract(world: &mut World) -> Self {
        Self {
            ui: world.remove_resource::<UiState>().unwrap_or_default(),
            sizes: world.remove_resource::<PanelSizes>().unwrap_or_default(),
            selection: world.remove_resource::<Selection>().unwrap_or_default(),
            graph: world.remove_resource::<SceneGraph>().unwrap_or_default(),
            scratch: world.remove_resource::<ScratchScene>().unwrap_or_default(),
            state: world.remove_resource::<EditorState>().unwrap_or_default(),
            inspector: world.remove_resource::<InspectorState>().unwrap_or_default(),
            browser: world
                .remove_resource::<AssetBrowserState>()
                .unwrap_or_else(|| {
                    let mut browser = AssetBrowserState::default();
                    browser.refresh();
                    browser
                }),
            logs: world.remove_resource::<ConsoleLogs>().unwrap_or_default(),
            world: world.remove_resource::<WorldSettings>().unwrap_or_default(),
            minimap: world.remove_resource::<MinimapState>().unwrap_or_default(),
            open_scene: world.remove_resource::<OpenScene>().unwrap_or_default(),
            commands: Vec::new(),
            fps: 0.0,
        }
    }

    /// Puts the UI resources back and returns the commands for the executor.
    pub fn restore(self, world: &mut World) -> Vec<EditorCommand> {
        world.insert_resource(self.ui);
        world.insert_resource(self.sizes);
        world.insert_resource(self.selection);
        world.insert_resource(self.graph);
        world.insert_resource(self.scratch);
        world.insert_resource(self.state);
        world.insert_resource(self.inspector);
        world.insert_resource(self.browser);
        world.insert_resource(self.logs);
        world.insert_resource(self.world);
        world.insert_resource(self.minimap);
        world.insert_resource(self.open_scene);
        self.commands
    }

    pub fn theme(&self) -> Theme {
        self.ui.theme
    }

    pub fn push(&mut self, command: EditorCommand) {
        self.commands.push(command);
    }
}

/// Sizes of the resizable panels, persisted between runs.
#[derive(Resource)]
pub struct PanelSizes {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub last_theme: Theme,
}

impl Default for PanelSizes {
    fn default() -> Self {
        let settings = crate::persistence::EditorSettings::load();
        Self {
            left: settings.panel_sizes.left.max(200.0),
            right: settings.panel_sizes.right.max(240.0),
            bottom: settings.panel_sizes.bottom.max(90.0),
            last_theme: Theme::from_name(&settings.theme),
        }
    }
}

/// Miscellaneous UI toggles.
#[derive(Resource)]
pub struct UiState {
    pub theme: Theme,
    pub show_console: bool,
    pub show_left: bool,
    pub show_right: bool,
    pub show_world_settings: bool,
    /// Layout signature of the last settings write, so the file isn't rewritten per frame.
    pub last_saved_layout: Option<(u8, i32, i32, i32)>,
    pub show_about: bool,
    pub save_as_dialog: Option<String>,
    pub shortcuts_open: bool,
    pub left_tab: LeftTab,
    pub fps: f64,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            theme: PanelSizes::default().last_theme,
            show_console: true,
            show_left: true,
            show_right: true,
            show_world_settings: false,
            last_saved_layout: None,
            show_about: false,
            save_as_dialog: None,
            shortcuts_open: false,
            left_tab: LeftTab::Outliner,
            fps: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Outliner,
    Assets,
}

/// Clones the primary egui context so the shell can be drawn with `&mut World` access.
///
/// `EguiContext::get_mut` is used instead of `get` because the immutable accessor is behind
/// bevy_egui's non-default `immutable_ctx` feature.
fn primary_ctx(world: &mut World) -> Option<egui::Context> {
    let mut query = world.query_filtered::<&mut EguiContext, With<PrimaryEguiContext>>();
    let ctx = query.iter_mut(world).next()?.get_mut().clone();
    Some(ctx)
}

/// Draws the entire editor shell. Exclusive system so panels can edit the world directly.
pub fn draw_editor_ui(world: &mut World) {
    let Some(ctx) = primary_ctx(world) else {
        return;
    };

    let mut ui = EditorUi::extract(world);

    // ---- theme installation ----
    if ui.sizes.last_theme != ui.ui.theme {
        ui.ui.theme.apply(&ctx);
        ui.sizes.last_theme = ui.ui.theme;
    }
    let theme = ui.ui.theme;

    // ---- fps smoothing ----
    let dt = ctx.input(|input| input.unstable_dt) as f64;
    ui.ui.fps = if dt > 0.0 {
        ui.ui.fps * 0.9 + (1.0 / dt) * 0.1
    } else {
        0.0
    };
    ui.fps = ui.ui.fps;

    // ---- panel chrome ----
    menu::menu_bar(&ctx, &mut ui, world);
    toolbar::toolbar(&ctx, &mut ui, world);

    panels::status_bar(&ctx, &ui, world);

    if ui.ui.show_console {
        let height = ui.sizes.bottom;
        let response = egui::TopBottomPanel::bottom("console_panel")
            .resizable(true)
            .default_height(height)
            .min_height(80.0)
            .frame(egui::Frame::new().fill(theme.panel_bg_alt()))
            .show(&ctx, |ui_region| {
                console_panel::console(ui_region, &mut ui.logs, theme, &mut ui.ui.show_console);
            });
        ui.sizes.bottom = response.response.rect.height();
    }

    if ui.ui.show_left {
        let width = ui.sizes.left;
        let response = egui::SidePanel::left("left_panel")
            .resizable(true)
            .default_width(width)
            .width_range(210.0..=480.0)
            .frame(egui::Frame::new().fill(theme.panel_bg()))
            .show(&ctx, |ui_region| {
                panels::left_panel(ui_region, &mut ui, world);
            });
        ui.sizes.left = response.response.rect.width();
    }

    if ui.ui.show_right {
        let width = ui.sizes.right;
        let response = egui::SidePanel::right("right_panel")
            .resizable(true)
            .default_width(width)
            .width_range(250.0..=560.0)
            .frame(egui::Frame::new().fill(theme.panel_bg()))
            .show(&ctx, |ui_region| {
                panels::right_panel(ui_region, &mut ui, world);
            });
        ui.sizes.right = response.response.rect.width();
    }

    // ---- centre: the 3D viewport ----
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT))
        .show(&ctx, |ui_region| {
            viewport::viewport(ui_region, &mut ui, world);
        });

    // ---- floating dialogs ----
    menu::dialogs(&ctx, &mut ui, world);

    // ---- remember the theme + panel sizes (only on change, to avoid disk churn) ----
    let layout_key = (
        theme as u8, // `Theme` is a plain fieldless enum, so the discriminant is a stable key
        ui.sizes.left.round() as i32,
        ui.sizes.right.round() as i32,
        ui.sizes.bottom.round() as i32,
    );
    if ui.ui.last_saved_layout != Some(layout_key) {
        let mut settings = crate::persistence::EditorSettings::load();
        settings.theme = theme.label().to_string();
        settings.panel_sizes.left = ui.sizes.left;
        settings.panel_sizes.right = ui.sizes.right;
        settings.panel_sizes.bottom = ui.sizes.bottom;
        settings.save();
        ui.ui.last_saved_layout = Some(layout_key);
    }

    // ---- persist panel sizes + queue commands ----
    let commands = ui.restore(world);

    // Apply the commands right away so a click has a visible effect in the same frame.
    // egui may run the shell twice per frame (layout multi-pass) and would then report the
    // same click again, so later passes drop their commands instead of applying them twice.
    if ctx.current_pass_index() == 0 && !commands.is_empty() {
        {
            let mut queue = world.resource_mut::<CommandQueue>();
            queue.commands.extend(commands);
        }
        crate::editor::run_commands(world);
    }
}

/// Keeps derived UI state consistent after the panels ran.
pub fn sync_state_after_ui(mut state: ResMut<EditorState>) {
    state.frame_count = state.frame_count.wrapping_add(1);
}

/// Registers the shell with bevy_egui's schedule.
pub fn register(app: &mut App) {
    app.add_systems(EguiPrimaryContextPass, draw_editor_ui);
}

/// Applies the camera viewport from a [`ViewportRect`] (called from the viewport panel).
pub fn apply_camera_viewport(world: &mut World, rect: ViewportRect, scale: f32) {
    let window = {
        let mut window_query = world.query_filtered::<&Window, With<bevy::window::PrimaryWindow>>();
        window_query
            .iter(world)
            .next()
            .map(|window| window.physical_size())
    };
    let Some(target) = window else {
        return;
    };
    let min = rect.min * scale;
    let size = rect.size * scale;
    if size.x < 2.0 || size.y < 2.0 {
        return;
    }
    let x = min.x.max(0.0) as u32;
    let y = min.y.max(0.0) as u32;
    let width = (size.x as u32).min(target.x.saturating_sub(x)).max(1);
    let height = (size.y as u32).min(target.y.saturating_sub(y)).max(1);
    let mut query = world.query_filtered::<&mut Camera, With<crate::camera::EditorCameraTag>>();
    for mut camera in query.iter_mut(world) {
        camera.viewport = Some(bevy::render::camera::Viewport {
            physical_position: UVec2::new(x, y),
            physical_size: UVec2::new(width, height),
            ..default()
        });
    }
}

/// Small rounded chip used by the toolbar and viewport overlays.
pub fn chip(ui: &mut egui::Ui, text: &str, color: egui::Color32, theme: Theme) {
    let font = egui::FontId::proportional(10.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let padding = egui::vec2(6.0, 2.0);
    let size = galley.size() + padding * 2.0;
    let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 6.0, theme.panel_bg_alt());
    ui.painter().galley(rect.min + padding, galley, color);
}

/// Framing helper shared by the toolbars and menus.
pub fn frame_entity(world: &mut World, entity: Entity) {
    if let Some(transform) = world.get::<GlobalTransform>(entity).copied() {
        world.resource_mut::<CameraFocusRequest>().target =
            Some((transform.translation(), 1.6));
    }
}
