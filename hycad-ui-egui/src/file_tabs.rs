//! File Tabs - Multi-document interface for CAD files
//!
//! Provides a tab bar for managing multiple open files, similar to modern CAD applications.

use crate::{theme::current_theme, UIEvent};
use egui::{Context, RichText, TopBottomPanel, Ui};

/// Information about an open file
#[derive(Debug, Clone)]
pub struct FileTab {
    /// Unique identifier for the tab
    pub id: u32,
    /// Display name (filename without path)
    pub name: String,
    /// Full file path (None for new unsaved files)
    pub path: Option<String>,
    /// Whether the file has unsaved changes
    pub modified: bool,
    /// Tooltip text
    pub tooltip: String,
}

impl FileTab {
    /// Create a new tab for a file
    pub fn new(id: u32, name: String, path: Option<String>) -> Self {
        let tooltip = path.clone().unwrap_or_else(|| name.clone());
        Self {
            id,
            name,
            path,
            modified: false,
            tooltip,
        }
    }

    /// Create a tab for a new untitled file
    pub fn new_untitled(id: u32) -> Self {
        Self::new(id, format!("Drawing{}", id), None)
    }
}

/// File tabs component
pub struct FileTabs {
    tabs: Vec<FileTab>,
    active_tab: Option<u32>,
    next_id: u32,
}

impl Default for FileTabs {
    fn default() -> Self {
        Self::new()
    }
}

impl FileTabs {
    pub fn new() -> Self {
        // Start with one untitled document
        let initial_tab = FileTab::new_untitled(1);
        Self {
            tabs: vec![initial_tab],
            active_tab: Some(1),
            next_id: 2,
        }
    }

    /// Open a new file and create a tab for it
    pub fn open_file(&mut self, name: String, path: String) -> u32 {
        // Check if file is already open
        for tab in &self.tabs {
            if tab.path.as_ref() == Some(&path) {
                self.active_tab = Some(tab.id);
                return tab.id;
            }
        }

        // Create new tab
        let id = self.next_id;
        self.next_id += 1;
        let tab = FileTab::new(id, name, Some(path));
        self.tabs.push(tab);
        self.active_tab = Some(id);
        id
    }

    /// Create a new untitled document
    pub fn new_file(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let tab = FileTab::new_untitled(id);
        self.tabs.push(tab);
        self.active_tab = Some(id);
        id
    }

    /// Close a tab by ID
    pub fn close_tab(&mut self, id: u32) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(pos);

            // Update active tab if needed
            if self.active_tab == Some(id) {
                self.active_tab = if pos > 0 {
                    self.tabs.get(pos - 1).map(|t| t.id)
                } else {
                    self.tabs.first().map(|t| t.id)
                };
            }
            true
        } else {
            false
        }
    }

    /// Close all tabs except the specified one.
    /// Returns ids of tabs that were closed.
    pub fn close_others(&mut self, keep_id: u32) -> Vec<u32> {
        if self.tabs.len() <= 1 {
            return Vec::new();
        }

        let closed_ids: Vec<u32> = self
            .tabs
            .iter()
            .filter(|tab| tab.id != keep_id)
            .map(|tab| tab.id)
            .collect();

        self.tabs.retain(|tab| tab.id == keep_id);
        self.active_tab = self.tabs.first().map(|tab| tab.id);
        closed_ids
    }

    /// Set the active tab
    pub fn set_active(&mut self, id: u32) {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_tab = Some(id);
        }
    }

    /// Get the active tab
    pub fn get_active(&self) -> Option<&FileTab> {
        self.active_tab
            .and_then(|id| self.tabs.iter().find(|t| t.id == id))
    }

    /// Get the active tab mutably
    pub fn get_active_mut(&mut self) -> Option<&mut FileTab> {
        let active_id = self.active_tab?;
        self.tabs.iter_mut().find(|t| t.id == active_id)
    }

    /// Mark a tab as modified
    pub fn set_modified(&mut self, id: u32, modified: bool) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.modified = modified;
        }
    }

    /// Get all tabs
    pub fn tabs(&self) -> &[FileTab] {
        &self.tabs
    }

    /// Check if any tab has unsaved changes
    pub fn has_unsaved_changes(&self) -> bool {
        self.tabs.iter().any(|t| t.modified)
    }

    /// Show the tabs UI
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        TopBottomPanel::top("file_tabs")
            .resizable(false)
            .show_separator_line(true)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_background;
                ui.horizontal(|ui| {
                    ui.add_space(4.0);

                    // Tab buttons
                    let mut tab_to_close: Option<u32> = None;
                    let mut tab_to_activate: Option<u32> = None;
                    let mut tab_to_close_others: Option<u32> = None;

                    for tab in &self.tabs {
                        let is_active = self.active_tab == Some(tab.id);
                        let response = self.show_tab_button(ui, tab, is_active);

                        if response.clicked() {
                            tab_to_activate = Some(tab.id);
                        }

                        // Right-click context menu
                        response.context_menu(|ui| {
                            if ui.button("Close").clicked() {
                                tab_to_close = Some(tab.id);
                                ui.close();
                            }
                            if ui.button("Close Others").clicked() {
                                tab_to_close_others = Some(tab.id);
                                ui.close();
                            }
                        });
                    }

                    // Handle tab interactions
                    if let Some(id) = tab_to_activate {
                        self.active_tab = Some(id);
                        events.push(UIEvent::CommandExecute(format!("TAB_SWITCH:{}", id)));
                    }
                    if let Some(id) = tab_to_close {
                        if self.tabs.len() > 1 {
                            self.close_tab(id);
                            events.push(UIEvent::CommandExecute(format!("TAB_CLOSE:{}", id)));
                        }
                    }
                    if let Some(id) = tab_to_close_others {
                        let closed = self.close_others(id);
                        if !closed.is_empty() {
                            events
                                .push(UIEvent::CommandExecute(format!("TAB_CLOSE_OTHERS:{}", id)));
                        }
                    }

                    ui.add_space(8.0);

                    // New tab button
                    if ui.button("+").on_hover_text("New Drawing").clicked() {
                        let new_id = self.new_file();
                        events.push(UIEvent::CommandExecute(format!("TAB_NEW:{}", new_id)));
                    }
                });
            });
    }

    fn show_tab_button(&self, ui: &mut Ui, tab: &FileTab, is_active: bool) -> egui::Response {
        let theme = current_theme();

        // Build tab text with modification indicator
        let tab_text = if tab.modified {
            format!("{}*", tab.name)
        } else {
            tab.name.clone()
        };

        let text = RichText::new(&tab_text).size(11.0).color(if is_active {
            theme.text_primary
        } else {
            theme.text_secondary
        });

        let button = egui::Button::new(text)
            .selected(is_active)
            .min_size(egui::vec2(60.0, 22.0));

        let response = ui.add(button).on_hover_text(&tab.tooltip);

        // Draw close button on hover for active tab
        if is_active && response.hovered() {
            let close_rect = egui::Rect::from_min_size(
                response.rect.right_top() + egui::vec2(-16.0, 4.0),
                egui::vec2(12.0, 12.0),
            );

            if ui.put(close_rect, egui::Button::new("×").small()).clicked() {
                // Close will be handled by context menu
            }
        }

        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_tabs_creation() {
        let tabs = FileTabs::new();
        assert_eq!(tabs.tabs.len(), 1);
        assert!(tabs.active_tab.is_some());
    }

    #[test]
    fn test_open_file() {
        let mut tabs = FileTabs::new();
        let id = tabs.open_file("test.dxf".to_string(), "/path/test.dxf".to_string());
        assert_eq!(tabs.tabs.len(), 2);
        assert_eq!(tabs.active_tab, Some(id));
    }

    #[test]
    fn test_close_tab() {
        let mut tabs = FileTabs::new();
        let id = tabs.new_file();
        assert_eq!(tabs.tabs.len(), 2);

        tabs.close_tab(id);
        assert_eq!(tabs.tabs.len(), 1);
    }

    #[test]
    fn test_duplicate_file_not_opened() {
        let mut tabs = FileTabs::new();
        let id1 = tabs.open_file("test.dxf".to_string(), "/path/test.dxf".to_string());
        let id2 = tabs.open_file("test.dxf".to_string(), "/path/test.dxf".to_string());

        assert_eq!(id1, id2);
        assert_eq!(tabs.tabs.len(), 2); // Initial + 1 opened file
    }

    #[test]
    fn test_close_others_keeps_only_target_tab() {
        let mut tabs = FileTabs::new();
        let keep_id = tabs.new_file();
        let _other_id = tabs.new_file();

        let closed = tabs.close_others(keep_id);
        assert!(!closed.is_empty());
        assert_eq!(tabs.tabs().len(), 1);
        assert_eq!(tabs.get_active().map(|tab| tab.id), Some(keep_id));
    }
}
