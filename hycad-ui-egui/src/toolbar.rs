use crate::{UIEvent, Tool};
use egui::{Context, TopBottomPanel, Button, Vec2};

pub struct Toolbar {
    selected_tool: Tool,
}

impl Toolbar {
    pub fn new() -> Self {
        Self {
            selected_tool: Tool::Select,
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                
                // Selection tools
                ui.group(|ui| {
                    if self.tool_button(ui, "Select", Tool::Select, "🔍") {
                        self.selected_tool = Tool::Select;
                        events.push(UIEvent::ToolSelected(Tool::Select));
                    }
                });

                ui.separator();

                // Drawing tools
                ui.group(|ui| {
                    if self.tool_button(ui, "Line", Tool::DrawLine, "📏") {
                        self.selected_tool = Tool::DrawLine;
                        events.push(UIEvent::ToolSelected(Tool::DrawLine));
                    }
                    
                    if self.tool_button(ui, "Circle", Tool::DrawCircle, "⭕") {
                        self.selected_tool = Tool::DrawCircle;
                        events.push(UIEvent::ToolSelected(Tool::DrawCircle));
                    }
                });

                ui.separator();

                // Edit tools
                ui.group(|ui| {
                    if self.tool_button(ui, "Move", Tool::Move, "↔") {
                        self.selected_tool = Tool::Move;
                        events.push(UIEvent::ToolSelected(Tool::Move));
                    }
                    
                    if self.tool_button(ui, "Delete", Tool::Delete, "🗑") {
                        self.selected_tool = Tool::Delete;
                        events.push(UIEvent::ToolSelected(Tool::Delete));
                    }
                });

                ui.separator();

                // View controls
                ui.group(|ui| {
                    if ui.button("Zoom Fit").clicked() {
                        events.push(UIEvent::ViewportReset);
                    }
                    
                    if ui.button("Zoom In").clicked() {
                        events.push(UIEvent::ViewportZoom(1.2));
                    }
                    
                    if ui.button("Zoom Out").clicked() {
                        events.push(UIEvent::ViewportZoom(0.8));
                    }
                });
            });
        });
    }

    fn tool_button(&self, ui: &mut egui::Ui, label: &str, tool: Tool, icon: &str) -> bool {
        let is_selected = matches!(
            (&self.selected_tool, &tool),
            (Tool::Select, Tool::Select) |
            (Tool::DrawLine, Tool::DrawLine) |
            (Tool::DrawCircle, Tool::DrawCircle) |
            (Tool::Move, Tool::Move) |
            (Tool::Delete, Tool::Delete)
        );

        let button = Button::new(format!("{} {}", icon, label))
            .min_size(Vec2::new(60.0, 30.0))
            .selected(is_selected);

        ui.add(button).clicked()
    }
}