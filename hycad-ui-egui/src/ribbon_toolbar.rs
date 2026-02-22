//! Ribbon Toolbar - Professional CAD Ribbon Interface
//!
//! Provides a professional ribbon toolbar with multiple tabs,
//! large/small icon buttons, and panel organization similar to ZWCAD/AutoCAD.

use crate::{Tool, UIEvent, theme::current_theme};
use egui::{
    Context, CornerRadius, FontId, Pos2, RichText, Sense, Stroke, StrokeKind, TopBottomPanel, Ui,
    Vec2,
};

/// Ribbon tab identifiers
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum RibbonTab {
    #[default]
    Home,
    Draw,
    Modify,
    Annotate,
    Tools,
    View,
}

impl RibbonTab {
    pub fn label(&self) -> &'static str {
        match self {
            RibbonTab::Home => "首页",
            RibbonTab::Draw => "绘图",
            RibbonTab::Modify => "修改",
            RibbonTab::Annotate => "标注",
            RibbonTab::Tools => "工具",
            RibbonTab::View => "视图",
        }
    }

    pub fn all() -> &'static [RibbonTab] {
        &[
            RibbonTab::Home,
            RibbonTab::Draw,
            RibbonTab::Modify,
            RibbonTab::Annotate,
            RibbonTab::Tools,
            RibbonTab::View,
        ]
    }
}

/// Button size variants
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ButtonSize {
    Large,  // 48x48 with label below
    Medium, // 36x36 with label below
    Small,  // 24x24 inline with label
}

impl ButtonSize {
    pub fn dimensions(self) -> Vec2 {
        match self {
            ButtonSize::Large => Vec2::new(52.0, 64.0),
            ButtonSize::Medium => Vec2::new(44.0, 56.0),
            ButtonSize::Small => Vec2::new(38.0, 48.0),
        }
    }

    pub fn from_width(width: f32) -> Self {
        if width >= 1400.0 {
            ButtonSize::Large
        } else if width >= 800.0 {
            ButtonSize::Medium
        } else {
            ButtonSize::Small
        }
    }
}

/// A ribbon button definition
#[derive(Debug, Clone)]
pub struct RibbonButton {
    pub command: String,
    pub label: String,
    pub icon: String,
    pub tooltip: String,
    pub size: ButtonSize,
}

impl RibbonButton {
    pub fn large(command: &str, label: &str, icon: &str, tooltip: &str) -> Self {
        Self {
            command: command.to_string(),
            label: label.to_string(),
            icon: icon.to_string(),
            tooltip: format!("{}\n命令: {}", tooltip, command),
            size: ButtonSize::Large,
        }
    }

    pub fn small(command: &str, label: &str, icon: &str, tooltip: &str) -> Self {
        Self {
            command: command.to_string(),
            label: label.to_string(),
            icon: icon.to_string(),
            tooltip: format!("{}\n命令: {}", tooltip, command),
            size: ButtonSize::Small,
        }
    }
}

/// A panel within a ribbon tab
#[derive(Debug, Clone)]
pub struct RibbonPanel {
    pub title: String,
    pub buttons: Vec<RibbonButton>,
}

impl RibbonPanel {
    #[allow(dead_code)]
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            buttons: Vec::new(),
        }
    }

    pub fn with_buttons(title: &str, buttons: Vec<RibbonButton>) -> Self {
        Self {
            title: title.to_string(),
            buttons,
        }
    }
}

/// The main ribbon toolbar component
pub struct RibbonToolbar {
    current_tab: RibbonTab,
    home_panels: Vec<RibbonPanel>,
    draw_panels: Vec<RibbonPanel>,
    modify_panels: Vec<RibbonPanel>,
    annotate_panels: Vec<RibbonPanel>,
    tools_panels: Vec<RibbonPanel>,
    view_panels: Vec<RibbonPanel>,
    active_command: Option<String>,
}

impl RibbonToolbar {
    pub fn new() -> Self {
        let mut toolbar = Self {
            current_tab: RibbonTab::Home,
            home_panels: Vec::new(),
            draw_panels: Vec::new(),
            modify_panels: Vec::new(),
            annotate_panels: Vec::new(),
            tools_panels: Vec::new(),
            view_panels: Vec::new(),
            active_command: None,
        };
        toolbar.init_all_panels();
        toolbar
    }

    fn init_all_panels(&mut self) {
        self.init_home_panels();
        self.init_draw_panels();
        self.init_modify_panels();
        self.init_annotate_panels();
        self.init_tools_panels();
        self.init_view_panels();
    }

    fn init_home_panels(&mut self) {
        // File panel - using document-like symbols
        let file_panel = RibbonPanel::with_buttons(
            "File",
            vec![
                RibbonButton::large("NEW", "New", "□", "New Drawing (Ctrl+N)"),
                RibbonButton::large("OPEN", "Open", "▤", "Open File (Ctrl+O)"),
                RibbonButton::large("SAVE", "Save", "▼", "Save File (Ctrl+S)"),
            ],
        );

        // Draw quick access - geometric shapes
        let draw_panel = RibbonPanel::with_buttons(
            "Draw",
            vec![
                RibbonButton::large("L", "Line", "╱", "Draw Line (L)"),
                RibbonButton::large("C", "Circle", "◯", "Draw Circle (C)"),
                RibbonButton::large("A", "Arc", "◠", "Draw Arc (A)"),
                RibbonButton::small("PL", "Polyline", "⌇", "Draw Polyline (PL)"),
                RibbonButton::small("REC", "Rectangle", "▭", "Draw Rectangle (REC)"),
                RibbonButton::small("POL", "Polygon", "⬡", "Draw Polygon (POL)"),
            ],
        );

        // Modify quick access - action symbols
        let modify_panel = RibbonPanel::with_buttons(
            "Modify",
            vec![
                RibbonButton::large("M", "Move", "↔", "Move Object (M)"),
                RibbonButton::large("CO", "Copy", "⧉", "Copy Object (CO)"),
                RibbonButton::large("E", "Erase", "✕", "Erase Object (E)"),
                RibbonButton::small("RO", "Rotate", "↻", "Rotate Object (RO)"),
                RibbonButton::small("SC", "Scale", "⤡", "Scale Object (SC)"),
                RibbonButton::small("MI", "Mirror", "⧏⧐", "Mirror Object (MI)"),
            ],
        );

        // Annotation quick access
        let annotate_panel = RibbonPanel::with_buttons(
            "Annotate",
            vec![
                RibbonButton::large("DLI", "Linear", "↤↦", "Linear Dimension (DLI)"),
                RibbonButton::large("T", "Text", "A", "Single Line Text (T)"),
                RibbonButton::small("DRA", "Radius", "R", "Radius Dimension (DRA)"),
                RibbonButton::small("DAN", "Angle", "∠", "Angle Dimension (DAN)"),
            ],
        );

        self.home_panels = vec![file_panel, draw_panel, modify_panel, annotate_panel];
    }

    fn init_draw_panels(&mut self) {
        // Lines panel - line-like symbols
        let lines_panel = RibbonPanel::with_buttons(
            "Lines",
            vec![
                RibbonButton::large("L", "Line", "╱", "Draw Line"),
                RibbonButton::large("PL", "Polyline", "⌇", "Draw Polyline"),
                RibbonButton::large("SPL", "Spline", "∿", "Draw Spline"),
                RibbonButton::small("XLINE", "XLine", "┼", "Draw Construction Line"),
                RibbonButton::small("RAY", "Ray", "→", "Draw Ray"),
            ],
        );

        // Curves panel - curve symbols
        let curves_panel = RibbonPanel::with_buttons(
            "Curves",
            vec![
                RibbonButton::large("C", "Circle", "◯", "Draw Circle"),
                RibbonButton::large("A", "Arc", "◠", "Draw Arc"),
                RibbonButton::large("EL", "Ellipse", "⬮", "Draw Ellipse"),
                RibbonButton::small("ELLIPSE", "Ell Arc", "◝", "Draw Ellipse Arc"),
            ],
        );

        // Shapes panel - geometric symbols
        let shapes_panel = RibbonPanel::with_buttons(
            "Shapes",
            vec![
                RibbonButton::large("REC", "Rect", "▭", "Draw Rectangle"),
                RibbonButton::large("POL", "Polygon", "⬡", "Draw Polygon"),
                RibbonButton::small("H", "Hatch", "▦", "Create Hatch"),
                RibbonButton::small("GRADIENT", "Gradient", "▩", "Create Gradient"),
                RibbonButton::small("BOUNDARY", "Boundary", "◻", "Create Boundary"),
            ],
        );

        // Points panel
        let points_panel = RibbonPanel::with_buttons(
            "Points",
            vec![
                RibbonButton::large("PO", "Point", "●", "Draw Point"),
                RibbonButton::small("DIVIDE", "Divide", "┆", "Divide"),
                RibbonButton::small("MEASURE", "Measure", "┈", "Measure"),
            ],
        );

        self.draw_panels = vec![lines_panel, curves_panel, shapes_panel, points_panel];
    }

    fn init_modify_panels(&mut self) {
        // Move panel
        let move_panel = RibbonPanel::with_buttons(
            "Move",
            vec![
                RibbonButton::large("M", "Move", "M", "Move Object"),
                RibbonButton::large("CO", "Copy", "C", "Copy Object"),
                RibbonButton::large("RO", "Rotate", "@", "Rotate Object"),
                RibbonButton::small("SC", "Scale", "%", "Scale Object"),
                RibbonButton::small("STRETCH", "Stretch", "<>", "Stretch Object"),
            ],
        );

        // Edit panel
        let edit_panel = RibbonPanel::with_buttons(
            "Edit",
            vec![
                RibbonButton::large("TR", "Trim", "T", "Trim Object"),
                RibbonButton::large("EX", "Extend", "E", "Extend Object"),
                RibbonButton::large("O", "Offset", "//", "Offset Object"),
                RibbonButton::small("BR", "Break", "x", "Break Object"),
                RibbonButton::small("J", "Join", "+", "Join Object"),
            ],
        );

        // Corner panel
        let corner_panel = RibbonPanel::with_buttons(
            "Corner",
            vec![
                RibbonButton::large("F", "Fillet", "F", "Create Fillet"),
                RibbonButton::large("CHA", "Chamfer", "\\", "Create Chamfer"),
            ],
        );

        // Array panel
        let array_panel = RibbonPanel::with_buttons(
            "Array",
            vec![
                RibbonButton::large("AR", "Array", "##", "Create Array"),
                RibbonButton::large("MI", "Mirror", "][", "Mirror Object"),
            ],
        );

        // Delete panel
        let delete_panel = RibbonPanel::with_buttons(
            "Delete",
            vec![
                RibbonButton::large("E", "Erase", "X", "Erase Object"),
                RibbonButton::small("OOPS", "Oops", "<", "Undo Erase"),
                RibbonButton::small("PURGE", "Purge", "-", "Purge Drawing"),
            ],
        );

        self.modify_panels = vec![
            move_panel,
            edit_panel,
            corner_panel,
            array_panel,
            delete_panel,
        ];
    }

    fn init_annotate_panels(&mut self) {
        // Dimension panel
        let dim_panel = RibbonPanel::with_buttons(
            "Dimension",
            vec![
                RibbonButton::large("DLI", "Linear", "<->", "Linear Dimension"),
                RibbonButton::large("DAL", "Aligned", "/\\", "Aligned Dimension"),
                RibbonButton::large("DAN", "Angular", "L", "Angular Dimension"),
                RibbonButton::small("DRA", "Radius", "R", "Radius Dimension"),
                RibbonButton::small("DDI", "Diameter", "D", "Diameter Dimension"),
                RibbonButton::small("DAR", "Arc Len", "()", "Arc Length"),
            ],
        );

        // Text panel
        let text_panel = RibbonPanel::with_buttons(
            "Text",
            vec![
                RibbonButton::large("T", "Text", "A", "Single Line Text"),
                RibbonButton::large("MT", "MText", "=", "Multi-Line Text"),
                RibbonButton::small("ED", "Edit", "E", "Edit Text"),
            ],
        );

        // Leader panel
        let leader_panel = RibbonPanel::with_buttons(
            "Leader",
            vec![
                RibbonButton::large("LE", "Leader", "->", "Create Leader"),
                RibbonButton::large("MLEADER", "MLeader", "=>", "Multi-Leader"),
            ],
        );

        // Table panel
        let table_panel = RibbonPanel::with_buttons(
            "Table",
            vec![RibbonButton::large("TABLE", "Table", "#", "Insert Table")],
        );

        self.annotate_panels = vec![dim_panel, text_panel, leader_panel, table_panel];
    }

    fn init_tools_panels(&mut self) {
        // Measure panel
        let measure_panel = RibbonPanel::with_buttons(
            "Measure",
            vec![
                RibbonButton::large("DI", "Distance", "|<>|", "Measure Distance"),
                RibbonButton::large("AREA", "Area", "[]", "Measure Area"),
                RibbonButton::small("ID", "Point", "?", "Get Point"),
                RibbonButton::small("LIST", "List", "i", "List Properties"),
            ],
        );

        // Properties panel
        let prop_panel = RibbonPanel::with_buttons(
            "Properties",
            vec![
                RibbonButton::large("MATCHPROP", "Match", "P", "Match Properties"),
                RibbonButton::large("CHPROP", "Change", "*", "Change Properties"),
            ],
        );

        // Order panel
        let order_panel = RibbonPanel::with_buttons(
            "Order",
            vec![
                RibbonButton::small("DRAWORDER", "Front", "^", "Bring to Front"),
                RibbonButton::small("DRAWORDER", "Back", "v", "Send to Back"),
            ],
        );

        self.tools_panels = vec![measure_panel, prop_panel, order_panel];
    }

    fn init_view_panels(&mut self) {
        // Navigate panel
        let nav_panel = RibbonPanel::with_buttons(
            "Navigate",
            vec![
                RibbonButton::large("P", "Pan", "H", "Pan View"),
                RibbonButton::large("Z", "Zoom", "Z", "Zoom View"),
                RibbonButton::small("ORBIT", "Orbit", "@", "3D Orbit"),
            ],
        );

        // Zoom panel
        let zoom_panel = RibbonPanel::with_buttons(
            "Zoom",
            vec![
                RibbonButton::large("ZE", "Extents", "[E]", "Zoom Extents"),
                RibbonButton::large("ZW", "Window", "[W]", "Zoom Window"),
                RibbonButton::small("ZA", "All", "A", "Zoom All"),
                RibbonButton::small("ZP", "Previous", "<", "Previous View"),
            ],
        );

        // Regen panel
        let regen_panel = RibbonPanel::with_buttons(
            "Regen",
            vec![
                RibbonButton::large("RE", "Regen", "R", "Regenerate"),
                RibbonButton::small("REDRAW", "Redraw", "r", "Redraw Screen"),
            ],
        );

        // Views panel
        let views_panel = RibbonPanel::with_buttons(
            "Views",
            vec![
                RibbonButton::small("VPORTS", "Viewports", "V", "Manage Viewports"),
                RibbonButton::small("VIEW", "Named", "N", "Named Views"),
            ],
        );

        self.view_panels = vec![nav_panel, zoom_panel, regen_panel, views_panel];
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

    /// Get panels for current tab
    fn current_panels(&self) -> &[RibbonPanel] {
        match self.current_tab {
            RibbonTab::Home => &self.home_panels,
            RibbonTab::Draw => &self.draw_panels,
            RibbonTab::Modify => &self.modify_panels,
            RibbonTab::Annotate => &self.annotate_panels,
            RibbonTab::Tools => &self.tools_panels,
            RibbonTab::View => &self.view_panels,
        }
    }

    /// Show the ribbon toolbar
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        TopBottomPanel::top("ribbon_toolbar")
            .min_height(120.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.ribbon_background;

                ui.vertical(|ui| {
                    // Tab bar
                    self.show_tab_bar(ui);

                    ui.add_space(4.0);

                    // Separator line under tabs
                    ui.separator();

                    ui.add_space(4.0);

                    // Panel content
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        for panel in self.current_panels() {
                            self.show_panel(ui, panel, events);
                        }
                    });
                });
            });
    }

    fn show_tab_bar(&mut self, ui: &mut Ui) {
        let theme = current_theme();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;

            for tab in RibbonTab::all() {
                let is_active = self.current_tab == *tab;

                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(72.0, 28.0), Sense::click());

                if ui.is_rect_visible(rect) {
                    // Background
                    let bg_color = if is_active {
                        theme.ribbon_panel
                    } else if response.hovered() {
                        theme.ribbon_button_hover
                    } else {
                        theme.ribbon_background
                    };

                    let rounding = if is_active {
                        CornerRadius {
                            nw: 4,
                            ne: 4,
                            sw: 0,
                            se: 0,
                        }
                    } else {
                        CornerRadius::ZERO
                    };

                    ui.painter().rect_filled(rect, rounding, bg_color);

                    // Active tab bottom line
                    if is_active {
                        ui.painter().line_segment(
                            [rect.left_bottom(), rect.right_bottom()],
                            Stroke::new(2.0, theme.accent),
                        );
                    }

                    // Tab label
                    let text_color = if is_active {
                        theme.accent
                    } else {
                        theme.text_primary
                    };
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tab.label(),
                        FontId::proportional(14.0),
                        text_color,
                    );
                }

                if response.clicked() {
                    self.current_tab = *tab;
                }
            }
        });
    }

    fn show_panel(&self, ui: &mut Ui, panel: &RibbonPanel, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.style_mut().visuals.widgets.noninteractive.bg_fill = theme.ribbon_panel;

            ui.vertical(|ui| {
                // Button area - use horizontal layout with wrapping for small buttons
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Separate large and small buttons
                    let (large_buttons, small_buttons): (Vec<_>, Vec<_>) = panel
                        .buttons
                        .iter()
                        .partition(|b| matches!(b.size, ButtonSize::Large));

                    // Show large buttons first
                    for button in large_buttons {
                        if self.show_large_button(ui, button) {
                            self.emit_button_event(button, events);
                        }
                    }

                    // Show small buttons in a grid (2 per column)
                    if !small_buttons.is_empty() {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for chunk in small_buttons.chunks(3) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 1.0;
                                    for button in chunk {
                                        if self.show_small_button(ui, button) {
                                            self.emit_button_event(button, events);
                                        }
                                    }
                                });
                            }
                        });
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

        // Panel separator
        let rect = ui.available_rect_before_wrap();
        ui.painter()
            .vline(rect.left(), rect.y_range(), Stroke::new(1.0, theme.border));
    }

    fn show_large_button(&self, ui: &mut Ui, button: &RibbonButton) -> bool {
        let theme = current_theme();
        let size = Vec2::new(56.0, 68.0);
        let is_active = self
            .active_command
            .as_ref()
            .map(|c| c == &button.command)
            .unwrap_or(false);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            // Background
            let bg_color = if is_active {
                theme.ribbon_button_active
            } else if response.hovered() {
                theme.ribbon_button_hover
            } else {
                theme.ribbon_button
            };

            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), bg_color);

            // Border on hover
            if response.hovered() || is_active {
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0, theme.accent),
                    StrokeKind::Outside,
                );
            }

            // Icon
            let icon_pos = Pos2::new(rect.center().x, rect.top() + 24.0);
            ui.painter().text(
                icon_pos,
                egui::Align2::CENTER_CENTER,
                &button.icon,
                FontId::proportional(24.0),
                theme.text_primary,
            );

            // Label
            let label_pos = Pos2::new(rect.center().x, rect.bottom() - 12.0);
            ui.painter().text(
                label_pos,
                egui::Align2::CENTER_CENTER,
                &button.label,
                FontId::proportional(10.0),
                theme.text_secondary,
            );
        }

        response.on_hover_text(&button.tooltip).clicked()
    }

    fn show_small_button(&self, ui: &mut Ui, button: &RibbonButton) -> bool {
        let theme = current_theme();
        let size = Vec2::new(80.0, 22.0);
        let is_active = self
            .active_command
            .as_ref()
            .map(|c| c == &button.command)
            .unwrap_or(false);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            // Background on hover
            if response.hovered() || is_active {
                let bg_color = if is_active {
                    theme.ribbon_button_active
                } else {
                    theme.ribbon_button_hover
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(2), bg_color);
            }

            // Icon
            let icon_pos = Pos2::new(rect.left() + 10.0, rect.center().y);
            ui.painter().text(
                icon_pos,
                egui::Align2::CENTER_CENTER,
                &button.icon,
                FontId::proportional(12.0),
                theme.text_primary,
            );

            // Label
            let label_pos = Pos2::new(rect.left() + 24.0, rect.center().y);
            ui.painter().text(
                label_pos,
                egui::Align2::LEFT_CENTER,
                &button.label,
                FontId::proportional(10.0),
                theme.text_secondary,
            );
        }

        response.on_hover_text(&button.tooltip).clicked()
    }

    fn emit_button_event(&self, button: &RibbonButton, events: &mut Vec<UIEvent>) {
        match button.command.as_str() {
            "NEW" => events.push(UIEvent::FileNew),
            "OPEN" => events.push(UIEvent::FileOpenDialog),
            "SAVE" => events.push(UIEvent::FileSaveDialog),
            "SAVEAS" => events.push(UIEvent::FileSaveAsDialog),
            _ => {
                events.push(UIEvent::CommandExecute(button.command.clone()));
                if let Some(tool) = Self::command_to_tool(&button.command) {
                    events.push(UIEvent::ToolSelected(tool));
                }
            }
        }
    }
}

impl Default for RibbonToolbar {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ribbon_toolbar_creation() {
        let toolbar = RibbonToolbar::new();
        assert_eq!(toolbar.current_tab, RibbonTab::Home);
        assert!(!toolbar.home_panels.is_empty());
        assert!(!toolbar.draw_panels.is_empty());
    }

    #[test]
    fn test_tab_switching() {
        let toolbar = RibbonToolbar::new();
        assert_eq!(toolbar.current_tab, RibbonTab::Home);
        assert_eq!(RibbonTab::Home.label(), "首页");
        assert_eq!(RibbonTab::Draw.label(), "绘图");
    }

    #[test]
    fn test_command_to_tool() {
        assert!(matches!(
            RibbonToolbar::command_to_tool("L"),
            Some(Tool::DrawLine)
        ));
        assert!(matches!(
            RibbonToolbar::command_to_tool("C"),
            Some(Tool::DrawCircle)
        ));
        assert!(RibbonToolbar::command_to_tool("UNKNOWN").is_none());
    }
}
