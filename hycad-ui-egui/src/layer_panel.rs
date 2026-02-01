//! Layer Panel - AutoCAD-style table layout layer management
//!
//! Provides a professional layer management interface with table-style layout.

use crate::{theme::current_theme, UIEvent};
use egui::{Color32, Context, RichText, ScrollArea, SidePanel, Ui, Vec2};
use hycad_core_types::Lineweight;
use std::collections::HashMap;

/// Lineweight display options for the dropdown
const LINEWEIGHT_OPTIONS: &[(&str, i16)] = &[
    ("ByLayer", -1),
    ("ByBlock", -2),
    ("Default", -3),
    ("0.00 mm", 0),
    ("0.05 mm", 5),
    ("0.09 mm", 9),
    ("0.13 mm", 13),
    ("0.15 mm", 15),
    ("0.18 mm", 18),
    ("0.20 mm", 20),
    ("0.25 mm", 25),
    ("0.30 mm", 30),
    ("0.35 mm", 35),
    ("0.40 mm", 40),
    ("0.50 mm", 50),
    ("0.53 mm", 53),
    ("0.60 mm", 60),
    ("0.70 mm", 70),
    ("0.80 mm", 80),
    ("0.90 mm", 90),
    ("1.00 mm", 100),
    ("1.06 mm", 106),
    ("1.20 mm", 120),
    ("1.40 mm", 140),
    ("1.58 mm", 158),
    ("2.00 mm", 200),
    ("2.11 mm", 211),
];

/// Sort column for layer table
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SortColumn {
    #[default]
    Name,
    Visible,
    Locked,
    Color,
    Lineweight,
    EntityCount,
}

#[derive(Debug, Clone)]
pub struct LayerInfo {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub color: Color32,
    pub line_width: f32,
    pub lineweight: Lineweight,
    pub entity_count: usize,
}

impl LayerInfo {
    pub fn new(name: String) -> Self {
        Self {
            name,
            visible: true,
            locked: false,
            color: Color32::WHITE,
            line_width: 0.25,
            lineweight: Lineweight::Millimeters(0.25),
            entity_count: 0,
        }
    }

    /// Get the DXF enum value for the current lineweight
    pub fn lineweight_dxf_value(&self) -> i16 {
        self.lineweight.to_dxf_enum()
    }

    /// Set lineweight from DXF enum value
    pub fn set_lineweight_from_dxf(&mut self, dxf_value: i16) {
        self.lineweight = Lineweight::from_dxf_enum(dxf_value);
        if let Some(mm) = self.lineweight.to_millimeters() {
            self.line_width = mm;
        }
    }

    /// Get lineweight display string
    pub fn lineweight_display(&self) -> String {
        LINEWEIGHT_OPTIONS
            .iter()
            .find(|(_, v)| *v == self.lineweight_dxf_value())
            .map(|(l, _)| l.to_string())
            .unwrap_or_else(|| format!("{:.2} mm", self.line_width))
    }
}

pub struct LayerPanel {
    layers: HashMap<String, LayerInfo>,
    search_text: String,
    show_layer_properties: Option<String>,
    current_layer: Option<String>,
    sort_column: SortColumn,
    sort_ascending: bool,
    collapsed: bool,
}

impl LayerPanel {
    pub fn new() -> Self {
        let mut layers = HashMap::new();

        // Add default layer 0
        layers.insert(
            "0".to_string(),
            LayerInfo {
                name: "0".to_string(),
                visible: true,
                locked: false,
                color: Color32::WHITE,
                line_width: 0.25,
                lineweight: Lineweight::Millimeters(0.25),
                entity_count: 0,
            },
        );

        Self {
            layers,
            search_text: String::new(),
            show_layer_properties: None,
            current_layer: Some("0".to_string()),
            sort_column: SortColumn::Name,
            sort_ascending: true,
            collapsed: false,
        }
    }

    /// Get sorted and filtered layers
    fn get_sorted_layers(&self) -> Vec<(String, LayerInfo)> {
        let mut layers: Vec<_> = self
            .layers
            .iter()
            .filter(|(name, _)| {
                self.search_text.is_empty()
                    || name
                        .to_lowercase()
                        .contains(&self.search_text.to_lowercase())
            })
            .map(|(name, info)| (name.clone(), info.clone()))
            .collect();

        // Sort by selected column
        layers.sort_by(|(name_a, info_a), (name_b, info_b)| {
            let cmp = match self.sort_column {
                SortColumn::Name => name_a.to_lowercase().cmp(&name_b.to_lowercase()),
                SortColumn::Visible => info_a.visible.cmp(&info_b.visible),
                SortColumn::Locked => info_a.locked.cmp(&info_b.locked),
                SortColumn::Color => {
                    let a = (info_a.color.r() as u32) << 16
                        | (info_a.color.g() as u32) << 8
                        | info_a.color.b() as u32;
                    let b = (info_b.color.r() as u32) << 16
                        | (info_b.color.g() as u32) << 8
                        | info_b.color.b() as u32;
                    a.cmp(&b)
                }
                SortColumn::Lineweight => info_a
                    .lineweight_dxf_value()
                    .cmp(&info_b.lineweight_dxf_value()),
                SortColumn::EntityCount => info_a.entity_count.cmp(&info_b.entity_count),
            };

            if self.sort_ascending {
                cmp
            } else {
                cmp.reverse()
            }
        });

        layers
    }

    /// Toggle sort column
    fn toggle_sort(&mut self, column: SortColumn) {
        if self.sort_column == column {
            self.sort_ascending = !self.sort_ascending;
        } else {
            self.sort_column = column;
            self.sort_ascending = true;
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        SidePanel::left("layer_panel")
            .resizable(true)
            .default_width(320.0)
            .min_width(280.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_background;

                // Header
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("Layers").color(theme.text_primary));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(if self.collapsed { "▶" } else { "▼" }).clicked() {
                            self.collapsed = !self.collapsed;
                        }
                    });
                });

                if self.collapsed {
                    return;
                }

                ui.separator();

                // Search and controls
                self.show_search_bar(ui);
                ui.add_space(4.0);
                self.show_layer_controls(ui, events);
                ui.separator();

                // Table header
                self.show_table_header(ui);

                // Layer list
                self.show_layer_table(ui, events);

                ui.separator();

                // Statistics
                self.show_statistics(ui);
            });

        // Layer properties dialog
        if let Some(layer_name) = &self.show_layer_properties.clone() {
            self.show_layer_properties_dialog(ctx, layer_name, events);
        }
    }

    fn show_search_bar(&mut self, ui: &mut Ui) {
        let theme = current_theme();

        ui.horizontal(|ui| {
            ui.label(RichText::new("🔍").color(theme.text_secondary));
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.search_text)
                    .hint_text("Search layers...")
                    .desired_width(ui.available_width() - 60.0),
            );
            if response.changed() {
                // Search is live
            }
            if ui.small_button("✕").clicked() {
                self.search_text.clear();
            }
        });
    }

    fn show_layer_controls(&mut self, ui: &mut Ui, _events: &mut Vec<UIEvent>) {
        ui.horizontal(|ui| {
            if ui.button("➕ New").clicked() {
                self.create_new_layer();
            }
            if ui.button("🗑 Delete").clicked() {
                if let Some(current) = &self.current_layer.clone() {
                    if current != "0" {
                        self.delete_layer(current.clone());
                    }
                }
            }
            ui.separator();
            if ui.button("👁 All On").clicked() {
                for layer in self.layers.values_mut() {
                    layer.visible = true;
                }
            }
            if ui.button("👁 All Off").clicked() {
                for layer in self.layers.values_mut() {
                    layer.visible = false;
                }
            }
        });
    }

    fn show_table_header(&mut self, ui: &mut Ui) {
        let theme = current_theme();
        let current_sort = self.sort_column;
        let ascending = self.sort_ascending;

        // Helper function to create header text
        fn header_text(
            col: SortColumn,
            current: SortColumn,
            asc: bool,
            theme: &crate::theme::Theme,
        ) -> RichText {
            let arrow = if current == col {
                if asc {
                    " ▲"
                } else {
                    " ▼"
                }
            } else {
                ""
            };
            RichText::new(format!(
                "{}{}",
                match col {
                    SortColumn::Visible => "👁",
                    SortColumn::Locked => "🔒",
                    SortColumn::Color => "🎨",
                    SortColumn::Name => "Name",
                    SortColumn::Lineweight => "LW",
                    SortColumn::EntityCount => "#",
                },
                arrow
            ))
            .size(11.0)
            .color(theme.text_secondary)
        }

        let mut clicked_column: Option<SortColumn> = None;

        ui.horizontal(|ui| {
            ui.style_mut().visuals.widgets.inactive.bg_fill = theme.panel_header;

            // Visibility column
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::Visible,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(24.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::Visible);
            }

            // Lock column
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::Locked,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(24.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::Locked);
            }

            // Color column
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::Color,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(24.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::Color);
            }

            // Name column (expandable)
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::Name,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(80.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::Name);
            }

            // Lineweight column
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::Lineweight,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(50.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::Lineweight);
            }

            // Entity count column
            if ui
                .add(
                    egui::Button::new(header_text(
                        SortColumn::EntityCount,
                        current_sort,
                        ascending,
                        theme,
                    ))
                    .min_size(Vec2::new(30.0, 20.0)),
                )
                .clicked()
            {
                clicked_column = Some(SortColumn::EntityCount);
            }
        });

        // Apply sort change after UI rendering
        if let Some(col) = clicked_column {
            self.toggle_sort(col);
        }
    }

    fn show_layer_table(&mut self, ui: &mut Ui, events: &mut Vec<UIEvent>) {
        let theme = current_theme();
        let sorted_layers = self.get_sorted_layers();

        ScrollArea::vertical()
            .max_height(ui.available_height() - 80.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, (layer_name, layer_info)) in sorted_layers.iter().enumerate() {
                    let is_current = self.current_layer.as_ref() == Some(layer_name);
                    let row_color = theme.layer_row_color(idx, false, is_current);

                    ui.horizontal(|ui| {
                        // Row background
                        let rect = ui.available_rect_before_wrap();
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                rect.min,
                                Vec2::new(ui.available_width(), 22.0),
                            ),
                            0.0,
                            row_color,
                        );

                        // Visibility toggle
                        let vis_icon = if layer_info.visible {
                            "👁"
                        } else {
                            "👁‍🗨"
                        };
                        let vis_color = if layer_info.visible {
                            theme.accent
                        } else {
                            theme.text_disabled
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(vis_icon).color(vis_color))
                                    .min_size(Vec2::new(24.0, 20.0))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            if let Some(layer) = self.layers.get_mut(layer_name) {
                                layer.visible = !layer.visible;
                                events.push(UIEvent::LayerToggle(layer_name.clone()));
                            }
                        }

                        // Lock toggle
                        let lock_icon = if layer_info.locked { "🔒" } else { "🔓" };
                        let lock_color = if layer_info.locked {
                            theme.warning
                        } else {
                            theme.text_disabled
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lock_icon).color(lock_color))
                                    .min_size(Vec2::new(24.0, 20.0))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            if let Some(layer) = self.layers.get_mut(layer_name) {
                                layer.locked = !layer.locked;
                                events.push(UIEvent::LayerLockToggle(layer_name.clone()));
                            }
                        }

                        // Color swatch
                        let color_rect = egui::Rect::from_min_size(
                            ui.next_widget_position(),
                            Vec2::new(18.0, 18.0),
                        );
                        ui.painter().rect_filled(color_rect, 2.0, layer_info.color);
                        ui.painter().rect_stroke(
                            color_rect,
                            2.0,
                            egui::Stroke::new(1.0, theme.border),
                            egui::StrokeKind::Outside,
                        );
                        let color_response = ui.allocate_rect(color_rect, egui::Sense::click());
                        if color_response.clicked() {
                            self.show_layer_properties = Some(layer_name.clone());
                        }
                        ui.add_space(6.0);

                        // Layer name (clickable to set current)
                        let name_color = if is_current {
                            theme.accent
                        } else {
                            theme.text_primary
                        };
                        let name_response = ui.add(
                            egui::Label::new(
                                RichText::new(&layer_info.name).color(name_color).size(12.0),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if name_response.clicked() {
                            self.current_layer = Some(layer_name.clone());
                            events.push(UIEvent::LayerSetCurrent(layer_name.clone()));
                        }
                        if name_response.double_clicked() {
                            self.show_layer_properties = Some(layer_name.clone());
                        }

                        // Fill remaining space
                        ui.add_space(ui.available_width() - 90.0);

                        // Lineweight display
                        ui.label(
                            RichText::new(&layer_info.lineweight_display())
                                .size(10.0)
                                .color(theme.text_secondary),
                        );

                        // Entity count
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}", layer_info.entity_count))
                                    .size(10.0)
                                    .color(theme.text_secondary),
                            );
                        });
                    });
                }
            });
    }

    fn show_statistics(&self, ui: &mut Ui) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Layers: {}", self.layers.len()))
                        .size(10.0)
                        .color(theme.text_secondary),
                );
                ui.separator();
                let visible_count = self.layers.values().filter(|l| l.visible).count();
                ui.label(
                    RichText::new(format!("Visible: {}", visible_count))
                        .size(10.0)
                        .color(theme.text_secondary),
                );
                ui.separator();
                let total_entities: usize = self.layers.values().map(|l| l.entity_count).sum();
                ui.label(
                    RichText::new(format!("Entities: {}", total_entities))
                        .size(10.0)
                        .color(theme.text_secondary),
                );
            });
        });
    }

    fn show_layer_properties_dialog(
        &mut self,
        ctx: &Context,
        layer_name: &str,
        events: &mut Vec<UIEvent>,
    ) {
        let theme = current_theme();
        let mut close_dialog = false;

        egui::Window::new(format!("Layer Properties: {}", layer_name))
            .collapsible(false)
            .resizable(false)
            .default_width(300.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.window_fill = theme.panel_background;

                if let Some(layer) = self.layers.get_mut(layer_name) {
                    ui.horizontal(|ui| {
                        ui.label("Name:");
                        ui.text_edit_singleline(&mut layer.name);
                    });

                    ui.horizontal(|ui| {
                        ui.label("Color:");
                        if ui.color_edit_button_srgba(&mut layer.color).changed() {
                            events.push(UIEvent::LayerColorChanged(
                                layer_name.to_string(),
                                layer.color.to_srgba_unmultiplied(),
                            ));
                        }
                    });

                    // Lineweight dropdown
                    ui.horizontal(|ui| {
                        ui.label("Lineweight:");
                        let current_dxf = layer.lineweight_dxf_value();
                        let current_label = LINEWEIGHT_OPTIONS
                            .iter()
                            .find(|(_, v)| *v == current_dxf)
                            .map(|(l, _)| *l)
                            .unwrap_or("Default");

                        egui::ComboBox::from_id_salt("lineweight_combo")
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                for (label, dxf_value) in LINEWEIGHT_OPTIONS {
                                    let is_selected = *dxf_value == current_dxf;
                                    if ui.selectable_label(is_selected, *label).clicked() {
                                        layer.set_lineweight_from_dxf(*dxf_value);
                                        events.push(UIEvent::LayerLineweightChanged(
                                            layer_name.to_string(),
                                            *dxf_value,
                                        ));
                                    }
                                }
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.label("Visible:");
                        if ui.checkbox(&mut layer.visible, "").changed() {
                            events.push(UIEvent::LayerToggle(layer_name.to_string()));
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Locked:");
                        if ui.checkbox(&mut layer.locked, "").changed() {
                            events.push(UIEvent::LayerLockToggle(layer_name.to_string()));
                        }
                    });

                    ui.separator();

                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            close_dialog = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                }
            });

        if close_dialog {
            self.show_layer_properties = None;
        }
    }

    fn create_new_layer(&mut self) {
        let mut counter = 1;
        let mut new_name = format!("Layer{}", counter);

        while self.layers.contains_key(&new_name) {
            counter += 1;
            new_name = format!("Layer{}", counter);
        }

        self.layers
            .insert(new_name.clone(), LayerInfo::new(new_name.clone()));
        self.current_layer = Some(new_name);
    }

    fn delete_layer(&mut self, layer_name: String) {
        if layer_name != "0" {
            self.layers.remove(&layer_name);
            if self.current_layer.as_ref() == Some(&layer_name) {
                self.current_layer = Some("0".to_string());
            }
        }
    }

    // Public API methods

    pub fn add_layer(&mut self, name: String, info: LayerInfo) {
        self.layers.insert(name, info);
    }

    pub fn get_layer(&self, name: &str) -> Option<&LayerInfo> {
        self.layers.get(name)
    }

    pub fn get_layer_mut(&mut self, name: &str) -> Option<&mut LayerInfo> {
        self.layers.get_mut(name)
    }

    pub fn update_entity_count(&mut self, layer_name: &str, count: usize) {
        if let Some(layer) = self.layers.get_mut(layer_name) {
            layer.entity_count = count;
        }
    }

    pub fn set_current_layer(&mut self, name: &str) {
        if self.layers.contains_key(name) {
            self.current_layer = Some(name.to_string());
        }
    }

    pub fn get_current_layer(&self) -> Option<&str> {
        self.current_layer.as_deref()
    }

    pub fn toggle_visibility(&mut self, name: &str) -> Option<bool> {
        if let Some(layer) = self.layers.get_mut(name) {
            layer.visible = !layer.visible;
            Some(layer.visible)
        } else {
            None
        }
    }

    pub fn toggle_lock(&mut self, name: &str) -> Option<bool> {
        if let Some(layer) = self.layers.get_mut(name) {
            layer.locked = !layer.locked;
            Some(layer.locked)
        } else {
            None
        }
    }

    pub fn filter_layers(&self, search: &str) -> Vec<&LayerInfo> {
        self.layers
            .values()
            .filter(|layer| {
                search.is_empty() || layer.name.to_lowercase().contains(&search.to_lowercase())
            })
            .collect()
    }

    pub fn layers(&self) -> &HashMap<String, LayerInfo> {
        &self.layers
    }

    pub fn clear_layers(&mut self) {
        self.layers.clear();
        // Always keep layer 0
        self.layers
            .insert("0".to_string(), LayerInfo::new("0".to_string()));
        self.current_layer = Some("0".to_string());
    }
}

impl Default for LayerPanel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layer_panel_creation() {
        let panel = LayerPanel::new();
        assert!(panel.layers.contains_key("0"));
        assert_eq!(panel.current_layer, Some("0".to_string()));
    }

    #[test]
    fn test_toggle_visibility() {
        let mut panel = LayerPanel::new();
        assert!(panel.layers.get("0").unwrap().visible);

        let result = panel.toggle_visibility("0");
        assert_eq!(result, Some(false));
        assert!(!panel.layers.get("0").unwrap().visible);

        let result = panel.toggle_visibility("0");
        assert_eq!(result, Some(true));
        assert!(panel.layers.get("0").unwrap().visible);
    }

    #[test]
    fn test_toggle_lock() {
        let mut panel = LayerPanel::new();
        assert!(!panel.layers.get("0").unwrap().locked);

        let result = panel.toggle_lock("0");
        assert_eq!(result, Some(true));
        assert!(panel.layers.get("0").unwrap().locked);

        let result = panel.toggle_lock("0");
        assert_eq!(result, Some(false));
        assert!(!panel.layers.get("0").unwrap().locked);
    }

    #[test]
    fn test_filter_layers() {
        let mut panel = LayerPanel::new();
        panel.add_layer("Test1".to_string(), LayerInfo::new("Test1".to_string()));
        panel.add_layer("Test2".to_string(), LayerInfo::new("Test2".to_string()));
        panel.add_layer("Other".to_string(), LayerInfo::new("Other".to_string()));

        let filtered = panel.filter_layers("test");
        assert_eq!(filtered.len(), 2);

        let filtered = panel.filter_layers("other");
        assert_eq!(filtered.len(), 1);

        let filtered = panel.filter_layers("");
        assert_eq!(filtered.len(), 4); // 0, Test1, Test2, Other
    }

    #[test]
    fn test_set_current_layer() {
        let mut panel = LayerPanel::new();
        panel.add_layer(
            "NewLayer".to_string(),
            LayerInfo::new("NewLayer".to_string()),
        );

        panel.set_current_layer("NewLayer");
        assert_eq!(panel.get_current_layer(), Some("NewLayer"));

        // Non-existent layer should not change current
        panel.set_current_layer("NonExistent");
        assert_eq!(panel.get_current_layer(), Some("NewLayer"));
    }

    #[test]
    fn test_lineweight_display() {
        let mut layer = LayerInfo::new("Test".to_string());
        layer.set_lineweight_from_dxf(25);
        assert_eq!(layer.lineweight_display(), "0.25 mm");

        layer.set_lineweight_from_dxf(-1);
        assert_eq!(layer.lineweight_display(), "ByLayer");
    }
}
