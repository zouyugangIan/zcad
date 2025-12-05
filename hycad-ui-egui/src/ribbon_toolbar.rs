//! Ribbon Toolbar - AutoCAD-style ribbon interface
//!
//! Provides a professional ribbon toolbar with Draw, Modify, Annotate, Tools, and View panels.

use crate::{theme::current_theme, Tool, UIEvent};
use egui::{Context, RichText, Sense, TopBottomPanel, Ui, Vec2};

/// Command shortcut definitions (AutoCAD compatible)
pub const COMMAND_SHORTCUTS: &[(&str, &str, &str, &str)] = &[
    // Draw commands
    ("L", "LINE", "Line", "Draw a line segment"),
    ("PL", "PLINE", "Polyline", "Draw a polyline"),
    ("C", "CIRCLE", "Circle", "Draw a circle"),
    ("A", "ARC", "Arc", "Draw an arc"),
    ("REC", "RECTANGLE", "Rectangle", "Draw a rectangle"),
    ("POL", "POLYGON", "Polygon", "Draw a polygon"),
    ("EL", "ELLIPSE", "Ellipse", "Draw an ellipse"),
    ("SPL", "SPLINE", "Spline", "Draw a spline curve"),
    ("H", "HATCH", "Hatch", "Create hatch pattern"),
    ("PO", "POINT", "Point", "Draw a point"),
    // Modify commands
    ("M", "MOVE", "Move", "Move selected entities"),
    ("CO", "COPY", "Copy", "Copy selected entities"),
    ("RO", "ROTATE", "Rotate", "Rotate selected entities"),
    ("SC", "SCALE", "Scale", "Scale selected entities"),
    ("MI", "MIRROR", "Mirror", "Mirror selected entities"),
    ("TR", "TRIM", "Trim", "Trim entities"),
    ("EX", "EXTEND", "Extend", "Extend entities"),
    ("O", "OFFSET", "Offset", "Offset entities"),
    ("F", "FILLET", "Fillet", "Create fillet"),
    ("E", "ERASE", "Erase", "Delete selected entities"),
    // Annotate commands
    ("DLI", "DIMLINEAR", "Linear", "Linear dimension"),
    ("DAL", "DIMALIGNED", "Aligned", "Aligned dimension"),
    ("DRA", "DIMRADIUS", "Radius", "Radius dimension"),
    ("DDI", "DIMDIAMETER", "Diameter", "Diameter dimension"),
    ("DAN", "DIMANGULAR", "Angular", "Angular dimension"),
    ("T", "TEXT", "Text", "Single line text"),
    ("MT", "MTEXT", "MText", "Multiline text"),
    ("LE", "LEADER", "Leader", "Create leader"),
    // Tools commands
    ("DI", "DIST", "Distance", "Measure distance"),
    ("AREA", "AREA", "Area", "Measure area"),
    ("ID", "ID", "ID Point", "Get point coordinates"),
    ("LIST", "LIST", "List", "List entity properties"),
    ("RE", "REGEN", "Regen", "Regenerate display"),
    // View commands
    ("Z", "ZOOM", "Zoom", "Zoom view"),
    ("P", "PAN", "Pan", "Pan view"),
    ("ZE", "ZOOM EXTENTS", "Extents", "Zoom to extents"),
    ("ZW", "ZOOM WINDOW", "Window", "Zoom to window"),
];

/// Button size variants for responsive layout
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ButtonSize {
    Large,  // 52x52 - default
    Medium, // 44x44 - window < 1200px
    Small,  // 38x38 - window < 768px
}

impl ButtonSize {
    pub fn dimensions(&self) -> Vec2 {
        match self {
            ButtonSize::Large => Vec2::new(52.0, 52.0),
            ButtonSize::Medium => Vec2::new(44.0, 44.0),
            ButtonSize::Small => Vec2::new(38.0, 38.0),
        }
    }

    pub fn icon_size(&self) -> f32 {
        match self {
            ButtonSize::Large => 20.0,
            ButtonSize::Medium => 17.0,
            ButtonSize::Small => 15.0,
        }
    }

    pub fn show_label(&self) -> bool {
        !matches!(self, ButtonSize::Small)
    }

    pub fn from_width(width: f32) -> Self {
        if width < 768.0 {
            ButtonSize::Small
        } else if width < 1200.0 {
            ButtonSize::Medium
        } else {
            ButtonSize::Large
        }
    }
}

/// A single ribbon button
#[derive(Debug, Clone)]
pub struct RibbonButton {
    pub command: String,
    pub full_command: String,
    pub label: String,
    pub icon: String,
    pub tooltip: String,
}

impl RibbonButton {
    pub fn new(command: &str, full_command: &str, label: &str, icon: &str, tooltip: &str) -> Self {
        Self {
            command: command.to_string(),
            full_command: full_command.to_string(),
            label: label.to_string(),
            icon: icon.to_string(),
            tooltip: format!("{} ({})", tooltip, command),
        }
    }
}

/// A panel containing multiple ribbon buttons
#[derive(Debug, Clone)]
pub struct RibbonPanel {
    pub title: String,
    pub buttons: Vec<RibbonButton>,
}

impl RibbonPanel {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            buttons: Vec::new(),
        }
    }

    pub fn add_button(&mut self, button: RibbonButton) {
        self.buttons.push(button);
    }
}

/// The main ribbon toolbar component
pub struct RibbonToolbar {
    panels: Vec<RibbonPanel>,
    active_command: Option<String>,
    button_size: ButtonSize,
}

impl RibbonToolbar {
    pub fn new() -> Self {
        let mut toolbar = Self {
            panels: Vec::new(),
            active_command: None,
            button_size: ButtonSize::Large,
        };
        toolbar.init_panels();
        toolbar
    }

    fn init_panels(&mut self) {
        // Draw panel
        let mut draw_panel = RibbonPanel::new("Draw");
        draw_panel.add_button(RibbonButton::new("L", "LINE", "Line", "╱", "Draw a line"));
        draw_panel.add_button(RibbonButton::new("PL", "PLINE", "Polyline", "⌇", "Draw a polyline"));
        draw_panel.add_button(RibbonButton::new("C", "CIRCLE", "Circle", "○", "Draw a circle"));
        draw_panel.add_button(RibbonButton::new("A", "ARC", "Arc", "◠", "Draw an arc"));
        draw_panel.add_button(RibbonButton::new("REC", "RECTANGLE", "Rect", "▭", "Draw a rectangle"));
        draw_panel.add_button(RibbonButton::new("POL", "POLYGON", "Polygon", "⬡", "Draw a polygon"));
        draw_panel.add_button(RibbonButton::new("EL", "ELLIPSE", "Ellipse", "⬭", "Draw an ellipse"));
        draw_panel.add_button(RibbonButton::new("SPL", "SPLINE", "Spline", "〰", "Draw a spline"));
        draw_panel.add_button(RibbonButton::new("H", "HATCH", "Hatch", "▤", "Create hatch"));
        draw_panel.add_button(RibbonButton::new("PO", "POINT", "Point", "•", "Draw a point"));
        self.panels.push(draw_panel);

        // Modify panel
        let mut modify_panel = RibbonPanel::new("Modify");
        modify_panel.add_button(RibbonButton::new("M", "MOVE", "Move", "↔", "Move entities"));
        modify_panel.add_button(RibbonButton::new("CO", "COPY", "Copy", "⧉", "Copy entities"));
        modify_panel.add_button(RibbonButton::new("RO", "ROTATE", "Rotate", "↻", "Rotate entities"));
        modify_panel.add_button(RibbonButton::new("SC", "SCALE", "Scale", "⤢", "Scale entities"));
        modify_panel.add_button(RibbonButton::new("MI", "MIRROR", "Mirror", "⎅", "Mirror entities"));
        modify_panel.add_button(RibbonButton::new("TR", "TRIM", "Trim", "✂", "Trim entities"));
        modify_panel.add_button(RibbonButton::new("EX", "EXTEND", "Extend", "⟼", "Extend entities"));
        modify_panel.add_button(RibbonButton::new("O", "OFFSET", "Offset", "⫽", "Offset entities"));
        modify_panel.add_button(RibbonButton::new("F", "FILLET", "Fillet", "⌒", "Create fillet"));
        modify_panel.add_button(RibbonButton::new("E", "ERASE", "Erase", "🗑", "Delete entities"));
        self.panels.push(modify_panel);

        // Annotate panel
        let mut annotate_panel = RibbonPanel::new("Annotate");
        annotate_panel.add_button(RibbonButton::new("DLI", "DIMLINEAR", "Linear", "↔̲", "Linear dimension"));
        annotate_panel.add_button(RibbonButton::new("DAL", "DIMALIGNED", "Aligned", "⤡", "Aligned dimension"));
        annotate_panel.add_button(RibbonButton::new("DRA", "DIMRADIUS", "Radius", "R", "Radius dimension"));
        annotate_panel.add_button(RibbonButton::new("DDI", "DIMDIAMETER", "Diameter", "⌀", "Diameter dimension"));
        annotate_panel.add_button(RibbonButton::new("DAN", "DIMANGULAR", "Angular", "∠", "Angular dimension"));
        annotate_panel.add_button(RibbonButton::new("T", "TEXT", "Text", "A", "Single line text"));
        annotate_panel.add_button(RibbonButton::new("MT", "MTEXT", "MText", "≡A", "Multiline text"));
        annotate_panel.add_button(RibbonButton::new("LE", "LEADER", "Leader", "↗", "Create leader"));
        self.panels.push(annotate_panel);

        // Tools panel
        let mut tools_panel = RibbonPanel::new("Tools");
        tools_panel.add_button(RibbonButton::new("DI", "DIST", "Distance", "📏", "Measure distance"));
        tools_panel.add_button(RibbonButton::new("AREA", "AREA", "Area", "▢", "Measure area"));
        tools_panel.add_button(RibbonButton::new("ID", "ID", "ID Point", "📍", "Get coordinates"));
        tools_panel.add_button(RibbonButton::new("LIST", "LIST", "List", "📋", "List properties"));
        tools_panel.add_button(RibbonButton::new("RE", "REGEN", "Regen", "🔄", "Regenerate"));
        self.panels.push(tools_panel);

        // View panel
        let mut view_panel = RibbonPanel::new("View");
        view_panel.add_button(RibbonButton::new("Z", "ZOOM", "Zoom", "🔍", "Zoom view"));
        view_panel.add_button(RibbonButton::new("P", "PAN", "Pan", "✋", "Pan view"));
        view_panel.add_button(RibbonButton::new("ZE", "ZOOM EXTENTS", "Extents", "⛶", "Zoom extents"));
        view_panel.add_button(RibbonButton::new("ZW", "ZOOM WINDOW", "Window", "⬚", "Zoom window"));
        self.panels.push(view_panel);
    }

    /// Adjust button size based on window width
    pub fn adjust_for_width(&mut self, width: f32) {
        self.button_size = ButtonSize::from_width(width);
    }

    /// Set the active command
    pub fn set_active_command(&mut self, command: Option<&str>) {
        self.active_command = command.map(|s| s.to_string());
    }

    /// Get the active command
    pub fn get_active_command(&self) -> Option<&str> {
        self.active_command.as_deref()
    }

    /// Convert command to Tool enum
    pub fn command_to_tool(command: &str) -> Option<Tool> {
        match command.to_uppercase().as_str() {
            "L" | "LINE" => Some(Tool::DrawLine),
            "C" | "CIRCLE" => Some(Tool::DrawCircle),
            "M" | "MOVE" => Some(Tool::Move),
            "E" | "ERASE" => Some(Tool::Delete),
            _ => None,
        }
    }

    /// Show the ribbon toolbar
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        TopBottomPanel::top("ribbon_toolbar")
            .min_height(80.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.ribbon_background;

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    for panel in &self.panels {
                        self.show_panel(ui, panel, events);
                    }
                });
            });
    }

    fn show_panel(&self, ui: &mut Ui, panel: &RibbonPanel, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.style_mut().visuals.widgets.noninteractive.bg_fill = theme.ribbon_panel;

            ui.vertical(|ui| {
                // Panel content
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;

                    for button in &panel.buttons {
                        if self.show_button(ui, button) {
                            // Emit command event
                            events.push(UIEvent::CommandExecute(button.command.clone()));

                            // Also emit tool selection if applicable
                            if let Some(tool) = Self::command_to_tool(&button.command) {
                                events.push(UIEvent::ToolSelected(tool));
                            }
                        }
                    }
                });

                // Panel title
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(&panel.title)
                            .size(10.0)
                            .color(theme.text_secondary),
                    );
                });
            });
        });
    }

    fn show_button(&self, ui: &mut Ui, button: &RibbonButton) -> bool {
        let theme = current_theme();
        let size = self.button_size.dimensions();
        let is_active = self
            .active_command
            .as_ref()
            .map(|c| c == &button.command)
            .unwrap_or(false);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            let visuals = if is_active {
                theme.ribbon_button_active
            } else if response.hovered() {
                theme.ribbon_button_hover
            } else {
                theme.ribbon_button
            };

            // Draw button background
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius::same(5),
                visuals,
            );

            // Draw border
            let border_color = if is_active || response.hovered() {
                theme.accent
            } else {
                theme.border
            };
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(5),
                egui::Stroke::new(1.0, border_color),
                egui::StrokeKind::Outside,
            );

            // Draw icon
            let icon_size = self.button_size.icon_size();
            let icon_pos = if self.button_size.show_label() {
                rect.center_top() + Vec2::new(0.0, 8.0)
            } else {
                rect.center()
            };

            ui.painter().text(
                icon_pos,
                egui::Align2::CENTER_CENTER,
                &button.icon,
                egui::FontId::proportional(icon_size),
                theme.text_primary,
            );

            // Draw label if space permits
            if self.button_size.show_label() {
                let label_pos = rect.center_bottom() - Vec2::new(0.0, 8.0);
                ui.painter().text(
                    label_pos,
                    egui::Align2::CENTER_CENTER,
                    &button.label,
                    egui::FontId::proportional(9.0),
                    theme.text_secondary,
                );
            }
        }

        // Show tooltip on hover
        response.clone().on_hover_text(&button.tooltip);

        response.clicked()
    }

    /// Get all panels
    pub fn panels(&self) -> &[RibbonPanel] {
        &self.panels
    }

    /// Get current button size
    pub fn button_size(&self) -> ButtonSize {
        self.button_size
    }
}

impl Default for RibbonToolbar {
    fn default() -> Self {
        Self::new()
    }
}

// Add CommandExecute to UIEvent
impl UIEvent {
    pub fn command_execute(cmd: &str) -> Self {
        UIEvent::CommandExecute(cmd.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ribbon_toolbar_creation() {
        let toolbar = RibbonToolbar::new();
        assert_eq!(toolbar.panels.len(), 5);
        assert_eq!(toolbar.panels[0].title, "Draw");
        assert_eq!(toolbar.panels[1].title, "Modify");
        assert_eq!(toolbar.panels[2].title, "Annotate");
        assert_eq!(toolbar.panels[3].title, "Tools");
        assert_eq!(toolbar.panels[4].title, "View");
    }

    #[test]
    fn test_button_size_from_width() {
        assert_eq!(ButtonSize::from_width(1920.0), ButtonSize::Large);
        assert_eq!(ButtonSize::from_width(1000.0), ButtonSize::Medium);
        assert_eq!(ButtonSize::from_width(600.0), ButtonSize::Small);
    }

    #[test]
    fn test_command_to_tool() {
        assert!(matches!(RibbonToolbar::command_to_tool("L"), Some(Tool::DrawLine)));
        assert!(matches!(RibbonToolbar::command_to_tool("LINE"), Some(Tool::DrawLine)));
        assert!(matches!(RibbonToolbar::command_to_tool("C"), Some(Tool::DrawCircle)));
        assert!(matches!(RibbonToolbar::command_to_tool("M"), Some(Tool::Move)));
        assert!(matches!(RibbonToolbar::command_to_tool("E"), Some(Tool::Delete)));
        assert!(RibbonToolbar::command_to_tool("UNKNOWN").is_none());
    }

    #[test]
    fn test_active_command() {
        let mut toolbar = RibbonToolbar::new();
        assert!(toolbar.get_active_command().is_none());

        toolbar.set_active_command(Some("L"));
        assert_eq!(toolbar.get_active_command(), Some("L"));

        toolbar.set_active_command(None);
        assert!(toolbar.get_active_command().is_none());
    }
}
