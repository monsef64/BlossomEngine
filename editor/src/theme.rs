//! Editor visual theme — a calm, dark "studio" palette built on egui's `Visuals`.
//!
//! Three presets ship: **Midnight** (default), **Graphite** and **Paper** (light).

use bevy_egui::egui::{self, Color32, CornerRadius, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Midnight,
    Graphite,
    Paper,
}

impl Theme {
    pub fn all() -> [Theme; 3] {
        [Theme::Midnight, Theme::Graphite, Theme::Paper]
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Midnight => "Midnight",
            Theme::Graphite => "Graphite",
            Theme::Paper => "Paper",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name {
            "Graphite" => Theme::Graphite,
            "Paper" => Theme::Paper,
            _ => Theme::Midnight,
        }
    }

    pub fn is_dark(self) -> bool {
        !matches!(self, Theme::Paper)
    }

    /// Accent color used for selection, buttons and the play button.
    pub fn accent(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(242, 122, 166),
            Theme::Graphite => Color32::from_rgb(120, 190, 235),
            Theme::Paper => Color32::from_rgb(196, 74, 120),
        }
    }

    pub fn accent_soft(self) -> Color32 {
        let accent = self.accent();
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 60)
    }

    pub fn panel_bg(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(23, 24, 30),
            Theme::Graphite => Color32::from_rgb(30, 31, 34),
            Theme::Paper => Color32::from_rgb(246, 245, 248),
        }
    }

    pub fn panel_bg_alt(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(27, 28, 35),
            Theme::Graphite => Color32::from_rgb(35, 36, 40),
            Theme::Paper => Color32::from_rgb(238, 237, 242),
        }
    }

    pub fn text(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(216, 218, 227),
            Theme::Graphite => Color32::from_rgb(222, 224, 228),
            Theme::Paper => Color32::from_rgb(36, 37, 43),
        }
    }

    pub fn text_weak(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(138, 142, 158),
            Theme::Graphite => Color32::from_rgb(150, 154, 162),
            Theme::Paper => Color32::from_rgb(116, 118, 128),
        }
    }

    pub fn border(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(40, 42, 52),
            Theme::Graphite => Color32::from_rgb(50, 52, 58),
            Theme::Paper => Color32::from_rgb(212, 211, 218),
        }
    }

    pub fn widget_bg(self) -> Color32 {
        match self {
            Theme::Midnight => Color32::from_rgb(33, 35, 44),
            Theme::Graphite => Color32::from_rgb(44, 46, 52),
            Theme::Paper => Color32::from_rgb(255, 255, 255),
        }
    }

    /// Builds the egui style for this theme.
    pub fn visuals(self) -> Visuals {
        let mut visuals = if self.is_dark() {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = self.panel_bg();
        visuals.window_fill = self.panel_bg_alt();
        visuals.extreme_bg_color = match self {
            Theme::Paper => Color32::from_rgb(228, 227, 233),
            _ => Color32::from_rgb(18, 19, 24),
        };
        visuals.faint_bg_color = self.panel_bg_alt();
        visuals.override_text_color = Some(self.text());
        visuals.window_stroke = Stroke::new(1.0, self.border());
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.menu_corner_radius = CornerRadius::same(8);
        visuals.selection.bg_fill = self.accent_soft();
        visuals.selection.stroke = Stroke::new(1.0, self.accent());
        visuals.hyperlink_color = self.accent();

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = self.panel_bg_alt();
        widgets.noninteractive.weak_bg_fill = self.panel_bg_alt();
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border());
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_weak());
        widgets.noninteractive.corner_radius = CornerRadius::same(6);

        widgets.inactive.bg_fill = self.widget_bg();
        widgets.inactive.weak_bg_fill = self.widget_bg();
        widgets.inactive.bg_stroke = Stroke::new(1.0, self.border());
        widgets.inactive.fg_stroke = Stroke::new(1.0, self.text());
        widgets.inactive.corner_radius = CornerRadius::same(6);

        widgets.hovered.bg_fill = self.accent_soft();
        widgets.hovered.weak_bg_fill = self.accent_soft();
        widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent());
        widgets.hovered.fg_stroke = Stroke::new(1.0, self.text());
        widgets.hovered.corner_radius = CornerRadius::same(6);

        widgets.active.bg_fill = self.accent().gamma_multiply(0.75);
        widgets.active.weak_bg_fill = self.accent().gamma_multiply(0.75);
        widgets.active.bg_stroke = Stroke::new(1.0, self.accent());
        widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        widgets.active.corner_radius = CornerRadius::same(6);

        widgets.open.bg_fill = self.accent_soft();
        widgets.open.weak_bg_fill = self.accent_soft();
        widgets.open.bg_stroke = Stroke::new(1.0, self.accent());
        widgets.open.fg_stroke = Stroke::new(1.0, self.text());
        widgets.open.corner_radius = CornerRadius::same(6);

        visuals
    }

    /// Installs spacing, font sizes and this theme's visuals on the context.
    pub fn apply(self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals = self.visuals();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(9.0, 5.0);
        style.spacing.interact_size.y = 24.0;
        style.spacing.indent = 16.0;
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(13.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::proportional(13.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional(11.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional(17.0),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::monospace(12.0),
        );
        ctx.set_style(style);
    }
}

/// Semantic colors that are theme independent (axes, severity, tools).
pub mod palette {
    use bevy_egui::egui::Color32;

    pub const AXIS_X: Color32 = Color32::from_rgb(236, 88, 92);
    pub const AXIS_Y: Color32 = Color32::from_rgb(112, 214, 112);
    pub const AXIS_Z: Color32 = Color32::from_rgb(92, 152, 242);

    pub const ERROR: Color32 = Color32::from_rgb(240, 104, 100);
    pub const WARN: Color32 = Color32::from_rgb(236, 178, 84);
    pub const INFO: Color32 = Color32::from_rgb(126, 186, 240);
    pub const DEBUG: Color32 = Color32::from_rgb(150, 156, 170);

    pub const PLAY: Color32 = Color32::from_rgb(104, 208, 142);
    pub const PAUSE: Color32 = Color32::from_rgb(236, 178, 84);
    pub const STOP: Color32 = Color32::from_rgb(232, 106, 106);
}
