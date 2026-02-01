//! Viewport Overlay - Crosshair cursor and UCS icon
//!
//! Provides professional CAD viewport overlays including crosshair cursor and UCS axis indicator.

use crate::theme::current_theme;
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

/// Viewport overlay settings
pub struct ViewportOverlay {
    /// Show crosshair cursor
    pub show_crosshair: bool,
    /// Show UCS icon
    pub show_ucs_icon: bool,
    /// Show grid
    pub show_grid: bool,
    /// Crosshair extends to viewport edges
    pub full_screen_crosshair: bool,
    /// Crosshair size (if not full screen)
    pub crosshair_size: f32,
    /// UCS icon size
    pub ucs_icon_size: f32,
    /// Grid spacing in world units
    pub grid_spacing: f64,
    /// Grid major line interval (every N lines)
    pub grid_major_interval: u32,
    /// Current cursor position in screen coordinates
    cursor_screen_pos: Option<Pos2>,
    /// Viewport rectangle
    viewport_rect: Option<Rect>,
    /// Current view transform (for grid)
    view_center: (f64, f64),
    view_scale: f64,
}

impl Default for ViewportOverlay {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewportOverlay {
    pub fn new() -> Self {
        Self {
            show_crosshair: true,
            show_ucs_icon: true,
            show_grid: true,
            full_screen_crosshair: true,
            crosshair_size: 50.0,
            ucs_icon_size: 60.0,
            grid_spacing: 10.0,
            grid_major_interval: 10,
            cursor_screen_pos: None,
            viewport_rect: None,
            view_center: (0.0, 0.0),
            view_scale: 1.0,
        }
    }

    /// Update cursor position
    pub fn set_cursor_pos(&mut self, pos: Option<Pos2>) {
        self.cursor_screen_pos = pos;
    }

    /// Update viewport rectangle
    pub fn set_viewport_rect(&mut self, rect: Rect) {
        self.viewport_rect = Some(rect);
    }

    /// Update view transform for grid rendering
    pub fn set_view_transform(&mut self, center_x: f64, center_y: f64, scale: f64) {
        self.view_center = (center_x, center_y);
        self.view_scale = scale;
    }

    /// Render the overlay on the given painter
    pub fn paint(&self, painter: &Painter) {
        let viewport = match self.viewport_rect {
            Some(rect) => rect,
            None => return,
        };

        // Draw grid first (background)
        if self.show_grid {
            self.paint_grid(painter, viewport);
        }

        // Draw UCS icon in bottom-left corner
        if self.show_ucs_icon {
            self.paint_ucs_icon(painter, viewport);
        }

        // Draw crosshair at cursor position
        if self.show_crosshair {
            if let Some(cursor_pos) = self.cursor_screen_pos {
                if viewport.contains(cursor_pos) {
                    self.paint_crosshair(painter, cursor_pos, viewport);
                }
            }
        }
    }

    /// Paint the grid
    fn paint_grid(&self, painter: &Painter, viewport: Rect) {
        let theme = current_theme();

        // Adaptive grid spacing based on zoom
        let mut effective_spacing = self.grid_spacing;
        let min_pixel_spacing = 10.0; // Minimum pixels between grid lines

        while effective_spacing * self.view_scale < min_pixel_spacing {
            effective_spacing *= self.grid_major_interval as f64;
        }

        // Grid colors
        let minor_color = Color32::from_rgba_unmultiplied(
            theme.border.r(),
            theme.border.g(),
            theme.border.b(),
            40,
        );
        let major_color = Color32::from_rgba_unmultiplied(
            theme.border.r(),
            theme.border.g(),
            theme.border.b(),
            80,
        );

        // Calculate visible world bounds
        let world_left = self.view_center.0 - (viewport.width() as f64 / 2.0 / self.view_scale);
        let world_right = self.view_center.0 + (viewport.width() as f64 / 2.0 / self.view_scale);
        let world_top = self.view_center.1 + (viewport.height() as f64 / 2.0 / self.view_scale);
        let world_bottom = self.view_center.1 - (viewport.height() as f64 / 2.0 / self.view_scale);

        // Calculate starting grid lines
        let start_x = (world_left / effective_spacing).floor() as i64;
        let end_x = (world_right / effective_spacing).ceil() as i64;
        let start_y = (world_bottom / effective_spacing).floor() as i64;
        let end_y = (world_top / effective_spacing).ceil() as i64;

        // Limit number of grid lines to prevent performance issues
        let max_lines = 200;
        if (end_x - start_x) > max_lines || (end_y - start_y) > max_lines {
            return; // Too zoomed out, skip grid
        }

        // Draw vertical lines
        for i in start_x..=end_x {
            let world_x = i as f64 * effective_spacing;
            let screen_x =
                viewport.center().x + ((world_x - self.view_center.0) * self.view_scale) as f32;

            if screen_x >= viewport.left() && screen_x <= viewport.right() {
                let is_major = i % (self.grid_major_interval as i64) == 0;
                let color = if is_major { major_color } else { minor_color };
                let width = if is_major { 1.0 } else { 0.5 };

                painter.line_segment(
                    [
                        Pos2::new(screen_x, viewport.top()),
                        Pos2::new(screen_x, viewport.bottom()),
                    ],
                    Stroke::new(width, color),
                );
            }
        }

        // Draw horizontal lines
        for i in start_y..=end_y {
            let world_y = i as f64 * effective_spacing;
            let screen_y =
                viewport.center().y - ((world_y - self.view_center.1) * self.view_scale) as f32;

            if screen_y >= viewport.top() && screen_y <= viewport.bottom() {
                let is_major = i % (self.grid_major_interval as i64) == 0;
                let color = if is_major { major_color } else { minor_color };
                let width = if is_major { 1.0 } else { 0.5 };

                painter.line_segment(
                    [
                        Pos2::new(viewport.left(), screen_y),
                        Pos2::new(viewport.right(), screen_y),
                    ],
                    Stroke::new(width, color),
                );
            }
        }
    }

    /// Paint the crosshair cursor
    fn paint_crosshair(&self, painter: &Painter, pos: Pos2, viewport: Rect) {
        // Use a bright, high-contrast color for crosshair visibility
        // Cyan/bright green stands out well against dark background
        let crosshair_color = Color32::from_rgb(0x00, 0xff, 0xaa); // Bright cyan-green
        let stroke = Stroke::new(1.0, crosshair_color);

        if self.full_screen_crosshair {
            // Full screen crosshair - extends to viewport edges
            // Horizontal line
            painter.line_segment(
                [
                    Pos2::new(viewport.left(), pos.y),
                    Pos2::new(viewport.right(), pos.y),
                ],
                stroke,
            );
            // Vertical line
            painter.line_segment(
                [
                    Pos2::new(pos.x, viewport.top()),
                    Pos2::new(pos.x, viewport.bottom()),
                ],
                stroke,
            );
        } else {
            // Fixed size crosshair
            let half_size = self.crosshair_size / 2.0;
            // Horizontal line
            painter.line_segment(
                [
                    Pos2::new(pos.x - half_size, pos.y),
                    Pos2::new(pos.x + half_size, pos.y),
                ],
                stroke,
            );
            // Vertical line
            painter.line_segment(
                [
                    Pos2::new(pos.x, pos.y - half_size),
                    Pos2::new(pos.x, pos.y + half_size),
                ],
                stroke,
            );
        }

        // Small center square for precision
        let center_size = 3.0;
        painter.rect_stroke(
            Rect::from_center_size(pos, Vec2::splat(center_size)),
            0.0,
            stroke,
            egui::StrokeKind::Outside,
        );
    }

    /// Paint the UCS (User Coordinate System) icon
    fn paint_ucs_icon(&self, painter: &Painter, viewport: Rect) {
        let size = self.ucs_icon_size;
        let margin = 20.0;

        // Position in bottom-left corner
        let origin = Pos2::new(
            viewport.left() + margin + size * 0.3,
            viewport.bottom() - margin - size * 0.3,
        );

        let axis_length = size * 0.7;

        // X axis (red, pointing right)
        let x_end = Pos2::new(origin.x + axis_length, origin.y);
        let x_color = Color32::from_rgb(255, 80, 80);
        painter.line_segment([origin, x_end], Stroke::new(2.0, x_color));
        self.paint_arrow_head(painter, x_end, Vec2::new(1.0, 0.0), x_color);
        painter.text(
            Pos2::new(x_end.x + 8.0, x_end.y),
            egui::Align2::LEFT_CENTER,
            "X",
            egui::FontId::proportional(12.0),
            x_color,
        );

        // Y axis (green, pointing up)
        let y_end = Pos2::new(origin.x, origin.y - axis_length);
        let y_color = Color32::from_rgb(80, 255, 80);
        painter.line_segment([origin, y_end], Stroke::new(2.0, y_color));
        self.paint_arrow_head(painter, y_end, Vec2::new(0.0, -1.0), y_color);
        painter.text(
            Pos2::new(y_end.x, y_end.y - 8.0),
            egui::Align2::CENTER_BOTTOM,
            "Y",
            egui::FontId::proportional(12.0),
            y_color,
        );

        // Origin circle
        painter.circle_filled(origin, 4.0, Color32::WHITE);
        painter.circle_stroke(origin, 4.0, Stroke::new(1.0, Color32::DARK_GRAY));
    }

    /// Paint an arrow head at the end of an axis
    fn paint_arrow_head(&self, painter: &Painter, tip: Pos2, direction: Vec2, color: Color32) {
        let arrow_size = 8.0;
        let arrow_angle = 0.5; // radians

        // Calculate perpendicular direction
        let perp = Vec2::new(-direction.y, direction.x);

        // Arrow base points
        let base1 = tip - direction * arrow_size + perp * arrow_size * arrow_angle;
        let base2 = tip - direction * arrow_size - perp * arrow_size * arrow_angle;

        painter.add(egui::Shape::convex_polygon(
            vec![tip, base1, base2],
            color,
            Stroke::NONE,
        ));
    }

    /// Show overlay settings UI
    pub fn show_settings(&mut self, ui: &mut egui::Ui) {
        // Grid settings
        ui.checkbox(&mut self.show_grid, "Show Grid");
        if self.show_grid {
            ui.horizontal(|ui| {
                ui.label("Spacing:");
                ui.add(
                    egui::DragValue::new(&mut self.grid_spacing)
                        .speed(1.0)
                        .range(1.0..=1000.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Major every:");
                let mut major = self.grid_major_interval as i32;
                if ui
                    .add(egui::DragValue::new(&mut major).speed(1).range(2..=20))
                    .changed()
                {
                    self.grid_major_interval = major as u32;
                }
            });
        }

        ui.separator();

        // Crosshair settings
        ui.checkbox(&mut self.show_crosshair, "Show Crosshair");
        if self.show_crosshair {
            ui.checkbox(&mut self.full_screen_crosshair, "Full Screen");
            if !self.full_screen_crosshair {
                ui.horizontal(|ui| {
                    ui.label("Size:");
                    ui.add(
                        egui::DragValue::new(&mut self.crosshair_size)
                            .speed(1.0)
                            .range(10.0..=200.0),
                    );
                });
            }
        }

        ui.separator();

        // UCS icon settings
        ui.checkbox(&mut self.show_ucs_icon, "Show UCS Icon");
        if self.show_ucs_icon {
            ui.horizontal(|ui| {
                ui.label("Size:");
                ui.add(
                    egui::DragValue::new(&mut self.ucs_icon_size)
                        .speed(1.0)
                        .range(30.0..=120.0),
                );
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewport_overlay_creation() {
        let overlay = ViewportOverlay::new();
        assert!(overlay.show_crosshair);
        assert!(overlay.show_ucs_icon);
        assert!(overlay.full_screen_crosshair);
    }

    #[test]
    fn test_cursor_position_update() {
        let mut overlay = ViewportOverlay::new();
        assert!(overlay.cursor_screen_pos.is_none());

        overlay.set_cursor_pos(Some(Pos2::new(100.0, 100.0)));
        assert!(overlay.cursor_screen_pos.is_some());

        overlay.set_cursor_pos(None);
        assert!(overlay.cursor_screen_pos.is_none());
    }
}
