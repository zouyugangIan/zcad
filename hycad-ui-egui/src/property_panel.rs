use crate::{ColorPicker, ColorSwatch, UIEvent};
use egui::{Context, ScrollArea, SidePanel};
use hycad_core_types::{Color, Entity, EntityId, LineStyle, Point2D};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SelectionInfo {
    pub entity_id: EntityId,
    pub entity: Entity,
    pub layer: String,
}

pub struct PropertyPanel {
    selected_entities: Vec<SelectionInfo>,
    selection_mode: SelectionMode,
    selection_rect_start: Option<Point2D>,
    selection_rect_end: Option<Point2D>,
    show_selection_rect: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SelectionMode {
    Single,
    Multiple,
    Rectangle,
}

impl PropertyPanel {
    pub fn new() -> Self {
        Self {
            selected_entities: Vec::new(),
            selection_mode: SelectionMode::Single,
            selection_rect_start: None,
            selection_rect_end: None,
            show_selection_rect: false,
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        SidePanel::right("property_panel")
            .resizable(true)
            .default_width(280.0)
            .show(ctx, |ui| {
                ui.heading("Properties");

                ui.separator();

                // Selection mode controls
                ui.group(|ui| {
                    ui.label("Selection Mode:");
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut self.selection_mode,
                            SelectionMode::Single,
                            "Single",
                        );
                        ui.selectable_value(
                            &mut self.selection_mode,
                            SelectionMode::Multiple,
                            "Multiple",
                        );
                        ui.selectable_value(
                            &mut self.selection_mode,
                            SelectionMode::Rectangle,
                            "Rectangle",
                        );
                    });
                });

                ui.separator();

                // Selection info
                ui.group(|ui| {
                    ui.label(format!(
                        "Selected: {} entities",
                        self.selected_entities.len()
                    ));

                    if ui.button("Clear Selection").clicked() {
                        self.clear_selection();
                        events.push(UIEvent::EntitySelected(Vec::new()));
                    }

                    if !self.selected_entities.is_empty() && ui.button("Delete Selected").clicked()
                    {
                        // TODO: Implement delete functionality
                        self.clear_selection();
                        events.push(UIEvent::EntitySelected(Vec::new()));
                    }
                });

                ui.separator();

                // Entity properties
                if self.selected_entities.is_empty() {
                    ui.label("No entities selected");
                } else if self.selected_entities.len() == 1 {
                    self.show_single_entity_properties(ui, events);
                } else {
                    self.show_multiple_entity_properties(ui, events);
                }

                ui.separator();

                // Selection rectangle info
                if self.selection_mode == SelectionMode::Rectangle {
                    ui.group(|ui| {
                        ui.label("Rectangle Selection:");
                        ui.checkbox(&mut self.show_selection_rect, "Show Rectangle");

                        if let (Some(start), Some(end)) =
                            (&self.selection_rect_start, &self.selection_rect_end)
                        {
                            ui.label(format!("Start: ({:.2}, {:.2})", start.x, start.y));
                            ui.label(format!("End: ({:.2}, {:.2})", end.x, end.y));
                            let width = (end.x - start.x).abs();
                            let height = (end.y - start.y).abs();
                            ui.label(format!("Size: {:.2} × {:.2}", width, height));
                        }
                    });
                }
            });
    }

    fn show_single_entity_properties(&mut self, ui: &mut egui::Ui, _events: &mut Vec<UIEvent>) {
        if self.selected_entities.is_empty() {
            return;
        }

        let entity_id = self.selected_entities[0].entity_id;
        let layer = self.selected_entities[0].layer.clone();

        ui.label("Entity Properties:");

        ScrollArea::vertical().show(ui, |ui| {
            ui.group(|ui| {
                ui.label(format!("ID: {:?}", entity_id));
                ui.label(format!("Layer: {}", layer));

                if let Some(selection) = self.selected_entities.first_mut() {
                    match &mut selection.entity {
                        Entity::Line {
                            start, end, style, ..
                        } => {
                            ui.label("Type: Line");
                            ui.separator();

                            ui.label("Start Point:");
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                ui.add(egui::DragValue::new(&mut start.x).speed(0.1));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Y:");
                                ui.add(egui::DragValue::new(&mut start.y).speed(0.1));
                            });

                            ui.label("End Point:");
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                ui.add(egui::DragValue::new(&mut end.x).speed(0.1));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Y:");
                                ui.add(egui::DragValue::new(&mut end.y).speed(0.1));
                            });

                            let length =
                                ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt();
                            ui.label(format!("Length: {:.3}", length));

                            Self::show_line_style_properties_static(ui, style);
                        }

                        Entity::Circle {
                            center,
                            radius,
                            style,
                            ..
                        } => {
                            ui.label("Type: Circle");
                            ui.separator();

                            ui.label("Center:");
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                ui.add(egui::DragValue::new(&mut center.x).speed(0.1));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Y:");
                                ui.add(egui::DragValue::new(&mut center.y).speed(0.1));
                            });

                            ui.horizontal(|ui| {
                                ui.label("Radius:");
                                ui.add(egui::DragValue::new(radius).speed(0.1).range(0.1..=1000.0));
                            });

                            let area = std::f64::consts::PI * (*radius).powi(2);
                            let circumference = 2.0 * std::f64::consts::PI * (*radius);
                            ui.label(format!("Area: {:.3}", area));
                            ui.label(format!("Circumference: {:.3}", circumference));

                            Self::show_line_style_properties_static(ui, style);
                        }

                        Entity::Arc {
                            center,
                            radius,
                            start_angle,
                            end_angle,
                            style,
                            ..
                        } => {
                            ui.label("Type: Arc");
                            ui.separator();

                            ui.label("Center:");
                            ui.horizontal(|ui| {
                                ui.label("X:");
                                ui.add(egui::DragValue::new(&mut center.x).speed(0.1));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Y:");
                                ui.add(egui::DragValue::new(&mut center.y).speed(0.1));
                            });

                            ui.horizontal(|ui| {
                                ui.label("Radius:");
                                ui.add(egui::DragValue::new(radius).speed(0.1).range(0.1..=1000.0));
                            });

                            ui.horizontal(|ui| {
                                ui.label("Start Angle:");
                                ui.add(egui::DragValue::new(start_angle).speed(1.0).suffix("°"));
                            });

                            ui.horizontal(|ui| {
                                ui.label("End Angle:");
                                ui.add(egui::DragValue::new(end_angle).speed(1.0).suffix("°"));
                            });

                            let arc_length =
                                *radius * (*end_angle - *start_angle).abs().to_radians();
                            ui.label(format!("Arc Length: {:.3}", arc_length));

                            Self::show_line_style_properties_static(ui, style);
                        }
                        Entity::Polyline { .. } => {
                            ui.label("Type: Polyline");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Ellipse { .. } => {
                            ui.label("Type: Ellipse");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Text { .. } => {
                            ui.label("Type: Text");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Point { .. } => {
                            ui.label("Type: Point");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Spline { .. } => {
                            ui.label("Type: Spline");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Hatch { .. } => {
                            ui.label("Type: Hatch");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Dimension { .. } => {
                            ui.label("Type: Dimension");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Insert { .. } => {
                            ui.label("Type: Insert");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::ConstructionLine { .. } => {
                            ui.label("Type: Construction Line");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Ray { .. } => {
                            ui.label("Type: Ray");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Solid { .. } => {
                            ui.label("Type: Solid");
                            ui.label("(Properties not yet implemented)");
                        }
                        Entity::Leader { .. } => {
                            ui.label("Type: Leader");
                            ui.label("(Properties not yet implemented)");
                        }
                    }
                }
            });
        });
    }

    fn show_multiple_entity_properties(&mut self, ui: &mut egui::Ui, _events: &mut Vec<UIEvent>) {
        ui.label("Multiple Selection Properties:");

        ScrollArea::vertical().show(ui, |ui| {
            ui.group(|ui| {
                ui.label(format!(
                    "Selected: {} entities",
                    self.selected_entities.len()
                ));

                // Count by type
                let mut line_count = 0;
                let mut circle_count = 0;
                let mut arc_count = 0;

                for selection in &self.selected_entities {
                    match selection.entity {
                        Entity::Line { .. } => line_count += 1,
                        Entity::Circle { .. } => circle_count += 1,
                        Entity::Arc { .. } => arc_count += 1,
                        Entity::Polyline { .. } => {}
                        Entity::Ellipse { .. } => {}
                        Entity::Text { .. } => {}
                        Entity::Point { .. } => {}
                        Entity::Spline { .. } => {}
                        Entity::Hatch { .. } => {}
                        Entity::Dimension { .. } => {}
                        Entity::Insert { .. } => {}
                        Entity::ConstructionLine { .. } => {}
                        Entity::Ray { .. } => {}
                        Entity::Solid { .. } => {}
                        Entity::Leader { .. } => {}
                    }
                }

                if line_count > 0 {
                    ui.label(format!("Lines: {}", line_count));
                }
                if circle_count > 0 {
                    ui.label(format!("Circles: {}", circle_count));
                }
                if arc_count > 0 {
                    ui.label(format!("Arcs: {}", arc_count));
                }

                ui.separator();

                // Layer distribution
                let mut layer_counts: HashMap<String, usize> = HashMap::new();
                for selection in &self.selected_entities {
                    *layer_counts.entry(selection.layer.clone()).or_insert(0) += 1;
                }

                ui.label("By Layer:");
                for (layer, count) in layer_counts {
                    ui.label(format!("  {}: {}", layer, count));
                }
            });
        });
    }

    fn show_line_style_properties_static(ui: &mut egui::Ui, style: &mut LineStyle) {
        ui.separator();
        ui.label("Style:");

        ui.horizontal(|ui| {
            ui.label("Width:");
            ui.add(
                egui::DragValue::new(&mut style.width)
                    .speed(0.1)
                    .range(0.1..=10.0),
            );
        });

        ui.label("Color:");
        ui.indent("color_picker", |ui| {
            // Show color swatch
            ColorSwatch::new(style.color)
                .with_size(egui::vec2(24.0, 24.0))
                .show(ui);

            // Show color description with ByLayer indicator
            match &style.color {
                Color::Index(index) => {
                    ui.label(format!("ACI {} (Explicit)", index));
                }
                Color::Rgb(r, g, b) => {
                    ui.label(format!("RGB({}, {}, {}) (Explicit)", r, g, b));
                }
                Color::Rgba(r, g, b, a) => {
                    ui.label(format!("RGBA({}, {}, {}, {}) (Explicit)", r, g, b, a));
                }
                Color::ByLayer => {
                    ui.label("ByLayer (Inherits from layer)");
                }
                Color::ByBlock => {
                    ui.label("ByBlock (Inherits from block)");
                }
            }

            // Color picker for editing
            let mut color_picker = ColorPicker::new(style.color);
            if let Some(new_color) = color_picker.show(ui) {
                style.color = new_color;
            }
        });
    }

    pub fn add_selection(&mut self, entity_id: EntityId, entity: Entity, layer: String) {
        let selection = SelectionInfo {
            entity_id,
            entity,
            layer,
        };

        match self.selection_mode {
            SelectionMode::Single => {
                self.selected_entities.clear();
                self.selected_entities.push(selection);
            }
            SelectionMode::Multiple => {
                // Check if already selected
                if !self
                    .selected_entities
                    .iter()
                    .any(|s| s.entity_id == entity_id)
                {
                    self.selected_entities.push(selection);
                }
            }
            SelectionMode::Rectangle => {
                // Rectangle selection will be handled by the viewport
                self.selected_entities.push(selection);
            }
        }
    }

    pub fn remove_selection(&mut self, entity_id: EntityId) {
        self.selected_entities.retain(|s| s.entity_id != entity_id);
    }

    pub fn clear_selection(&mut self) {
        self.selected_entities.clear();
    }

    pub fn get_selected_ids(&self) -> Vec<EntityId> {
        self.selected_entities.iter().map(|s| s.entity_id).collect()
    }

    pub fn set_selection_rect(&mut self, start: Option<Point2D>, end: Option<Point2D>) {
        self.selection_rect_start = start;
        self.selection_rect_end = end;
    }

    pub fn is_entity_selected(&self, entity_id: EntityId) -> bool {
        self.selected_entities
            .iter()
            .any(|s| s.entity_id == entity_id)
    }
}
