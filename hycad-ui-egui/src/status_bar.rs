//! Status Bar - Professional CAD status bar with mode toggle buttons
//!
//! Provides real-time status information and mode toggle controls at the bottom of the window.

use crate::theme::current_theme;
use egui::{
    Color32, Context, CornerRadius, FontId, RichText, Sense, Stroke, StrokeKind, TopBottomPanel,
    Vec2,
};
use hycad_core_types::Point2D;

/// Snap mode options
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SnapMode {
    #[default]
    None,
    Endpoint,
    Midpoint,
    Center,
    Node,
    Quadrant,
    Intersection,
    Extension,
    Insertion,
    Perpendicular,
    Tangent,
    Nearest,
    Apparent,
    Parallel,
}

impl SnapMode {
    pub fn label(&self) -> &'static str {
        match self {
            SnapMode::None => "OFF",
            SnapMode::Endpoint => "END",
            SnapMode::Midpoint => "MID",
            SnapMode::Center => "CEN",
            SnapMode::Node => "NOD",
            SnapMode::Quadrant => "QUA",
            SnapMode::Intersection => "INT",
            SnapMode::Extension => "EXT",
            SnapMode::Insertion => "INS",
            SnapMode::Perpendicular => "PER",
            SnapMode::Tangent => "TAN",
            SnapMode::Nearest => "NEA",
            SnapMode::Apparent => "APP",
            SnapMode::Parallel => "PAR",
        }
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, SnapMode::None)
    }
}

/// Mode toggle button state
#[derive(Debug, Clone, Copy)]
struct ModeButton {
    label: &'static str,
    tooltip: &'static str,
    key: &'static str,
}

const MODE_BUTTONS: &[ModeButton] = &[
    ModeButton {
        label: "MODEL",
        tooltip: "Model Space",
        key: "MODEL",
    },
    ModeButton {
        label: "LAYOUT",
        tooltip: "Layout Space",
        key: "LAYOUT",
    },
];

const TOGGLE_BUTTONS: &[ModeButton] = &[
    ModeButton {
        label: "GRID",
        tooltip: "Grid Display (F7)",
        key: "GRID",
    },
    ModeButton {
        label: "SNAP",
        tooltip: "Grid Snap (F9)",
        key: "SNAP",
    },
    ModeButton {
        label: "ORTHO",
        tooltip: "Ortho Mode (F8)",
        key: "ORTHO",
    },
    ModeButton {
        label: "POLAR",
        tooltip: "Polar Tracking (F10)",
        key: "POLAR",
    },
    ModeButton {
        label: "OSNAP",
        tooltip: "Object Snap (F3)",
        key: "OSNAP",
    },
    ModeButton {
        label: "OTRACK",
        tooltip: "Object Tracking (F11)",
        key: "OTRACK",
    },
    ModeButton {
        label: "DYN",
        tooltip: "Dynamic Input (F12)",
        key: "DYN",
    },
    ModeButton {
        label: "LWT",
        tooltip: "Lineweight Display",
        key: "LWT",
    },
];

/// Status bar component
pub struct StatusBar {
    mouse_world_pos: Option<Point2D>,
    current_file: Option<String>,
    entity_count: usize,
    active_command: Option<String>,
    command_prompt: Option<String>,
    snap_mode: SnapMode,
    selection_count: usize,

    // Mode toggles
    grid_enabled: bool,
    snap_enabled: bool,
    ortho_enabled: bool,
    polar_enabled: bool,
    osnap_enabled: bool,
    otrack_enabled: bool,
    dyn_enabled: bool,
    lwt_enabled: bool,
    model_space: bool, // true = model, false = layout
}

impl StatusBar {
    pub fn new() -> Self {
        Self {
            mouse_world_pos: None,
            current_file: None,
            entity_count: 0,
            active_command: None,
            command_prompt: None,
            snap_mode: SnapMode::None,
            selection_count: 0,
            grid_enabled: true,
            snap_enabled: false,
            ortho_enabled: false,
            polar_enabled: false,
            osnap_enabled: true,
            otrack_enabled: false,
            dyn_enabled: true,
            lwt_enabled: false,
            model_space: true,
        }
    }

    /// Set mouse world position
    pub fn set_mouse_position(&mut self, pos: Point2D) {
        self.mouse_world_pos = Some(pos);
    }

    /// Clear mouse position
    pub fn clear_mouse_position(&mut self) {
        self.mouse_world_pos = None;
    }

    /// Set file information
    pub fn set_file_info(&mut self, filename: &str, entity_count: usize) {
        self.current_file = Some(filename.to_string());
        self.entity_count = entity_count;
    }

    /// Clear file information
    pub fn clear_file_info(&mut self) {
        self.current_file = None;
        self.entity_count = 0;
    }

    /// Set active command
    pub fn set_active_command(&mut self, cmd: Option<&str>) {
        self.active_command = cmd.map(|s| s.to_string());
    }

    /// Set command prompt
    pub fn set_command_prompt(&mut self, prompt: Option<&str>) {
        self.command_prompt = prompt.map(|s| s.to_string());
    }

    /// Set snap mode
    pub fn set_snap_mode(&mut self, mode: SnapMode) {
        self.snap_mode = mode;
    }

    /// Toggle ortho mode
    pub fn toggle_ortho(&mut self) {
        self.ortho_enabled = !self.ortho_enabled;
    }

    /// Set ortho mode
    pub fn set_ortho(&mut self, enabled: bool) {
        self.ortho_enabled = enabled;
    }

    /// Toggle grid mode
    pub fn toggle_grid(&mut self) {
        self.grid_enabled = !self.grid_enabled;
    }

    /// Set grid mode
    pub fn set_grid(&mut self, enabled: bool) {
        self.grid_enabled = enabled;
    }

    /// Set selection count
    pub fn set_selection_count(&mut self, count: usize) {
        self.selection_count = count;
    }

    /// Get current snap mode
    pub fn snap_mode(&self) -> SnapMode {
        self.snap_mode
    }

    /// Get ortho mode
    pub fn ortho_mode(&self) -> bool {
        self.ortho_enabled
    }

    /// Get grid mode
    pub fn grid_mode(&self) -> bool {
        self.grid_enabled
    }

    /// Toggle a mode by key
    fn toggle_mode(&mut self, key: &str) {
        match key {
            "GRID" => self.grid_enabled = !self.grid_enabled,
            "SNAP" => self.snap_enabled = !self.snap_enabled,
            "ORTHO" => self.ortho_enabled = !self.ortho_enabled,
            "POLAR" => self.polar_enabled = !self.polar_enabled,
            "OSNAP" => self.osnap_enabled = !self.osnap_enabled,
            "OTRACK" => self.otrack_enabled = !self.otrack_enabled,
            "DYN" => self.dyn_enabled = !self.dyn_enabled,
            "LWT" => self.lwt_enabled = !self.lwt_enabled,
            "MODEL" => self.model_space = true,
            "LAYOUT" => self.model_space = false,
            _ => {}
        }
    }

    /// Check if a mode is enabled
    fn is_mode_enabled(&self, key: &str) -> bool {
        match key {
            "GRID" => self.grid_enabled,
            "SNAP" => self.snap_enabled,
            "ORTHO" => self.ortho_enabled,
            "POLAR" => self.polar_enabled,
            "OSNAP" => self.osnap_enabled,
            "OTRACK" => self.otrack_enabled,
            "DYN" => self.dyn_enabled,
            "LWT" => self.lwt_enabled,
            "MODEL" => self.model_space,
            "LAYOUT" => !self.model_space,
            _ => false,
        }
    }

    /// Show the status bar
    pub fn show(&mut self, ctx: &Context) {
        let theme = current_theme();

        TopBottomPanel::bottom("status_bar")
            .min_height(26.0)
            .max_height(26.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_background;

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    // Model/Layout tabs
                    for button in MODE_BUTTONS {
                        let is_active = self.is_mode_enabled(button.key);
                        if self.show_mode_tab(ui, button.label, button.tooltip, is_active) {
                            self.toggle_mode(button.key);
                        }
                    }

                    ui.add_space(8.0);
                    self.show_separator(ui);
                    ui.add_space(8.0);

                    // Coordinates
                    self.show_coordinates(ui);

                    ui.add_space(8.0);
                    self.show_separator(ui);
                    ui.add_space(8.0);

                    // Right-aligned toggle buttons
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;

                        // Toggle buttons (reversed order due to right-to-left)
                        for button in TOGGLE_BUTTONS.iter().rev() {
                            let is_enabled = self.is_mode_enabled(button.key);
                            if self.show_toggle_button(ui, button.label, button.tooltip, is_enabled)
                            {
                                self.toggle_mode(button.key);
                            }
                        }
                    });
                });
            });
    }

    fn show_coordinates(&self, ui: &mut egui::Ui) {
        let theme = current_theme();

        let coord_text = if let Some(pos) = &self.mouse_world_pos {
            format!("X: {:.4}  Y: {:.4}", pos.x, pos.y)
        } else {
            "X: 0.0000  Y: 0.0000".to_string()
        };

        ui.label(
            RichText::new(coord_text)
                .monospace()
                .size(11.0)
                .color(theme.text_primary),
        );
    }

    fn show_separator(&self, ui: &mut egui::Ui) {
        let theme = current_theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());

        if ui.is_rect_visible(rect) {
            ui.painter().vline(
                rect.center().x,
                rect.y_range(),
                Stroke::new(1.0, theme.border),
            );
        }
    }

    fn show_mode_tab(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        tooltip: &str,
        is_active: bool,
    ) -> bool {
        let theme = current_theme();
        let size = Vec2::new(36.0, 20.0);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            let bg_color = if is_active {
                theme.accent
            } else if response.hovered() {
                theme.button_hover
            } else {
                theme.button_normal
            };

            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), bg_color);

            let text_color = if is_active {
                Color32::WHITE
            } else {
                theme.text_primary
            };

            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(10.0),
                text_color,
            );
        }

        response.on_hover_text(tooltip).clicked()
    }

    fn show_toggle_button(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        tooltip: &str,
        is_enabled: bool,
    ) -> bool {
        let theme = current_theme();

        // Calculate width based on label length
        let text_width = label.chars().count() as f32 * 7.0 + 12.0;
        let size = Vec2::new(text_width.max(36.0), 20.0);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            // Background
            let bg_color = if is_enabled {
                Color32::from_rgb(0x00, 0x5a, 0x9e) // Blue when enabled
            } else if response.hovered() {
                theme.button_hover
            } else {
                theme.button_normal
            };

            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), bg_color);

            // Border
            let border_color = if is_enabled {
                theme.accent
            } else {
                theme.border
            };
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0, border_color),
                StrokeKind::Outside,
            );

            // Text
            let text_color = if is_enabled {
                Color32::WHITE
            } else {
                theme.text_secondary
            };

            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(9.0),
                text_color,
            );
        }

        response.on_hover_text(tooltip).clicked()
    }

    /// Convert screen coordinates to world coordinates
    pub fn screen_to_world(
        screen_x: f64,
        screen_y: f64,
        viewport_width: f64,
        viewport_height: f64,
        translation_x: f64,
        translation_y: f64,
        scale: f64,
    ) -> Point2D {
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0;

        let world_x = (ndc_x / scale) - translation_x;
        let world_y = (ndc_y / scale) - translation_y;

        Point2D::new(world_x, world_y)
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_bar_creation() {
        let status = StatusBar::new();
        assert!(status.mouse_world_pos.is_none());
        assert!(status.current_file.is_none());
        assert_eq!(status.entity_count, 0);
    }

    #[test]
    fn test_mode_toggles() {
        let mut status = StatusBar::new();

        assert!(status.grid_enabled);
        status.toggle_grid();
        assert!(!status.grid_enabled);

        assert!(!status.ortho_enabled);
        status.toggle_ortho();
        assert!(status.ortho_enabled);
    }

    #[test]
    fn test_snap_mode() {
        let mut status = StatusBar::new();
        assert!(!status.snap_mode.is_active());

        status.set_snap_mode(SnapMode::Endpoint);
        assert!(status.snap_mode.is_active());
        assert_eq!(status.snap_mode.label(), "END");
    }
}
