use crate::UIEvent;
use egui::{Color32, Context, ScrollArea, SidePanel};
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

#[derive(Debug, Clone)]
pub struct LayerInfo {
    pub name: String,
    pub visible: bool,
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
}

pub struct LayerPanel {
    layers: HashMap<String, LayerInfo>,
    search_text: String,
    show_layer_properties: Option<String>,
    selected_layer: Option<String>,
}

impl LayerPanel {
    pub fn new() -> Self {
        let mut layers = HashMap::new();

        // Add some default layers for demonstration
        layers.insert(
            "0".to_string(),
            LayerInfo {
                name: "0".to_string(),
                visible: true,
                color: Color32::WHITE,
                line_width: 0.25,
                lineweight: Lineweight::Millimeters(0.25),
                entity_count: 0,
            },
        );

        layers.insert(
            "Dimensions".to_string(),
            LayerInfo {
                name: "Dimensions".to_string(),
                visible: true,
                color: Color32::YELLOW,
                line_width: 0.18,
                lineweight: Lineweight::Millimeters(0.18),
                entity_count: 0,
            },
        );

        layers.insert(
            "Text".to_string(),
            LayerInfo {
                name: "Text".to_string(),
                visible: true,
                color: Color32::GREEN,
                line_width: 0.25,
                lineweight: Lineweight::Millimeters(0.25),
                entity_count: 0,
            },
        );

        Self {
            layers,
            search_text: String::new(),
            show_layer_properties: None,
            selected_layer: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        SidePanel::left("layer_panel")
            .resizable(true)
            .default_width(250.0)
            .show(ctx, |ui| {
                ui.heading("Layers");

                ui.separator();

                // Search box
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.text_edit_singleline(&mut self.search_text);
                    if ui.button("Clear").clicked() {
                        self.search_text.clear();
                    }
                });

                ui.separator();

                // Layer controls
                ui.horizontal(|ui| {
                    if ui.button("New Layer").clicked() {
                        self.create_new_layer();
                    }
                    if ui.button("Delete Layer").clicked() {
                        if let Some(selected) = &self.selected_layer {
                            self.delete_layer(selected.clone());
                        }
                    }
                });

                ui.separator();

                // Layer list
                ScrollArea::vertical().show(ui, |ui| {
                    let filtered_layers: Vec<_> = self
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

                    for (layer_name, layer_info) in filtered_layers {
                        self.show_layer_item(ui, &layer_name, &layer_info, events);
                    }
                });

                ui.separator();

                // Layer statistics
                ui.group(|ui| {
                    ui.label("Statistics:");
                    ui.label(format!("Total Layers: {}", self.layers.len()));
                    let visible_count = self.layers.values().filter(|l| l.visible).count();
                    ui.label(format!("Visible: {}", visible_count));
                    let total_entities: usize = self.layers.values().map(|l| l.entity_count).sum();
                    ui.label(format!("Total Entities: {}", total_entities));
                });
            });

        // Layer properties dialog
        if let Some(layer_name) = &self.show_layer_properties.clone() {
            self.show_layer_properties_dialog(ctx, layer_name, events);
        }
    }

    fn show_layer_item(
        &mut self,
        ui: &mut egui::Ui,
        layer_name: &str,
        layer_info: &LayerInfo,
        events: &mut Vec<UIEvent>,
    ) {
        ui.horizontal(|ui| {
            // Visibility toggle
            let mut visible = layer_info.visible;
            if ui.checkbox(&mut visible, "").changed() {
                if let Some(layer) = self.layers.get_mut(layer_name) {
                    layer.visible = visible;
                    events.push(UIEvent::LayerToggle(layer_name.to_string()));
                }
            }

            // Color indicator
            let color_rect =
                egui::Rect::from_min_size(ui.next_widget_position(), egui::Vec2::new(16.0, 16.0));
            ui.painter().rect_filled(color_rect, 2.0, layer_info.color);
            ui.allocate_space(egui::Vec2::new(20.0, 16.0));

            // Layer name (clickable for selection)
            let layer_response = ui.selectable_label(
                self.selected_layer.as_ref() == Some(&layer_name.to_string()),
                &layer_info.name,
            );

            if layer_response.clicked() {
                self.selected_layer = Some(layer_name.to_string());
            }

            // Entity count
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("({})", layer_info.entity_count));

                // Properties button
                if ui.small_button("⚙").clicked() {
                    self.show_layer_properties = Some(layer_name.to_string());
                }
            });
        });
    }

    fn show_layer_properties_dialog(
        &mut self,
        ctx: &Context,
        layer_name: &str,
        events: &mut Vec<UIEvent>,
    ) {
        let mut close_dialog = false;

        egui::Window::new(format!("Layer Properties: {}", layer_name))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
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
                        ui.checkbox(&mut layer.visible, "");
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
        self.selected_layer = Some(new_name);
    }

    fn delete_layer(&mut self, layer_name: String) {
        if layer_name != "0" {
            // Don't allow deleting layer 0
            self.layers.remove(&layer_name);
            if self.selected_layer.as_ref() == Some(&layer_name) {
                self.selected_layer = None;
            }
        }
    }

    pub fn add_layer(&mut self, name: String, info: LayerInfo) {
        self.layers.insert(name, info);
    }

    pub fn get_layer(&self, name: &str) -> Option<&LayerInfo> {
        self.layers.get(name)
    }

    pub fn update_entity_count(&mut self, layer_name: &str, count: usize) {
        if let Some(layer) = self.layers.get_mut(layer_name) {
            layer.entity_count = count;
        }
    }
}
