//! Status Bar - Display coordinates, file info, and status
//!
//! Provides real-time status information at the bottom of the window.

use crate::theme::current_theme;
use egui::{Context, RichText, TopBottomPanel};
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
            SnapMode::None => "SNAP: OFF",
            SnapMode::Endpoint => "SNAP: END",
            SnapMode::Midpoint => "SNAP: MID",
            SnapMode::Center => "SNAP: CEN",
            SnapMode::Node => "SNAP: NOD",
            SnapMode::Quadrant => "SNAP: QUA",
            SnapMode::Intersection => "SNAP: INT",
            SnapMode::Extension => "SNAP: EXT",
            SnapMode::Insertion => "SNAP: INS",
            SnapMode::Perpendicular => "SNAP: PER",
            SnapMode::Tangent => "SNAP: TAN",
            SnapMode::Nearest => "SNAP: NEA",
            SnapMode::Apparent => "SNAP: APP",
            SnapMode::Parallel => "SNAP: PAR",
        }
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, SnapMode::None)
    }
}

/// Status bar component
pub struct StatusBar {
    mouse_world_pos: Option<Point2D>,
    current_file: Option<String>,
    entity_count: usize,
    active_command: Option<String>,
    command_prompt: Option<String>,
    snap_mode: SnapMode,
    ortho_mode: bool,
    grid_mode: bool,
    selection_count: usize,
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
            ortho_mode: false,
            grid_mode: false,
            selection_count: 0,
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
        self.ortho_mode = !self.ortho_mode;
    }

    /// Set ortho mode
    pub fn set_ortho(&mut self, enabled: bool) {
        self.ortho_mode = enabled;
    }

    /// Toggle grid mode
    pub fn toggle_grid(&mut self) {
        self.grid_mode = !self.grid_mode;
    }

    /// Set grid mode
    pub fn set_grid(&mut self, enabled: bool) {
        self.grid_mode = enabled;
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
        self.ortho_mode
    }

    /// Get grid mode
    pub fn grid_mode(&self) -> bool {
        self.grid_mode
    }

    /// Show the status bar
    pub fn show(&self, ctx: &Context) {
        let theme = current_theme();

        TopBottomPanel::bottom("status_bar")
            .min_height(24.0)
            .max_height(24.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_background;

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;

                    // Coordinates
                    self.show_coordinates(ui);

                    ui.separator();

                    // File info
                    self.show_file_info(ui);

                    ui.separator();

                    // Command status
                    self.show_command_status(ui);

                    // Right-aligned items
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Mode indicators
                        self.show_mode_indicators(ui);
                    });
                });
            });
    }

    fn show_coordinates(&self, ui: &mut egui::Ui) {
        let theme = current_theme();

        let coord_text = if let Some(pos) = &self.mouse_world_pos {
            format!("X: {:.4}  Y: {:.4}", pos.x, pos.y)
        } else {
            "X: ----  Y: ----".to_string()
        };

        ui.label(
            RichText::new(coord_text)
                .monospace()
                .color(theme.accent),
        );
    }

    fn show_file_info(&self, ui: &mut egui::Ui) {
        let theme = current_theme();

        if let Some(filename) = &self.current_file {
            // Extract just the filename from path
            let display_name = std::path::Path::new(filename)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(filename);

            ui.label(
                RichText::new(format!("File: {}", display_name))
                    .color(theme.text_secondary),
            );

            ui.label(
                RichText::new(format!("Entities: {}", self.entity_count))
                    .color(theme.text_secondary),
            );
        } else {
            ui.label(
                RichText::new("No file loaded")
                    .color(theme.text_disabled),
            );
        }

        if self.selection_count > 0 {
            ui.label(
                RichText::new(format!("Selected: {}", self.selection_count))
                    .color(theme.accent),
            );
        }
    }

    fn show_command_status(&self, ui: &mut egui::Ui) {
        let theme = current_theme();

        if let Some(cmd) = &self.active_command {
            ui.label(
                RichText::new(format!("Command: {}", cmd))
                    .color(theme.warning),
            );

            if let Some(prompt) = &self.command_prompt {
                ui.label(
                    RichText::new(prompt)
                        .color(theme.text_secondary),
                );
            }
        } else {
            ui.label(
                RichText::new("Ready")
                    .color(theme.success),
            );
        }
    }

    fn show_mode_indicators(&self, ui: &mut egui::Ui) {
        let theme = current_theme();

        // Snap mode
        let snap_color = if self.snap_mode.is_active() {
            theme.accent
        } else {
            theme.text_disabled
        };
        ui.label(
            RichText::new(self.snap_mode.label())
                .monospace()
                .size(10.0)
                .color(snap_color),
        );

        ui.separator();

        // Ortho mode
        let ortho_color = if self.ortho_mode {
            theme.accent
        } else {
            theme.text_disabled
        };
        ui.label(
            RichText::new("ORTHO")
                .monospace()
                .size(10.0)
                .color(ortho_color),
        );

        ui.separator();

        // Grid mode
        let grid_color = if self.grid_mode {
            theme.accent
        } else {
            theme.text_disabled
        };
        ui.label(
            RichText::new("GRID")
                .monospace()
                .size(10.0)
                .color(grid_color),
        );
    }

    /// Convert screen coordinates to world coordinates
    /// This is a utility function for coordinate display
    pub fn screen_to_world(
        screen_x: f64,
        screen_y: f64,
        viewport_width: f64,
        viewport_height: f64,
        translation_x: f64,
        translation_y: f64,
        scale: f64,
    ) -> Point2D {
        // Convert screen coordinates to normalized device coordinates
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0;

        // Apply inverse view transform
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
        assert!(status.active_command.is_none());
        assert_eq!(status.snap_mode, SnapMode::None);
    }

    #[test]
    fn test_set_mouse_position() {
        let mut status = StatusBar::new();
        status.set_mouse_position(Point2D::new(100.0, 200.0));

        assert!(status.mouse_world_pos.is_some());
        let pos = status.mouse_world_pos.unwrap();
        assert_eq!(pos.x, 100.0);
        assert_eq!(pos.y, 200.0);
    }

    #[test]
    fn test_set_file_info() {
        let mut status = StatusBar::new();
        status.set_file_info("test.dxf", 1000);

        assert_eq!(status.current_file, Some("test.dxf".to_string()));
        assert_eq!(status.entity_count, 1000);
    }

    #[test]
    fn test_snap_mode() {
        let mut status = StatusBar::new();
        assert!(!status.snap_mode.is_active());

        status.set_snap_mode(SnapMode::Endpoint);
        assert!(status.snap_mode.is_active());
        assert_eq!(status.snap_mode.label(), "SNAP: END");
    }

    #[test]
    fn test_toggle_modes() {
        let mut status = StatusBar::new();

        assert!(!status.ortho_mode);
        status.toggle_ortho();
        assert!(status.ortho_mode);
        status.toggle_ortho();
        assert!(!status.ortho_mode);

        assert!(!status.grid_mode);
        status.toggle_grid();
        assert!(status.grid_mode);
    }

    #[test]
    fn test_screen_to_world() {
        // Test identity transform
        let pos = StatusBar::screen_to_world(
            400.0, 300.0,  // screen center
            800.0, 600.0,  // viewport size
            0.0, 0.0,      // no translation
            1.0,           // no scale
        );

        // At center with identity transform, should be (0, 0)
        assert!((pos.x - 0.0).abs() < 0.001);
        assert!((pos.y - 0.0).abs() < 0.001);
    }
}
