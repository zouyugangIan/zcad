//! Command Line Interface - AutoCAD-style command input
//!
//! Provides command input, history, and shortcut buttons.

use crate::{theme::current_theme, UIEvent};
use egui::{Color32, Context, Key, RichText, ScrollArea, TextEdit, TopBottomPanel, Ui, Vec2};

/// Command history item type
#[derive(Debug, Clone, PartialEq)]
pub enum HistoryItemType {
    Command, // User input command
    Success, // Successful execution result
    Error,   // Error message
    Prompt,  // System prompt
}

/// A single command history entry
#[derive(Debug, Clone)]
pub struct CommandHistoryItem {
    pub text: String,
    pub item_type: HistoryItemType,
    /// Timestamp in milliseconds (platform-agnostic)
    pub timestamp_ms: f64,
}

/// Get current timestamp in milliseconds (works on both native and WASM)
fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        // Use performance.now() in WASM
        web_sys::window()
            .and_then(|w| w.performance())
            .map(|p| p.now())
            .unwrap_or(0.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as f64)
            .unwrap_or(0.0)
    }
}

impl CommandHistoryItem {
    pub fn command(text: &str) -> Self {
        Self {
            text: format!("Command: {}", text),
            item_type: HistoryItemType::Command,
            timestamp_ms: now_ms(),
        }
    }

    pub fn success(text: &str) -> Self {
        Self {
            text: text.to_string(),
            item_type: HistoryItemType::Success,
            timestamp_ms: now_ms(),
        }
    }

    pub fn error(text: &str) -> Self {
        Self {
            text: text.to_string(),
            item_type: HistoryItemType::Error,
            timestamp_ms: now_ms(),
        }
    }

    pub fn prompt(text: &str) -> Self {
        Self {
            text: text.to_string(),
            item_type: HistoryItemType::Prompt,
            timestamp_ms: now_ms(),
        }
    }

    pub fn color(&self) -> Color32 {
        let theme = current_theme();
        match self.item_type {
            HistoryItemType::Command => theme.text_secondary,
            HistoryItemType::Success => theme.success,
            HistoryItemType::Error => theme.error,
            HistoryItemType::Prompt => theme.warning,
        }
    }
}

/// Shortcut button categories
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShortcutCategory {
    Draw,
    Modify,
    View,
    Edit,
    Tool,
    Cancel,
}

impl ShortcutCategory {
    pub fn border_color(&self) -> Color32 {
        match self {
            ShortcutCategory::Draw => Color32::from_rgb(0x4f, 0xc3, 0xf7),
            ShortcutCategory::Modify => Color32::from_rgb(0xff, 0xb7, 0x4d),
            ShortcutCategory::View => Color32::from_rgb(0x81, 0xc7, 0x84),
            ShortcutCategory::Edit => Color32::from_rgb(0xba, 0x68, 0xc8),
            ShortcutCategory::Tool => Color32::from_rgb(0x90, 0xa4, 0xae),
            ShortcutCategory::Cancel => Color32::from_rgb(0xef, 0x53, 0x50),
        }
    }
}

/// Shortcut button definition
struct ShortcutButton {
    command: &'static str,
    label: &'static str,
    category: ShortcutCategory,
}

const SHORTCUT_BUTTONS: &[ShortcutButton] = &[
    ShortcutButton {
        command: "L",
        label: "L",
        category: ShortcutCategory::Draw,
    },
    ShortcutButton {
        command: "C",
        label: "C",
        category: ShortcutCategory::Draw,
    },
    ShortcutButton {
        command: "A",
        label: "A",
        category: ShortcutCategory::Draw,
    },
    ShortcutButton {
        command: "REC",
        label: "REC",
        category: ShortcutCategory::Draw,
    },
    ShortcutButton {
        command: "M",
        label: "M",
        category: ShortcutCategory::Modify,
    },
    ShortcutButton {
        command: "CO",
        label: "CO",
        category: ShortcutCategory::Modify,
    },
    ShortcutButton {
        command: "RO",
        label: "RO",
        category: ShortcutCategory::Modify,
    },
    ShortcutButton {
        command: "TR",
        label: "TR",
        category: ShortcutCategory::Modify,
    },
    ShortcutButton {
        command: "E",
        label: "E",
        category: ShortcutCategory::Modify,
    },
    ShortcutButton {
        command: "Z",
        label: "Z",
        category: ShortcutCategory::View,
    },
    ShortcutButton {
        command: "ZE",
        label: "ZE",
        category: ShortcutCategory::View,
    },
    ShortcutButton {
        command: "P",
        label: "P",
        category: ShortcutCategory::View,
    },
    ShortcutButton {
        command: "U",
        label: "U",
        category: ShortcutCategory::Edit,
    },
    ShortcutButton {
        command: "REDO",
        label: "REDO",
        category: ShortcutCategory::Edit,
    },
    ShortcutButton {
        command: "DI",
        label: "DI",
        category: ShortcutCategory::Tool,
    },
    ShortcutButton {
        command: "ESC",
        label: "ESC",
        category: ShortcutCategory::Cancel,
    },
];

/// Command line interface component
pub struct CommandLine {
    history: Vec<CommandHistoryItem>,
    command_history: Vec<String>, // Just the commands for navigation
    input_text: String,
    history_index: Option<usize>,
    max_history: usize,
    current_prompt: String,
    scroll_to_bottom: bool,
}

impl CommandLine {
    pub fn new() -> Self {
        Self {
            history: vec![CommandHistoryItem::prompt("Ready")],
            command_history: Vec::new(),
            input_text: String::new(),
            history_index: None,
            max_history: 100,
            current_prompt: "Command:".to_string(),
            scroll_to_bottom: true,
        }
    }

    /// Add a history item
    pub fn add_history(&mut self, item: CommandHistoryItem) {
        self.history.push(item);
        if self.history.len() > self.max_history * 2 {
            self.history.drain(0..self.max_history);
        }
        self.scroll_to_bottom = true;
    }

    /// Add a command to history
    pub fn add_command(&mut self, cmd: &str) {
        self.command_history.push(cmd.to_string());
        if self.command_history.len() > self.max_history {
            self.command_history.remove(0);
        }
        self.history_index = None;
    }

    /// Navigate history up
    pub fn navigate_up(&mut self) {
        if self.command_history.is_empty() {
            return;
        }

        match self.history_index {
            None => {
                self.history_index = Some(self.command_history.len() - 1);
            }
            Some(idx) if idx > 0 => {
                self.history_index = Some(idx - 1);
            }
            _ => {}
        }

        if let Some(idx) = self.history_index {
            self.input_text = self.command_history[idx].clone();
        }
    }

    /// Navigate history down
    pub fn navigate_down(&mut self) {
        if self.command_history.is_empty() {
            return;
        }

        match self.history_index {
            Some(idx) if idx < self.command_history.len() - 1 => {
                self.history_index = Some(idx + 1);
                self.input_text = self.command_history[idx + 1].clone();
            }
            Some(_) => {
                self.history_index = None;
                self.input_text.clear();
            }
            None => {}
        }
    }

    /// Clear input
    pub fn clear_input(&mut self) {
        self.input_text.clear();
        self.history_index = None;
    }

    /// Set the current prompt
    pub fn set_prompt(&mut self, prompt: &str) {
        self.current_prompt = prompt.to_string();
    }

    /// Get the current input text
    pub fn input_text(&self) -> &str {
        &self.input_text
    }

    /// Get command history for navigation
    pub fn command_history(&self) -> &[String] {
        &self.command_history
    }

    /// Get current history index
    pub fn history_index(&self) -> Option<usize> {
        self.history_index
    }

    /// Show the command line interface
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        TopBottomPanel::bottom("command_line")
            .min_height(120.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.command_background;

                ui.vertical(|ui| {
                    // Command history
                    self.show_history(ui);

                    ui.add_space(2.0);

                    // Input row
                    self.show_input(ui, ctx, events);

                    ui.add_space(2.0);

                    // Shortcut buttons
                    self.show_shortcuts(ui, events);
                });
            });
    }

    fn show_history(&mut self, ui: &mut Ui) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.style_mut().visuals.widgets.noninteractive.bg_fill = theme.command_background;

            ScrollArea::vertical()
                .max_height(80.0)
                .auto_shrink([false, false])
                .stick_to_bottom(self.scroll_to_bottom)
                .show(ui, |ui| {
                    for item in &self.history {
                        ui.label(RichText::new(&item.text).color(item.color()).monospace());
                    }
                });

            self.scroll_to_bottom = false;
        });
    }

    fn show_input(&mut self, ui: &mut Ui, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        ui.horizontal(|ui| {
            // Prompt label
            ui.label(
                RichText::new(&self.current_prompt)
                    .color(theme.command_prompt)
                    .monospace(),
            );

            // Input field
            let response = ui.add(
                TextEdit::singleline(&mut self.input_text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(ui.available_width() - 10.0)
                    .text_color(theme.text_primary),
            );

            // Handle keyboard input
            if response.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.execute_command(events);
                response.request_focus();
            }

            // Arrow key navigation
            if response.has_focus() {
                if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                    self.navigate_up();
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                    self.navigate_down();
                }
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.clear_input();
                    events.push(UIEvent::CommandCancel);
                }
            }

            // Auto-focus on startup - request focus if nothing else has it
            if !ctx.memory(|m| m.has_focus(response.id)) && !response.has_focus() {
                // Only request focus if this is the first frame
                if self.history.len() <= 1 {
                    response.request_focus();
                }
            }
        });
    }

    fn show_shortcuts(&mut self, ui: &mut Ui, events: &mut Vec<UIEvent>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;

            for button in SHORTCUT_BUTTONS {
                let response = ui.add(
                    egui::Button::new(RichText::new(button.label).monospace().size(11.0))
                        .min_size(Vec2::new(32.0, 24.0))
                        .stroke(egui::Stroke::new(2.0, button.category.border_color())),
                );

                if response.clicked() {
                    if button.command == "ESC" {
                        self.clear_input();
                        events.push(UIEvent::CommandCancel);
                    } else {
                        self.input_text = button.command.to_string();
                        self.execute_command(events);
                    }
                }
            }
        });
    }

    fn execute_command(&mut self, events: &mut Vec<UIEvent>) {
        let cmd = self.input_text.trim().to_uppercase();
        if cmd.is_empty() {
            return;
        }

        // Add to history
        self.add_history(CommandHistoryItem::command(&cmd));
        self.add_command(&cmd);

        // Emit event
        events.push(UIEvent::CommandExecute(cmd.clone()));

        // Clear input
        self.clear_input();
    }

    /// Record command result
    pub fn record_result(&mut self, success: bool, message: &str) {
        if success {
            self.add_history(CommandHistoryItem::success(message));
        } else {
            self.add_history(CommandHistoryItem::error(message));
        }
    }
}

impl Default for CommandLine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_line_creation() {
        let cmd_line = CommandLine::new();
        assert_eq!(cmd_line.history.len(), 1);
        assert!(cmd_line.input_text.is_empty());
        assert!(cmd_line.command_history.is_empty());
    }

    #[test]
    fn test_add_command() {
        let mut cmd_line = CommandLine::new();
        cmd_line.add_command("LINE");
        cmd_line.add_command("CIRCLE");

        assert_eq!(cmd_line.command_history.len(), 2);
        assert_eq!(cmd_line.command_history[0], "LINE");
        assert_eq!(cmd_line.command_history[1], "CIRCLE");
    }

    #[test]
    fn test_history_navigation() {
        let mut cmd_line = CommandLine::new();
        cmd_line.add_command("LINE");
        cmd_line.add_command("CIRCLE");
        cmd_line.add_command("ARC");

        // Navigate up
        cmd_line.navigate_up();
        assert_eq!(cmd_line.input_text, "ARC");
        assert_eq!(cmd_line.history_index, Some(2));

        cmd_line.navigate_up();
        assert_eq!(cmd_line.input_text, "CIRCLE");
        assert_eq!(cmd_line.history_index, Some(1));

        cmd_line.navigate_up();
        assert_eq!(cmd_line.input_text, "LINE");
        assert_eq!(cmd_line.history_index, Some(0));

        // Navigate down
        cmd_line.navigate_down();
        assert_eq!(cmd_line.input_text, "CIRCLE");
        assert_eq!(cmd_line.history_index, Some(1));

        cmd_line.navigate_down();
        assert_eq!(cmd_line.input_text, "ARC");
        assert_eq!(cmd_line.history_index, Some(2));

        cmd_line.navigate_down();
        assert!(cmd_line.input_text.is_empty());
        assert!(cmd_line.history_index.is_none());
    }

    #[test]
    fn test_clear_input() {
        let mut cmd_line = CommandLine::new();
        cmd_line.input_text = "TEST".to_string();
        cmd_line.history_index = Some(0);

        cmd_line.clear_input();

        assert!(cmd_line.input_text.is_empty());
        assert!(cmd_line.history_index.is_none());
    }

    #[test]
    fn test_history_item_colors() {
        let success = CommandHistoryItem::success("OK");
        let error = CommandHistoryItem::error("Failed");
        let prompt = CommandHistoryItem::prompt("Ready");
        let command = CommandHistoryItem::command("LINE");

        // Just verify they don't panic
        let _ = success.color();
        let _ = error.color();
        let _ = prompt.color();
        let _ = command.color();
    }
}
