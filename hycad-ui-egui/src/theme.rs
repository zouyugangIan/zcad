//! Theme module - AutoCAD-style dark theme for Hy-CAD Desktop
//!
//! Provides consistent styling matching the cloud CAD interface.

use egui::{Color32, Context, FontFamily, FontId, Stroke, Style, TextStyle, Visuals};

/// Dark theme configuration matching cloud CAD
#[derive(Debug, Clone)]
pub struct Theme {
    // Background colors
    pub background: Color32,
    pub panel_background: Color32,
    pub panel_header: Color32,
    pub viewport_background: Color32,

    // Border colors
    pub border: Color32,
    pub border_light: Color32,
    pub border_dark: Color32,

    // Text colors
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_disabled: Color32,

    // Accent colors
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,

    // Button colors
    pub button_normal: Color32,
    pub button_hover: Color32,
    pub button_active: Color32,
    pub button_disabled: Color32,

    // Status colors
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub info: Color32,

    // Ribbon specific
    pub ribbon_background: Color32,
    pub ribbon_panel: Color32,
    pub ribbon_button: Color32,
    pub ribbon_button_hover: Color32,
    pub ribbon_button_active: Color32,

    // Command line specific
    pub command_background: Color32,
    pub command_input: Color32,
    pub command_prompt: Color32,

    // Layer panel specific
    pub layer_row_even: Color32,
    pub layer_row_odd: Color32,
    pub layer_row_selected: Color32,
    pub layer_current: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// Create the default dark theme matching cloud CAD
    pub fn dark() -> Self {
        Self {
            // Background colors - matching cloud CAD
            background: Color32::from_rgb(0x1e, 0x1e, 0x1e),
            panel_background: Color32::from_rgb(0x2d, 0x2d, 0x2d),
            panel_header: Color32::from_rgb(0x36, 0x36, 0x36),
            viewport_background: Color32::from_rgb(0x1a, 0x1a, 0x1a),

            // Border colors
            border: Color32::from_rgb(0x40, 0x40, 0x40),
            border_light: Color32::from_rgb(0x50, 0x50, 0x50),
            border_dark: Color32::from_rgb(0x30, 0x30, 0x30),

            // Text colors
            text_primary: Color32::from_rgb(0xff, 0xff, 0xff),
            text_secondary: Color32::from_rgb(0xcc, 0xcc, 0xcc),
            text_disabled: Color32::from_rgb(0x88, 0x88, 0x88),

            // Accent colors - blue theme
            accent: Color32::from_rgb(0x00, 0xaa, 0xff),
            accent_hover: Color32::from_rgb(0x10, 0x6e, 0xbe),
            accent_active: Color32::from_rgb(0x00, 0x78, 0xd4),

            // Button colors
            button_normal: Color32::from_rgb(0x40, 0x40, 0x40),
            button_hover: Color32::from_rgb(0x50, 0x50, 0x50),
            button_active: Color32::from_rgb(0x00, 0x78, 0xd4),
            button_disabled: Color32::from_rgb(0x30, 0x30, 0x30),

            // Status colors
            success: Color32::from_rgb(0x4f, 0xc3, 0xf7),
            error: Color32::from_rgb(0xff, 0x6b, 0x6b),
            warning: Color32::from_rgb(0xff, 0xd5, 0x4f),
            info: Color32::from_rgb(0x4f, 0xc3, 0xf7),

            // Ribbon specific
            ribbon_background: Color32::from_rgb(0x2d, 0x2d, 0x2d),
            ribbon_panel: Color32::from_rgb(0x3a, 0x3a, 0x3a),
            ribbon_button: Color32::from_rgb(0x48, 0x48, 0x48),
            ribbon_button_hover: Color32::from_rgb(0x55, 0x55, 0x55),
            ribbon_button_active: Color32::from_rgb(0x00, 0x99, 0xff),

            // Command line specific
            command_background: Color32::from_rgb(0x1a, 0x1a, 0x1a),
            command_input: Color32::from_rgb(0x25, 0x25, 0x25),
            command_prompt: Color32::from_rgb(0xff, 0xd5, 0x4f),

            // Layer panel specific
            layer_row_even: Color32::from_rgb(0x2a, 0x2a, 0x2a),
            layer_row_odd: Color32::from_rgb(0x2d, 0x2d, 0x2d),
            layer_row_selected: Color32::from_rgb(0x00, 0x78, 0xd4),
            layer_current: Color32::from_rgb(0x2a, 0x3a, 0x4a),
        }
    }

    /// Apply this theme to an egui Context
    pub fn apply(&self, ctx: &Context) {
        let mut style = Style::default();

        // Configure visuals for dark theme
        let mut visuals = Visuals::dark();

        // Window and panel backgrounds
        visuals.window_fill = self.panel_background;
        visuals.panel_fill = self.panel_background;
        visuals.extreme_bg_color = self.background;
        visuals.faint_bg_color = self.viewport_background;

        // Widget colors
        visuals.widgets.noninteractive.bg_fill = self.button_normal;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text_secondary);

        visuals.widgets.inactive.bg_fill = self.button_normal;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, self.text_primary);

        visuals.widgets.hovered.bg_fill = self.button_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, self.text_primary);

        visuals.widgets.active.bg_fill = self.button_active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, self.text_primary);

        visuals.widgets.open.bg_fill = self.button_active;
        visuals.widgets.open.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.open.fg_stroke = Stroke::new(1.0, self.text_primary);

        // Selection colors
        visuals.selection.bg_fill = self.accent.linear_multiply(0.3);
        visuals.selection.stroke = Stroke::new(1.0, self.accent);

        // Hyperlink color
        visuals.hyperlink_color = self.accent;

        // Rounding is configured via widget styles in newer egui versions

        style.visuals = visuals;

        // Configure text styles
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(10.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Body,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );

        // Spacing
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.window_margin = egui::Margin::same(8);
        style.spacing.button_padding = egui::vec2(8.0, 4.0);

        ctx.set_style(style);
    }

    /// Get color for command history item based on type
    pub fn command_history_color(&self, success: bool) -> Color32 {
        if success {
            self.success
        } else {
            self.error
        }
    }

    /// Get layer row background color
    pub fn layer_row_color(&self, index: usize, is_selected: bool, is_current: bool) -> Color32 {
        if is_selected {
            self.layer_row_selected
        } else if is_current {
            self.layer_current
        } else if index % 2 == 0 {
            self.layer_row_even
        } else {
            self.layer_row_odd
        }
    }
}

use std::sync::OnceLock;

/// Global theme instance
static CURRENT_THEME: OnceLock<Theme> = OnceLock::new();

/// Get the current theme (creates default if not set)
pub fn current_theme() -> &'static Theme {
    CURRENT_THEME.get_or_init(Theme::dark)
}

/// Set the current theme (only works if not already set)
pub fn set_theme(theme: Theme) {
    let _ = CURRENT_THEME.set(theme);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dark_theme_creation() {
        let theme = Theme::dark();
        assert_eq!(theme.background, Color32::from_rgb(0x1e, 0x1e, 0x1e));
        assert_eq!(theme.accent, Color32::from_rgb(0x00, 0xaa, 0xff));
    }

    #[test]
    fn test_layer_row_color() {
        let theme = Theme::dark();

        // Selected takes priority
        assert_eq!(
            theme.layer_row_color(0, true, false),
            theme.layer_row_selected
        );

        // Current takes priority over alternating
        assert_eq!(
            theme.layer_row_color(0, false, true),
            theme.layer_current
        );

        // Alternating colors
        assert_eq!(
            theme.layer_row_color(0, false, false),
            theme.layer_row_even
        );
        assert_eq!(
            theme.layer_row_color(1, false, false),
            theme.layer_row_odd
        );
    }

    #[test]
    fn test_command_history_color() {
        let theme = Theme::dark();
        assert_eq!(theme.command_history_color(true), theme.success);
        assert_eq!(theme.command_history_color(false), theme.error);
    }
}
