//! Property Panel - Entity property display and editing
//!
//! Provides a professional property panel for viewing and editing entity properties.

use crate::{theme::current_theme, ColorPicker, ColorSwatch, PropertyChange, UIEvent};
use egui::{Context, RichText, ScrollArea, SidePanel, Ui, Vec2};
use hycad_core_types::{Color, Entity, EntityId, LineStyle, Point2D};
use std::collections::HashMap;

/// Selection information for an entity
#[derive(Debug, Clone)]
pub struct SelectionInfo {
    pub entity_id: EntityId,
    pub entity: Entity,
    pub layer: String,
}

/// Selection statistics
#[derive(Debug, Clone, Default)]
pub struct SelectionStats {
    pub total_count: usize,
    pub by_type: HashMap<String, usize>,
    pub by_layer: HashMap<String, usize>,
}

impl SelectionStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_selection(selection: &[SelectionInfo]) -> Self {
        let mut stats = Self::new();
        stats.total_count = selection.len();

        for info in selection {
            let type_name = info.entity.type_name();
            *stats.by_type.entry(type_name).or_insert(0) += 1;
            *stats.by_layer.entry(info.layer.clone()).or_insert(0) += 1;
        }

        stats
    }
}

/// Selection mode
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SelectionMode {
    #[default]
    Single,
    Multiple,
    Rectangle,
}

/// Property panel component
pub struct PropertyPanel {
    selected_entities: Vec<SelectionInfo>,
    selection_mode: SelectionMode,
    selection_rect_start: Option<Point2D>,
    selection_rect_end: Option<Point2D>,
    #[allow(dead_code)]
    show_selection_rect: bool,
    collapsed: bool,
    // Collapsible section states
    #[allow(dead_code)]
    section_general_collapsed: bool,
    #[allow(dead_code)]
    section_geometry_collapsed: bool,
    #[allow(dead_code)]
    section_style_collapsed: bool,
    #[allow(dead_code)]
    section_calculated_collapsed: bool,
}

impl PropertyPanel {
    pub fn new() -> Self {
        Self {
            selected_entities: Vec::new(),
            selection_mode: SelectionMode::Single,
            selection_rect_start: None,
            selection_rect_end: None,
            show_selection_rect: false,
            collapsed: false,
            section_general_collapsed: false,
            section_geometry_collapsed: false,
            section_style_collapsed: false,
            section_calculated_collapsed: true, // Collapsed by default
        }
    }

    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        SidePanel::right("property_panel")
            .resizable(true)
            .default_width(280.0)
            .min_width(200.0)
            .show(ctx, |ui| {
                ui.style_mut().visuals.panel_fill = theme.panel_background;

                // Header
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("Properties").color(theme.text_primary));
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

                // Selection mode controls
                self.show_selection_mode(ui);
                ui.separator();

                // Selection info and actions
                self.show_selection_info(ui, events);
                ui.separator();

                // Entity properties
                if self.selected_entities.is_empty() {
                    self.show_no_selection(ui);
                } else if self.selected_entities.len() == 1 {
                    self.show_single_entity_properties(ui, events);
                } else {
                    self.show_multiple_entity_properties(ui, events);
                }
            });
    }

    fn show_selection_mode(&mut self, ui: &mut Ui) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(
                RichText::new("Selection Mode")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.selection_mode, SelectionMode::Single, "Single");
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
    }

    fn show_selection_info(&mut self, ui: &mut Ui, events: &mut Vec<UIEvent>) {
        let theme = current_theme();
        let count = self.selected_entities.len();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Selected: {} entities", count)).color(if count > 0 {
                    theme.accent
                } else {
                    theme.text_secondary
                }),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if count > 0 {
                    if ui.small_button("🗑 Delete").clicked() {
                        let ids: Vec<_> =
                            self.selected_entities.iter().map(|s| s.entity_id).collect();
                        events.push(UIEvent::DeleteRequested(ids));
                        self.clear_selection();
                        events.push(UIEvent::SelectionClear);
                    }
                    if ui.small_button("✕ Clear").clicked() {
                        self.clear_selection();
                        events.push(UIEvent::SelectionClear);
                    }
                }
            });
        });
    }

    fn show_no_selection(&self, ui: &mut Ui) {
        let theme = current_theme();

        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                RichText::new("No entities selected")
                    .color(theme.text_disabled)
                    .size(14.0),
            );
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Click on an entity to select it,\nor drag to create a selection box.",
                )
                .color(theme.text_disabled)
                .size(11.0),
            );
        });
    }

    fn show_single_entity_properties(&mut self, ui: &mut Ui, events: &mut Vec<UIEvent>) {
        let theme = current_theme();

        if self.selected_entities.is_empty() {
            return;
        }

        let entity_id = self.selected_entities[0].entity_id;
        let layer = self.selected_entities[0].layer.clone();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // General info section
                ui.group(|ui| {
                    ui.label(
                        RichText::new("General")
                            .color(theme.text_secondary)
                            .size(11.0),
                    );

                    ui.horizontal(|ui| {
                        ui.label("ID:");
                        ui.label(RichText::new(format!("{:?}", entity_id)).monospace());
                    });

                    ui.horizontal(|ui| {
                        ui.label("Layer:");
                        ui.label(RichText::new(&layer).color(theme.accent));
                    });
                });

                ui.add_space(4.0);

                // Entity-specific properties
                if let Some(selection) = self.selected_entities.first_mut() {
                    match &mut selection.entity {
                        Entity::Line {
                            start, end, style, ..
                        } => {
                            Self::show_line_properties_static(
                                ui, entity_id, start, end, style, events,
                            );
                        }
                        Entity::Circle {
                            center,
                            radius,
                            style,
                            ..
                        } => {
                            Self::show_circle_properties_static(
                                ui, entity_id, center, radius, style, events,
                            );
                        }
                        Entity::Arc {
                            center,
                            radius,
                            start_angle,
                            end_angle,
                            style,
                            ..
                        } => {
                            Self::show_arc_properties_static(
                                ui,
                                entity_id,
                                center,
                                radius,
                                start_angle,
                                end_angle,
                                style,
                                events,
                            );
                        }
                        Entity::Polyline {
                            points,
                            closed,
                            style,
                            ..
                        } => {
                            Self::show_polyline_properties_static(ui, points, *closed, style);
                        }
                        Entity::Ellipse {
                            center,
                            major_axis,
                            minor_axis_ratio,
                            start_angle,
                            end_angle,
                            style,
                            ..
                        } => {
                            Self::show_ellipse_properties_static(
                                ui,
                                center,
                                major_axis,
                                *minor_axis_ratio,
                                *start_angle,
                                *end_angle,
                                style,
                            );
                        }
                        Entity::Text {
                            position,
                            height,
                            content,
                            style,
                            ..
                        } => {
                            Self::show_text_properties_static(ui, position, height, content, style);
                        }
                        Entity::Point {
                            position, style, ..
                        } => {
                            Self::show_point_properties_static(ui, position, style);
                        }
                        Entity::Spline {
                            control_points,
                            degree,
                            style,
                            ..
                        } => {
                            Self::show_spline_properties_static(
                                ui,
                                control_points,
                                *degree as u32,
                                style,
                            );
                        }
                        Entity::Hatch {
                            pattern_name,
                            pattern_scale,
                            pattern_angle,
                            style,
                            ..
                        } => {
                            Self::show_hatch_properties_static(
                                ui,
                                pattern_name,
                                *pattern_scale,
                                *pattern_angle,
                                style,
                            );
                        }
                        Entity::Dimension {
                            dimension_type,
                            style,
                            ..
                        } => {
                            Self::show_dimension_properties_static(ui, dimension_type, style);
                        }
                        Entity::Insert {
                            block_name,
                            position,
                            scale,
                            rotation,
                            style,
                            ..
                        } => {
                            Self::show_insert_properties_static(
                                ui, block_name, position, scale, *rotation, style,
                            );
                        }
                        _ => {
                            ui.label(
                                RichText::new("Properties not available")
                                    .color(theme.text_disabled),
                            );
                        }
                    }
                }
            });
    }

    fn show_line_properties_static(
        ui: &mut Ui,
        entity_id: EntityId,
        start: &mut Point2D,
        end: &mut Point2D,
        style: &mut LineStyle,
        events: &mut Vec<UIEvent>,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Line").color(theme.accent).size(12.0));
            ui.separator();

            // Start point
            ui.label(
                RichText::new("Start Point")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            let mut start_changed = false;
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui
                    .add(egui::DragValue::new(&mut start.x).speed(0.1))
                    .changed()
                {
                    start_changed = true;
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut start.y).speed(0.1))
                    .changed()
                {
                    start_changed = true;
                }
            });
            if start_changed {
                events.push(UIEvent::PropertyChanged(
                    entity_id,
                    PropertyChange::StartPoint(*start),
                ));
            }

            ui.add_space(4.0);

            // End point
            ui.label(
                RichText::new("End Point")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            let mut end_changed = false;
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui
                    .add(egui::DragValue::new(&mut end.x).speed(0.1))
                    .changed()
                {
                    end_changed = true;
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut end.y).speed(0.1))
                    .changed()
                {
                    end_changed = true;
                }
            });
            if end_changed {
                events.push(UIEvent::PropertyChanged(
                    entity_id,
                    PropertyChange::EndPoint(*end),
                ));
            }

            ui.add_space(4.0);

            // Calculated properties
            let length = ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt();
            let angle = (end.y - start.y).atan2(end.x - start.x).to_degrees();

            ui.label(
                RichText::new("Calculated")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label("Length:");
                ui.label(RichText::new(format!("{:.4}", length)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Angle:");
                ui.label(RichText::new(format!("{:.2}°", angle)).monospace());
            });
        });

        Self::show_style_properties_editable(ui, style);
    }

    fn show_circle_properties_static(
        ui: &mut Ui,
        entity_id: EntityId,
        center: &mut Point2D,
        radius: &mut f64,
        style: &mut LineStyle,
        events: &mut Vec<UIEvent>,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Circle").color(theme.accent).size(12.0));
            ui.separator();

            // Center
            ui.label(
                RichText::new("Center")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            let mut center_changed = false;
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui
                    .add(egui::DragValue::new(&mut center.x).speed(0.1))
                    .changed()
                {
                    center_changed = true;
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut center.y).speed(0.1))
                    .changed()
                {
                    center_changed = true;
                }
            });
            if center_changed {
                events.push(UIEvent::PropertyChanged(
                    entity_id,
                    PropertyChange::Position(*center),
                ));
            }

            ui.add_space(4.0);

            // Radius
            ui.horizontal(|ui| {
                ui.label("Radius:");
                if ui
                    .add(
                        egui::DragValue::new(radius)
                            .speed(0.1)
                            .range(0.001..=f64::MAX),
                    )
                    .changed()
                {
                    events.push(UIEvent::PropertyChanged(
                        entity_id,
                        PropertyChange::Radius(*radius),
                    ));
                }
            });

            ui.add_space(4.0);

            // Calculated properties
            let area = std::f64::consts::PI * radius.powi(2);
            let circumference = 2.0 * std::f64::consts::PI * *radius;

            ui.label(
                RichText::new("Calculated")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label("Area:");
                ui.label(RichText::new(format!("{:.4}", area)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Circumference:");
                ui.label(RichText::new(format!("{:.4}", circumference)).monospace());
            });
        });

        Self::show_style_properties_editable(ui, style);
    }

    fn show_arc_properties_static(
        ui: &mut Ui,
        entity_id: EntityId,
        center: &mut Point2D,
        radius: &mut f64,
        start_angle: &mut f64,
        end_angle: &mut f64,
        style: &mut LineStyle,
        events: &mut Vec<UIEvent>,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Arc").color(theme.accent).size(12.0));
            ui.separator();

            // Center
            ui.label(
                RichText::new("Center")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            let mut center_changed = false;
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui
                    .add(egui::DragValue::new(&mut center.x).speed(0.1))
                    .changed()
                {
                    center_changed = true;
                }
                ui.label("Y:");
                if ui
                    .add(egui::DragValue::new(&mut center.y).speed(0.1))
                    .changed()
                {
                    center_changed = true;
                }
            });
            if center_changed {
                events.push(UIEvent::PropertyChanged(
                    entity_id,
                    PropertyChange::Position(*center),
                ));
            }

            ui.add_space(4.0);

            // Radius
            ui.horizontal(|ui| {
                ui.label("Radius:");
                if ui
                    .add(
                        egui::DragValue::new(radius)
                            .speed(0.1)
                            .range(0.001..=f64::MAX),
                    )
                    .changed()
                {
                    events.push(UIEvent::PropertyChanged(
                        entity_id,
                        PropertyChange::Radius(*radius),
                    ));
                }
            });

            // Angles
            ui.horizontal(|ui| {
                ui.label("Start Angle:");
                ui.add(egui::DragValue::new(start_angle).speed(1.0).suffix("°"));
            });
            ui.horizontal(|ui| {
                ui.label("End Angle:");
                ui.add(egui::DragValue::new(end_angle).speed(1.0).suffix("°"));
            });

            ui.add_space(4.0);

            // Calculated properties
            let arc_length = *radius * (*end_angle - *start_angle).abs().to_radians();
            let sweep_angle = (*end_angle - *start_angle).abs();

            ui.label(
                RichText::new("Calculated")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label("Arc Length:");
                ui.label(RichText::new(format!("{:.4}", arc_length)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Sweep:");
                ui.label(RichText::new(format!("{:.2}°", sweep_angle)).monospace());
            });
        });

        Self::show_style_properties_editable(ui, style);
    }

    fn show_polyline_properties_static(
        ui: &mut Ui,
        points: &[Point2D],
        closed: bool,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Polyline").color(theme.accent).size(12.0));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Vertices:");
                ui.label(RichText::new(format!("{}", points.len())).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Closed:");
                ui.label(RichText::new(if closed { "Yes" } else { "No" }).monospace());
            });

            // Calculate total length
            let mut total_length = 0.0;
            for i in 0..points.len() {
                let next = if i + 1 < points.len() {
                    i + 1
                } else if closed {
                    0
                } else {
                    continue;
                };
                let dx = points[next].x - points[i].x;
                let dy = points[next].y - points[i].y;
                total_length += (dx * dx + dy * dy).sqrt();
            }

            ui.horizontal(|ui| {
                ui.label("Total Length:");
                ui.label(RichText::new(format!("{:.4}", total_length)).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_ellipse_properties_static(
        ui: &mut Ui,
        center: &Point2D,
        major_axis: &Point2D,
        ratio: f64,
        start_param: f64,
        end_param: f64,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Ellipse").color(theme.accent).size(12.0));
            ui.separator();

            ui.label(
                RichText::new("Center")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label(format!("X: {:.4}  Y: {:.4}", center.x, center.y));
            });

            let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
            let minor_length = major_length * ratio;

            ui.horizontal(|ui| {
                ui.label("Major Axis:");
                ui.label(RichText::new(format!("{:.4}", major_length)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Minor Axis:");
                ui.label(RichText::new(format!("{:.4}", minor_length)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Ratio:");
                ui.label(RichText::new(format!("{:.4}", ratio)).monospace());
            });

            if (start_param - 0.0).abs() > 0.001
                || (end_param - std::f64::consts::TAU).abs() > 0.001
            {
                ui.horizontal(|ui| {
                    ui.label("Start Param:");
                    ui.label(RichText::new(format!("{:.4}", start_param)).monospace());
                });
                ui.horizontal(|ui| {
                    ui.label("End Param:");
                    ui.label(RichText::new(format!("{:.4}", end_param)).monospace());
                });
            }
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_text_properties_static(
        ui: &mut Ui,
        position: &Point2D,
        height: &f64,
        content: &str,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Text").color(theme.accent).size(12.0));
            ui.separator();

            ui.label(
                RichText::new("Position")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label(format!("X: {:.4}  Y: {:.4}", position.x, position.y));
            });

            ui.horizontal(|ui| {
                ui.label("Height:");
                ui.label(RichText::new(format!("{:.4}", height)).monospace());
            });

            ui.label(
                RichText::new("Content")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.label(RichText::new(content).monospace());
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_point_properties_static(ui: &mut Ui, position: &Point2D, style: &LineStyle) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Point").color(theme.accent).size(12.0));
            ui.separator();

            ui.label(
                RichText::new("Position")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label("X:");
                ui.label(RichText::new(format!("{:.4}", position.x)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Y:");
                ui.label(RichText::new(format!("{:.4}", position.y)).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_spline_properties_static(
        ui: &mut Ui,
        control_points: &[Point2D],
        degree: u32,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Spline").color(theme.accent).size(12.0));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Degree:");
                ui.label(RichText::new(format!("{}", degree)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Control Points:");
                ui.label(RichText::new(format!("{}", control_points.len())).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_hatch_properties_static(
        ui: &mut Ui,
        pattern_name: &str,
        scale: f64,
        angle: f64,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Hatch").color(theme.accent).size(12.0));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Pattern:");
                ui.label(RichText::new(pattern_name).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Scale:");
                ui.label(RichText::new(format!("{:.4}", scale)).monospace());
            });
            ui.horizontal(|ui| {
                ui.label("Angle:");
                ui.label(RichText::new(format!("{:.2}°", angle)).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_dimension_properties_static(
        ui: &mut Ui,
        dim_type: &hycad_core_types::DimensionType,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Dimension").color(theme.accent).size(12.0));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Type:");
                ui.label(RichText::new(format!("{:?}", dim_type)).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_insert_properties_static(
        ui: &mut Ui,
        block_name: &str,
        position: &Point2D,
        scale: &Point2D,
        rotation: f64,
        style: &LineStyle,
    ) {
        let theme = current_theme();

        ui.group(|ui| {
            ui.label(RichText::new("Block Insert").color(theme.accent).size(12.0));
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Block:");
                ui.label(RichText::new(block_name).monospace());
            });

            ui.label(
                RichText::new("Position")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label(format!("X: {:.4}  Y: {:.4}", position.x, position.y));
            });

            ui.label(
                RichText::new("Scale")
                    .color(theme.text_secondary)
                    .size(11.0),
            );
            ui.horizontal(|ui| {
                ui.label(format!("X: {:.4}  Y: {:.4}", scale.x, scale.y));
            });

            ui.horizontal(|ui| {
                ui.label("Rotation:");
                ui.label(RichText::new(format!("{:.2}°", rotation)).monospace());
            });
        });

        Self::show_style_properties_readonly_static(ui, style);
    }

    fn show_style_properties_editable(ui: &mut Ui, style: &mut LineStyle) {
        let theme = current_theme();

        ui.add_space(4.0);
        ui.group(|ui| {
            ui.label(
                RichText::new("Style")
                    .color(theme.text_secondary)
                    .size(11.0),
            );

            ui.horizontal(|ui| {
                ui.label("Width:");
                ui.add(
                    egui::DragValue::new(&mut style.width)
                        .speed(0.1)
                        .range(0.1..=10.0),
                );
            });

            ui.horizontal(|ui| {
                ui.label("Color:");
                ColorSwatch::new(style.color)
                    .with_size(Vec2::new(20.0, 20.0))
                    .show(ui);

                let color_text = match &style.color {
                    Color::Index(idx) => format!("ACI {}", idx),
                    Color::Rgb(r, g, b) => format!("RGB({},{},{})", r, g, b),
                    Color::Rgba(r, g, b, _) => format!("RGB({},{},{})", r, g, b),
                    Color::ByLayer => "ByLayer".to_string(),
                    Color::ByBlock => "ByBlock".to_string(),
                };
                ui.label(
                    RichText::new(color_text)
                        .size(10.0)
                        .color(theme.text_secondary),
                );
            });

            // Color picker
            let mut color_picker = ColorPicker::new(style.color);
            if let Some(new_color) = color_picker.show(ui) {
                style.color = new_color;
            }
        });
    }

    fn show_style_properties_readonly_static(ui: &mut Ui, style: &LineStyle) {
        let theme = current_theme();

        ui.add_space(4.0);
        ui.group(|ui| {
            ui.label(
                RichText::new("Style")
                    .color(theme.text_secondary)
                    .size(11.0),
            );

            ui.horizontal(|ui| {
                ui.label("Width:");
                ui.label(RichText::new(format!("{:.2}", style.width)).monospace());
            });

            ui.horizontal(|ui| {
                ui.label("Color:");
                ColorSwatch::new(style.color)
                    .with_size(Vec2::new(20.0, 20.0))
                    .show(ui);
            });
        });
    }

    fn show_multiple_entity_properties(&mut self, ui: &mut Ui, _events: &mut Vec<UIEvent>) {
        let theme = current_theme();
        let stats = SelectionStats::from_selection(&self.selected_entities);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Summary
                ui.group(|ui| {
                    ui.label(
                        RichText::new("Selection Summary")
                            .color(theme.accent)
                            .size(12.0),
                    );
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label("Total:");
                        ui.label(
                            RichText::new(format!("{} entities", stats.total_count)).monospace(),
                        );
                    });
                });

                ui.add_space(4.0);

                // By type
                if !stats.by_type.is_empty() {
                    ui.group(|ui| {
                        ui.label(
                            RichText::new("By Type")
                                .color(theme.text_secondary)
                                .size(11.0),
                        );

                        let mut types: Vec<_> = stats.by_type.iter().collect();
                        types.sort_by(|a, b| b.1.cmp(a.1));

                        for (type_name, count) in types {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}:", type_name));
                                ui.label(RichText::new(format!("{}", count)).monospace());
                            });
                        }
                    });
                }

                ui.add_space(4.0);

                // By layer
                if !stats.by_layer.is_empty() {
                    ui.group(|ui| {
                        ui.label(
                            RichText::new("By Layer")
                                .color(theme.text_secondary)
                                .size(11.0),
                        );

                        let mut layers: Vec<_> = stats.by_layer.iter().collect();
                        layers.sort_by(|a, b| b.1.cmp(a.1));

                        for (layer_name, count) in layers {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}:", layer_name));
                                ui.label(RichText::new(format!("{}", count)).monospace());
                            });
                        }
                    });
                }
            });
    }

    // Public API methods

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
            SelectionMode::Multiple | SelectionMode::Rectangle => {
                if !self
                    .selected_entities
                    .iter()
                    .any(|s| s.entity_id == entity_id)
                {
                    self.selected_entities.push(selection);
                }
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

    pub fn get_selection_count(&self) -> usize {
        self.selected_entities.len()
    }

    pub fn get_selection_stats(&self) -> SelectionStats {
        SelectionStats::from_selection(&self.selected_entities)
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

    pub fn selection_mode(&self) -> SelectionMode {
        self.selection_mode
    }

    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.selection_mode = mode;
    }
}

impl Default for PropertyPanel {
    fn default() -> Self {
        Self::new()
    }
}

// Extension trait for Entity to get type name
trait EntityTypeName {
    fn type_name(&self) -> String;
}

impl EntityTypeName for Entity {
    fn type_name(&self) -> String {
        match self {
            Entity::Line { .. } => "Line".to_string(),
            Entity::Circle { .. } => "Circle".to_string(),
            Entity::Arc { .. } => "Arc".to_string(),
            Entity::Polyline { .. } => "Polyline".to_string(),
            Entity::Ellipse { .. } => "Ellipse".to_string(),
            Entity::Text { .. } => "Text".to_string(),
            Entity::Point { .. } => "Point".to_string(),
            Entity::Spline { .. } => "Spline".to_string(),
            Entity::Hatch { .. } => "Hatch".to_string(),
            Entity::Dimension { .. } => "Dimension".to_string(),
            Entity::Insert { .. } => "Insert".to_string(),
            Entity::ConstructionLine { .. } => "XLine".to_string(),
            Entity::Ray { .. } => "Ray".to_string(),
            Entity::Solid { .. } => "Solid".to_string(),
            Entity::Leader { .. } => "Leader".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_property_panel_creation() {
        let panel = PropertyPanel::new();
        assert!(panel.selected_entities.is_empty());
        assert_eq!(panel.selection_mode, SelectionMode::Single);
    }

    #[test]
    fn test_add_selection_single_mode() {
        let mut panel = PropertyPanel::new();
        panel.set_selection_mode(SelectionMode::Single);

        let id1 = EntityId::nil();
        let id2 = EntityId::nil();

        let entity1 = Entity::Line {
            id: id1,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity2 = Entity::Circle {
            id: id2,
            center: Point2D::new(5.0, 5.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        panel.add_selection(id1, entity1, "0".to_string());
        assert_eq!(panel.get_selection_count(), 1);

        panel.add_selection(id2, entity2, "0".to_string());
        assert_eq!(panel.get_selection_count(), 1); // Should replace in single mode
    }

    #[test]
    fn test_add_selection_multiple_mode() {
        let mut panel = PropertyPanel::new();
        panel.set_selection_mode(SelectionMode::Multiple);

        let id1 = EntityId::nil();
        let id2 = EntityId::max();

        let entity1 = Entity::Line {
            id: id1,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity2 = Entity::Circle {
            id: id2,
            center: Point2D::new(5.0, 5.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        panel.add_selection(id1, entity1, "0".to_string());
        panel.add_selection(id2, entity2, "0".to_string());
        assert_eq!(panel.get_selection_count(), 2);
    }

    #[test]
    fn test_selection_stats() {
        let mut panel = PropertyPanel::new();
        panel.set_selection_mode(SelectionMode::Multiple);

        let id1 = EntityId::nil();
        let id2 = EntityId::max();
        let id3 = EntityId::from_u128(12345);

        let entity1 = Entity::Line {
            id: id1,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "Layer1".to_string(),
        };
        let entity2 = Entity::Line {
            id: id2,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(5.0, 5.0),
            style: LineStyle::default(),
            layer: "Layer1".to_string(),
        };
        let entity3 = Entity::Circle {
            id: id3,
            center: Point2D::new(5.0, 5.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "Layer2".to_string(),
        };

        panel.add_selection(id1, entity1, "Layer1".to_string());
        panel.add_selection(id2, entity2, "Layer1".to_string());
        panel.add_selection(id3, entity3, "Layer2".to_string());

        let stats = panel.get_selection_stats();
        assert_eq!(stats.total_count, 3);
        assert_eq!(stats.by_type.get("Line"), Some(&2));
        assert_eq!(stats.by_type.get("Circle"), Some(&1));
        assert_eq!(stats.by_layer.get("Layer1"), Some(&2));
        assert_eq!(stats.by_layer.get("Layer2"), Some(&1));
    }

    #[test]
    fn test_clear_selection() {
        let mut panel = PropertyPanel::new();
        panel.set_selection_mode(SelectionMode::Multiple);

        let id = EntityId::nil();
        let entity = Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        panel.add_selection(id, entity, "0".to_string());
        assert_eq!(panel.get_selection_count(), 1);

        panel.clear_selection();
        assert_eq!(panel.get_selection_count(), 0);
    }
}
