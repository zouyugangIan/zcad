//! Quick Access Toolbar - Top toolbar with common actions
//!
//! Provides quick access to frequently used commands like New, Open, Save, Undo, Redo.

use crate::{UIEvent, theme::current_theme};
use egui::{Context, CornerRadius, FontId, Sense, Stroke, StrokeKind, TopBottomPanel, Ui, Vec2};

/// Quick access button definition
struct QuickButton {
    command: &'static str,
    icon: &'static str,
    tooltip: &'static str,
}

const QUICK_BUTTONS: &[QuickButton] = &[
    QuickButton {
        command: "NEW",
        icon: "+",
        tooltip: "新建 (Ctrl+N)",
    },
    QuickButton {
        command: "OPEN",
        icon: "O",
        tooltip: "打开 (Ctrl+O)",
    },
    QuickButton {
        command: "SAVE",
        icon: "S",
        tooltip: "保存 (Ctrl+S)",
    },
    QuickButton {
        command: "SEP",
        icon: "",
        tooltip: "",
    }, // Separator
    QuickButton {
        command: "UNDO",
        icon: "<",
        tooltip: "撤销 (Ctrl+Z)",
    },
    QuickButton {
        command: "REDO",
        icon: ">",
        tooltip: "重做 (Ctrl+Y)",
    },
];

/// Quick Access Toolbar component
pub struct QuickAccessToolbar {
    visible: bool,
}

impl QuickAccessToolbar {
    pub fn new() -> Self {
        Self { visible: true }
    }

    /// Show the quick access toolbar
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        if !self.visible {
            return;
        }

        let theme = current_theme();

        TopBottomPanel::top("quick_access_toolbar")
            .min_height(28.0)
            .max_height(28.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_header;

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    // App icon/logo
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("⬡").size(18.0).color(theme.accent));
                    ui.add_space(8.0);

                    // Quick access buttons
                    for button in QUICK_BUTTONS {
                        if button.command == "SEP" {
                            self.show_separator(ui);
                        } else if self.show_button(ui, button) {
                            self.emit_event(button.command, events);
                        }
                    }

                    // Spacer
                    ui.add_space(ui.available_width() - 200.0);

                    // App title
                    ui.label(
                        egui::RichText::new("Hy-CAD")
                            .size(13.0)
                            .color(theme.text_primary),
                    );
                });
            });
    }

    fn show_button(&self, ui: &mut Ui, button: &QuickButton) -> bool {
        let theme = current_theme();
        let size = Vec2::new(24.0, 22.0);

        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        if ui.is_rect_visible(rect) {
            // Background on hover
            if response.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(3), theme.button_hover);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(3),
                    Stroke::new(1.0, theme.accent),
                    StrokeKind::Outside,
                );
            }

            // Icon
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                button.icon,
                FontId::proportional(14.0),
                theme.text_primary,
            );
        }

        response.on_hover_text(button.tooltip).clicked()
    }

    fn show_separator(&self, ui: &mut Ui) {
        let theme = current_theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 18.0), Sense::hover());

        if ui.is_rect_visible(rect) {
            ui.painter().vline(
                rect.center().x,
                rect.y_range(),
                Stroke::new(1.0, theme.border),
            );
        }
    }

    fn emit_event(&self, command: &str, events: &mut Vec<UIEvent>) {
        match command {
            "NEW" => events.push(UIEvent::FileNew),
            "OPEN" => events.push(UIEvent::FileOpenDialog),
            "SAVE" => events.push(UIEvent::FileSaveDialog),
            "UNDO" => events.push(UIEvent::UndoRequested),
            "REDO" => events.push(UIEvent::RedoRequested),
            _ => {}
        }
    }

    /// Toggle visibility
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    /// Set visibility
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}

impl Default for QuickAccessToolbar {
    fn default() -> Self {
        Self::new()
    }
}
