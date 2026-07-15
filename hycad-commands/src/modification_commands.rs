use crate::{
    Command, CommandError, CommandFactory, Entity, EntityId, GeometryDelta, HatchBoundaryPath,
    Point2D, SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;

/// Command for copying entities (single or multiple copies)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyCommand {
    pub entity_ids: Vec<EntityId>,
    pub offset: Point2D,
    pub count: usize,
    original_entities: HashMap<EntityId, Entity>,
    new_entity_ids: Vec<EntityId>,
}

impl CopyCommand {
    pub fn new(entity_ids: Vec<EntityId>, offset: Point2D, count: usize) -> Self {
        Self {
            entity_ids,
            offset,
            count: count.max(1),
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn single(entity_id: EntityId, offset: Point2D) -> Self {
        Self::new(vec![entity_id], offset, 1)
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        if self.new_entity_ids.is_empty() {
            for _entity_id in &self.entity_ids {
                for _ in 0..self.count {
                    self.new_entity_ids.push(uuid::Uuid::new_v4());
                }
            }
        }
        self
    }

    fn copy_entity_with_id(
        &self,
        entity: &Entity,
        offset_multiplier: f64,
        new_id: EntityId,
    ) -> Entity {
        let offset_x = self.offset.x * offset_multiplier;
        let offset_y = self.offset.y * offset_multiplier;

        match entity {
            Entity::Line {
                start,
                end,
                style,
                layer,
                ..
            } => Entity::Line {
                id: new_id,
                start: Point2D::new(start.x + offset_x, start.y + offset_y),
                end: Point2D::new(end.x + offset_x, end.y + offset_y),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                center,
                radius,
                style,
                layer,
                ..
            } => Entity::Circle {
                id: new_id,
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
                radius: *radius,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => Entity::Arc {
                id: new_id,
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
                radius: *radius,
                start_angle: *start_angle,
                end_angle: *end_angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                layer,
                ..
            } => {
                let new_points = points
                    .iter()
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                    .collect();
                Entity::Polyline {
                    id: new_id,
                    points: new_points,
                    bulges: bulges.clone(),
                    closed: *closed,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => Entity::Ellipse {
                id: new_id,
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
                major_axis: major_axis.clone(),
                minor_axis_ratio: *minor_axis_ratio,
                start_angle: *start_angle,
                end_angle: *end_angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Text {
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
                ..
            } => Entity::Text {
                id: new_id,
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
                content: content.clone(),
                height: *height,
                rotation: *rotation,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                position,
                style,
                layer,
                ..
            } => Entity::Point {
                id: new_id,
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Spline {
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                layer,
                ..
            } => {
                let new_points = control_points
                    .iter()
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                    .collect();
                Entity::Spline {
                    id: new_id,
                    control_points: new_points,
                    degree: *degree,
                    closed: *closed,
                    knots: knots.clone(),
                    weights: weights.clone(),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Hatch {
                boundary_paths,
                boundary_semantics,
                fill_rule,
                pattern_name,
                solid_fill,
                associative,
                pattern_type,
                pattern_angle,
                pattern_scale,
                pattern_double,
                style,
                layer,
                ..
            } => {
                let new_paths = boundary_paths
                    .iter()
                    .map(|path| match path {
                        HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => HatchBoundaryPath::Polyline {
                            vertices: vertices
                                .iter()
                                .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                                .collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        HatchBoundaryPath::Edges(edges) => {
                            // For now, just clone edges (proper offset would need edge-specific handling)
                            HatchBoundaryPath::Edges(edges.clone())
                        }
                    })
                    .collect();
                Entity::Hatch {
                    id: new_id,
                    boundary_paths: new_paths,
                    boundary_semantics: boundary_semantics.clone(),
                    fill_rule: *fill_rule,
                    pattern_name: pattern_name.clone(),
                    solid_fill: *solid_fill,
                    associative: *associative,
                    pattern_type: *pattern_type,
                    pattern_angle: *pattern_angle,
                    pattern_scale: *pattern_scale,
                    pattern_double: *pattern_double,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Dimension {
                dimension_type,
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                text_rotation,
                dimension_style,
                measurement,
                style,
                layer,
                ..
            } => Entity::Dimension {
                id: new_id,
                dimension_type: *dimension_type,
                geometry_block: None,
                definition_point: Point2D::new(
                    definition_point.x + offset_x,
                    definition_point.y + offset_y,
                ),
                text_midpoint: Point2D::new(text_midpoint.x + offset_x, text_midpoint.y + offset_y),
                definition_point_1: definition_point_1
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y)),
                definition_point_2: definition_point_2
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y)),
                definition_point_3: definition_point_3
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y)),
                text: text.clone(),
                text_rotation: *text_rotation,
                dimension_style: dimension_style.clone(),
                measurement: *measurement,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Insert {
                block_name,
                position,
                scale,
                rotation,
                style,
                layer,
                attributes,
                ..
            } => Entity::Insert {
                id: new_id,
                block_name: block_name.clone(),
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
                scale: *scale,
                rotation: *rotation,
                style: style.clone(),
                layer: layer.clone(),
                attributes: attributes.clone(),
            },
            Entity::ConstructionLine {
                position,
                direction,
                style,
                layer,
                ..
            } => Entity::ConstructionLine {
                id: new_id,
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
                direction: *direction,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Ray {
                start,
                direction,
                style,
                layer,
                ..
            } => Entity::Ray {
                id: new_id,
                start: Point2D::new(start.x + offset_x, start.y + offset_y),
                direction: *direction,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                style,
                layer,
                ..
            } => Entity::Solid {
                id: new_id,
                point1: Point2D::new(point1.x + offset_x, point1.y + offset_y),
                point2: Point2D::new(point2.x + offset_x, point2.y + offset_y),
                point3: Point2D::new(point3.x + offset_x, point3.y + offset_y),
                point4: Point2D::new(point4.x + offset_x, point4.y + offset_y),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Leader {
                vertices,
                arrow_type,
                arrow_size,
                annotation_text,
                annotation_position,
                style,
                layer,
                ..
            } => {
                let new_vertices = vertices
                    .iter()
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                    .collect();
                Entity::Leader {
                    id: new_id,
                    vertices: new_vertices,
                    arrow_type: *arrow_type,
                    arrow_size: *arrow_size,
                    annotation_text: annotation_text.clone(),
                    annotation_position: annotation_position
                        .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y)),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
        }
    }
}

impl Command for CopyCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for copy".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        let expected_count = self.entity_ids.len().saturating_mul(self.count);
        if self.new_entity_ids.len() != expected_count {
            return Err(CommandError::ExecutionFailed(format!(
                "Copy command ID mismatch: expected {}, got {}",
                expected_count,
                self.new_entity_ids.len()
            )));
        }

        let mut id_index = 0;
        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                for i in 1..=self.count {
                    let new_id = self.new_entity_ids[id_index];
                    id_index += 1;
                    let copied_entity = self.copy_entity_with_id(original_entity, i as f64, new_id);
                    delta.add_entity(copied_entity);
                }
            } else {
                return Err(CommandError::ExecutionFailed(format!(
                    "Original entity not found for ID: {:?}",
                    entity_id
                )));
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for entity_id in &self.new_entity_ids {
            delta.remove_entity(*entity_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.count == 1 {
            if self.entity_ids.len() == 1 {
                format!(
                    "Copy entity by ({:.2}, {:.2})",
                    self.offset.x, self.offset.y
                )
            } else {
                format!(
                    "Copy {} entities by ({:.2}, {:.2})",
                    self.entity_ids.len(),
                    self.offset.x,
                    self.offset.y
                )
            }
        } else {
            format!(
                "Copy {} entities {} times",
                self.entity_ids.len(),
                self.count
            )
        }
    }

    fn command_type(&self) -> &'static str {
        "copy"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for copy".to_string(),
            ));
        }

        if self.count == 0 {
            return Err(CommandError::ValidationFailed(
                "Copy count must be at least 1".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for rotating entities around a point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotateCommand {
    pub entity_ids: Vec<EntityId>,
    pub center: Point2D,
    pub angle: f64,
    pub reference_angle: Option<f64>,
    original_entities: HashMap<EntityId, Entity>,
}

impl RotateCommand {
    pub fn new(entity_ids: Vec<EntityId>, center: Point2D, angle: f64) -> Self {
        Self {
            entity_ids,
            center,
            angle,
            reference_angle: None,
            original_entities: HashMap::new(),
        }
    }

    pub fn with_reference_angle(mut self, reference_angle: f64) -> Self {
        self.reference_angle = Some(reference_angle);
        self
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn rotate_point(&self, point: &Point2D) -> Point2D {
        let angle = if let Some(ref_angle) = self.reference_angle {
            self.angle - ref_angle
        } else {
            self.angle
        };

        let cos_a = angle.cos();
        let sin_a = angle.sin();

        let dx = point.x - self.center.x;
        let dy = point.y - self.center.y;

        Point2D::new(
            self.center.x + dx * cos_a - dy * sin_a,
            self.center.y + dx * sin_a + dy * cos_a,
        )
    }

    fn rotate_entity(&self, entity: &Entity) -> Entity {
        let angle = if let Some(ref_angle) = self.reference_angle {
            self.angle - ref_angle
        } else {
            self.angle
        };

        match entity {
            Entity::Line {
                id,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: *id,
                start: self.rotate_point(start),
                end: self.rotate_point(end),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                id,
                center,
                radius,
                style,
                layer,
            } => Entity::Circle {
                id: *id,
                center: self.rotate_point(center),
                radius: *radius,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                id,
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
            } => Entity::Arc {
                id: *id,
                center: self.rotate_point(center),
                radius: *radius,
                start_angle: start_angle + angle,
                end_angle: end_angle + angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                id,
                points,
                bulges,
                closed,
                style,
                layer,
            } => {
                let new_points = points.iter().map(|p| self.rotate_point(p)).collect();
                Entity::Polyline {
                    id: *id,
                    points: new_points,
                    bulges: bulges.clone(),
                    closed: *closed,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ellipse {
                id,
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
            } => {
                let rotated_major = self.rotate_point(&Point2D::new(
                    center.x + major_axis.x,
                    center.y + major_axis.y,
                ));
                Entity::Ellipse {
                    id: *id,
                    center: self.rotate_point(center),
                    major_axis: Point2D::new(
                        rotated_major.x - self.rotate_point(center).x,
                        rotated_major.y - self.rotate_point(center).y,
                    ),
                    minor_axis_ratio: *minor_axis_ratio,
                    start_angle: start_angle + angle,
                    end_angle: end_angle + angle,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Text {
                id,
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
            } => Entity::Text {
                id: *id,
                position: self.rotate_point(position),
                content: content.clone(),
                height: *height,
                rotation: rotation + angle,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                id,
                position,
                style,
                layer,
            } => Entity::Point {
                id: *id,
                position: self.rotate_point(position),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Spline {
                id,
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                layer,
            } => {
                let new_points = control_points
                    .iter()
                    .map(|p| self.rotate_point(p))
                    .collect();
                Entity::Spline {
                    id: *id,
                    control_points: new_points,
                    degree: *degree,
                    closed: *closed,
                    knots: knots.clone(),
                    weights: weights.clone(),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Hatch {
                id,
                boundary_paths,
                boundary_semantics,
                fill_rule,
                pattern_name,
                solid_fill,
                associative,
                pattern_type,
                pattern_angle,
                pattern_scale,
                pattern_double,
                style,
                layer,
            } => {
                let new_paths = boundary_paths
                    .iter()
                    .map(|path| match path {
                        HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => HatchBoundaryPath::Polyline {
                            vertices: vertices.iter().map(|p| self.rotate_point(p)).collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        HatchBoundaryPath::Edges(edges) => HatchBoundaryPath::Edges(edges.clone()),
                    })
                    .collect();
                Entity::Hatch {
                    id: *id,
                    boundary_paths: new_paths,
                    boundary_semantics: boundary_semantics.clone(),
                    fill_rule: *fill_rule,
                    pattern_name: pattern_name.clone(),
                    solid_fill: *solid_fill,
                    associative: *associative,
                    pattern_type: *pattern_type,
                    pattern_angle: *pattern_angle,
                    pattern_scale: *pattern_scale,
                    pattern_double: *pattern_double,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Dimension {
                id,
                dimension_type,
                geometry_block: _,
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                text_rotation,
                dimension_style,
                measurement,
                style,
                layer,
            } => Entity::Dimension {
                id: *id,
                dimension_type: *dimension_type,
                geometry_block: None,
                definition_point: self.rotate_point(definition_point),
                text_midpoint: self.rotate_point(text_midpoint),
                definition_point_1: definition_point_1.map(|p| self.rotate_point(&p)),
                definition_point_2: definition_point_2.map(|p| self.rotate_point(&p)),
                definition_point_3: definition_point_3.map(|p| self.rotate_point(&p)),
                text: text.clone(),
                text_rotation: *text_rotation,
                dimension_style: dimension_style.clone(),
                measurement: *measurement,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Insert {
                id,
                block_name,
                position,
                scale,
                rotation,
                style,
                layer,
                attributes,
            } => Entity::Insert {
                id: *id,
                block_name: block_name.clone(),
                position: self.rotate_point(position),
                scale: *scale,
                rotation: rotation + angle,
                style: style.clone(),
                layer: layer.clone(),
                attributes: attributes.clone(),
            },
            Entity::ConstructionLine {
                id,
                position,
                direction,
                style,
                layer,
            } => {
                let rotated_dir_point = self.rotate_point(&Point2D::new(
                    position.x + direction.x,
                    position.y + direction.y,
                ));
                let rotated_pos = self.rotate_point(position);
                Entity::ConstructionLine {
                    id: *id,
                    position: rotated_pos,
                    direction: Point2D::new(
                        rotated_dir_point.x - rotated_pos.x,
                        rotated_dir_point.y - rotated_pos.y,
                    ),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ray {
                id,
                start,
                direction,
                style,
                layer,
            } => {
                let rotated_dir_point =
                    self.rotate_point(&Point2D::new(start.x + direction.x, start.y + direction.y));
                let rotated_start = self.rotate_point(start);
                Entity::Ray {
                    id: *id,
                    start: rotated_start,
                    direction: Point2D::new(
                        rotated_dir_point.x - rotated_start.x,
                        rotated_dir_point.y - rotated_start.y,
                    ),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Solid {
                id,
                point1,
                point2,
                point3,
                point4,
                style,
                layer,
            } => Entity::Solid {
                id: *id,
                point1: self.rotate_point(point1),
                point2: self.rotate_point(point2),
                point3: self.rotate_point(point3),
                point4: self.rotate_point(point4),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Leader {
                id,
                vertices,
                arrow_type,
                arrow_size,
                annotation_text,
                annotation_position,
                style,
                layer,
            } => {
                let new_vertices = vertices.iter().map(|p| self.rotate_point(p)).collect();
                Entity::Leader {
                    id: *id,
                    vertices: new_vertices,
                    arrow_type: *arrow_type,
                    arrow_size: *arrow_size,
                    annotation_text: annotation_text.clone(),
                    annotation_position: annotation_position.map(|p| self.rotate_point(&p)),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
        }
    }
}

impl Command for RotateCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for rotation".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                let rotated_entity = self.rotate_entity(original_entity);
                delta.modify_entity(*entity_id, rotated_entity);
            } else {
                return Err(CommandError::ExecutionFailed(format!(
                    "Original entity not found for ID: {:?}",
                    entity_id
                )));
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for (entity_id, original_entity) in &self.original_entities {
            delta.modify_entity(*entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        let angle_deg = self.angle.to_degrees();
        if self.entity_ids.len() == 1 {
            format!("Rotate entity by {:.2}°", angle_deg)
        } else {
            format!(
                "Rotate {} entities by {:.2}°",
                self.entity_ids.len(),
                angle_deg
            )
        }
    }

    fn command_type(&self) -> &'static str {
        "rotate"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for rotation".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for scaling entities relative to a base point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScaleCommand {
    pub entity_ids: Vec<EntityId>,
    pub base_point: Point2D,
    pub scale_factor: f64,
    pub reference_length: Option<(f64, f64)>,
    original_entities: HashMap<EntityId, Entity>,
}

impl ScaleCommand {
    pub fn new(entity_ids: Vec<EntityId>, base_point: Point2D, scale_factor: f64) -> Self {
        Self {
            entity_ids,
            base_point,
            scale_factor,
            reference_length: None,
            original_entities: HashMap::new(),
        }
    }

    pub fn with_reference_length(mut self, current_length: f64, new_length: f64) -> Self {
        self.reference_length = Some((current_length, new_length));
        self.scale_factor = new_length / current_length;
        self
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn scale_point(&self, point: &Point2D) -> Point2D {
        let dx = point.x - self.base_point.x;
        let dy = point.y - self.base_point.y;

        Point2D::new(
            self.base_point.x + dx * self.scale_factor,
            self.base_point.y + dy * self.scale_factor,
        )
    }

    fn scale_entity(&self, entity: &Entity) -> Entity {
        match entity {
            Entity::Line {
                id,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: *id,
                start: self.scale_point(start),
                end: self.scale_point(end),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                id,
                center,
                radius,
                style,
                layer,
            } => Entity::Circle {
                id: *id,
                center: self.scale_point(center),
                radius: radius * self.scale_factor,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                id,
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
            } => Entity::Arc {
                id: *id,
                center: self.scale_point(center),
                radius: radius * self.scale_factor,
                start_angle: *start_angle,
                end_angle: *end_angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                id,
                points,
                bulges,
                closed,
                style,
                layer,
            } => {
                let new_points = points.iter().map(|p| self.scale_point(p)).collect();
                Entity::Polyline {
                    id: *id,
                    points: new_points,
                    bulges: bulges.clone(),
                    closed: *closed,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ellipse {
                id,
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
            } => Entity::Ellipse {
                id: *id,
                center: self.scale_point(center),
                major_axis: Point2D::new(
                    major_axis.x * self.scale_factor,
                    major_axis.y * self.scale_factor,
                ),
                minor_axis_ratio: *minor_axis_ratio,
                start_angle: *start_angle,
                end_angle: *end_angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Text {
                id,
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
            } => Entity::Text {
                id: *id,
                position: self.scale_point(position),
                content: content.clone(),
                height: height * self.scale_factor,
                rotation: *rotation,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                id,
                position,
                style,
                layer,
            } => Entity::Point {
                id: *id,
                position: self.scale_point(position),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Spline {
                id,
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                layer,
            } => {
                let new_points = control_points.iter().map(|p| self.scale_point(p)).collect();
                Entity::Spline {
                    id: *id,
                    control_points: new_points,
                    degree: *degree,
                    closed: *closed,
                    knots: knots.clone(),
                    weights: weights.clone(),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Hatch {
                id,
                boundary_paths,
                boundary_semantics,
                fill_rule,
                pattern_name,
                solid_fill,
                associative,
                pattern_type,
                pattern_angle,
                pattern_scale,
                pattern_double,
                style,
                layer,
            } => {
                let new_paths = boundary_paths
                    .iter()
                    .map(|path| match path {
                        HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => HatchBoundaryPath::Polyline {
                            vertices: vertices.iter().map(|p| self.scale_point(p)).collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        HatchBoundaryPath::Edges(edges) => HatchBoundaryPath::Edges(edges.clone()),
                    })
                    .collect();
                Entity::Hatch {
                    id: *id,
                    boundary_paths: new_paths,
                    boundary_semantics: boundary_semantics.clone(),
                    fill_rule: *fill_rule,
                    pattern_name: pattern_name.clone(),
                    solid_fill: *solid_fill,
                    associative: *associative,
                    pattern_type: *pattern_type,
                    pattern_angle: *pattern_angle,
                    pattern_scale: pattern_scale * self.scale_factor,
                    pattern_double: *pattern_double,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Dimension {
                id,
                dimension_type,
                geometry_block: _,
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                text_rotation,
                dimension_style,
                measurement,
                style,
                layer,
            } => Entity::Dimension {
                id: *id,
                dimension_type: *dimension_type,
                geometry_block: None,
                definition_point: self.scale_point(definition_point),
                text_midpoint: self.scale_point(text_midpoint),
                definition_point_1: definition_point_1.map(|p| self.scale_point(&p)),
                definition_point_2: definition_point_2.map(|p| self.scale_point(&p)),
                definition_point_3: definition_point_3.map(|p| self.scale_point(&p)),
                text: text.clone(),
                text_rotation: *text_rotation,
                dimension_style: dimension_style.clone(),
                measurement: measurement * self.scale_factor,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Insert {
                id,
                block_name,
                position,
                scale,
                rotation,
                style,
                layer,
                attributes,
            } => Entity::Insert {
                id: *id,
                block_name: block_name.clone(),
                position: self.scale_point(position),
                scale: Point2D::new(scale.x * self.scale_factor, scale.y * self.scale_factor),
                rotation: *rotation,
                style: style.clone(),
                layer: layer.clone(),
                attributes: attributes.clone(),
            },
            Entity::ConstructionLine {
                id,
                position,
                direction,
                style,
                layer,
            } => Entity::ConstructionLine {
                id: *id,
                position: self.scale_point(position),
                direction: *direction,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Ray {
                id,
                start,
                direction,
                style,
                layer,
            } => Entity::Ray {
                id: *id,
                start: self.scale_point(start),
                direction: *direction,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Solid {
                id,
                point1,
                point2,
                point3,
                point4,
                style,
                layer,
            } => Entity::Solid {
                id: *id,
                point1: self.scale_point(point1),
                point2: self.scale_point(point2),
                point3: self.scale_point(point3),
                point4: self.scale_point(point4),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Leader {
                id,
                vertices,
                arrow_type,
                arrow_size,
                annotation_text,
                annotation_position,
                style,
                layer,
            } => {
                let new_vertices = vertices.iter().map(|p| self.scale_point(p)).collect();
                Entity::Leader {
                    id: *id,
                    vertices: new_vertices,
                    arrow_type: *arrow_type,
                    arrow_size: arrow_size * self.scale_factor,
                    annotation_text: annotation_text.clone(),
                    annotation_position: annotation_position.map(|p| self.scale_point(&p)),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
        }
    }
}

impl Command for ScaleCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for scaling".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                let scaled_entity = self.scale_entity(original_entity);
                delta.modify_entity(*entity_id, scaled_entity);
            } else {
                return Err(CommandError::ExecutionFailed(format!(
                    "Original entity not found for ID: {:?}",
                    entity_id
                )));
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for (entity_id, original_entity) in &self.original_entities {
            delta.modify_entity(*entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.entity_ids.len() == 1 {
            format!("Scale entity by {:.2}x", self.scale_factor)
        } else {
            format!(
                "Scale {} entities by {:.2}x",
                self.entity_ids.len(),
                self.scale_factor
            )
        }
    }

    fn command_type(&self) -> &'static str {
        "scale"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for scaling".to_string(),
            ));
        }

        if self.scale_factor <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Scale factor must be positive".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for mirroring entities across a line
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorCommand {
    pub entity_ids: Vec<EntityId>,
    pub mirror_line_start: Point2D,
    pub mirror_line_end: Point2D,
    pub copy: bool,
    original_entities: HashMap<EntityId, Entity>,
    new_entity_ids: Vec<EntityId>,
}

impl MirrorCommand {
    pub fn new(
        entity_ids: Vec<EntityId>,
        mirror_line_start: Point2D,
        mirror_line_end: Point2D,
        copy: bool,
    ) -> Self {
        Self {
            entity_ids,
            mirror_line_start,
            mirror_line_end,
            copy,
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn mirror_point(&self, point: &Point2D) -> Point2D {
        let dx = self.mirror_line_end.x - self.mirror_line_start.x;
        let dy = self.mirror_line_end.y - self.mirror_line_start.y;
        let length_sq = dx * dx + dy * dy;

        if length_sq == 0.0 {
            return *point;
        }

        let t = ((point.x - self.mirror_line_start.x) * dx
            + (point.y - self.mirror_line_start.y) * dy)
            / length_sq;

        let closest_x = self.mirror_line_start.x + t * dx;
        let closest_y = self.mirror_line_start.y + t * dy;

        Point2D::new(2.0 * closest_x - point.x, 2.0 * closest_y - point.y)
    }

    fn mirror_entity_with_id(&self, entity: &Entity, id: EntityId) -> Entity {
        match entity {
            Entity::Line {
                start,
                end,
                style,
                layer,
                ..
            } => Entity::Line {
                id,
                start: self.mirror_point(start),
                end: self.mirror_point(end),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                center,
                radius,
                style,
                layer,
                ..
            } => Entity::Circle {
                id,
                center: self.mirror_point(center),
                radius: *radius,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => {
                let mirrored_center = self.mirror_point(center);
                let dx = self.mirror_line_end.x - self.mirror_line_start.x;
                let dy = self.mirror_line_end.y - self.mirror_line_start.y;
                let mirror_angle = dy.atan2(dx);

                Entity::Arc {
                    id,
                    center: mirrored_center,
                    radius: *radius,
                    start_angle: 2.0 * mirror_angle - end_angle,
                    end_angle: 2.0 * mirror_angle - start_angle,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                layer,
                ..
            } => {
                let new_points = points.iter().map(|p| self.mirror_point(p)).collect();
                Entity::Polyline {
                    id,
                    points: new_points,
                    bulges: bulges.clone(),
                    closed: *closed,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => {
                let mirrored_center = self.mirror_point(center);
                let major_end = Point2D::new(center.x + major_axis.x, center.y + major_axis.y);
                let mirrored_major_end = self.mirror_point(&major_end);

                Entity::Ellipse {
                    id,
                    center: mirrored_center,
                    major_axis: Point2D::new(
                        mirrored_major_end.x - mirrored_center.x,
                        mirrored_major_end.y - mirrored_center.y,
                    ),
                    minor_axis_ratio: *minor_axis_ratio,
                    start_angle: *start_angle,
                    end_angle: *end_angle,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Text {
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
                ..
            } => {
                let dx = self.mirror_line_end.x - self.mirror_line_start.x;
                let dy = self.mirror_line_end.y - self.mirror_line_start.y;
                let mirror_angle = dy.atan2(dx);

                Entity::Text {
                    id,
                    position: self.mirror_point(position),
                    content: content.clone(),
                    height: *height,
                    rotation: 2.0 * mirror_angle - rotation,
                    style: style.clone(),
                    layer: layer.clone(),
                    text_style: text_style.clone(),
                }
            }
            Entity::Point {
                position,
                style,
                layer,
                ..
            } => Entity::Point {
                id,
                position: self.mirror_point(position),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Spline {
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                layer,
                ..
            } => {
                let new_points = control_points
                    .iter()
                    .map(|p| self.mirror_point(p))
                    .collect();
                Entity::Spline {
                    id,
                    control_points: new_points,
                    degree: *degree,
                    closed: *closed,
                    knots: knots.clone(),
                    weights: weights.clone(),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Hatch {
                boundary_paths,
                boundary_semantics,
                fill_rule,
                pattern_name,
                solid_fill,
                associative,
                pattern_type,
                pattern_angle,
                pattern_scale,
                pattern_double,
                style,
                layer,
                ..
            } => {
                let new_paths = boundary_paths
                    .iter()
                    .map(|path| match path {
                        HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => HatchBoundaryPath::Polyline {
                            vertices: vertices.iter().map(|p| self.mirror_point(p)).collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        HatchBoundaryPath::Edges(edges) => HatchBoundaryPath::Edges(edges.clone()),
                    })
                    .collect();
                Entity::Hatch {
                    id,
                    boundary_paths: new_paths,
                    boundary_semantics: boundary_semantics.clone(),
                    fill_rule: *fill_rule,
                    pattern_name: pattern_name.clone(),
                    solid_fill: *solid_fill,
                    associative: *associative,
                    pattern_type: *pattern_type,
                    pattern_angle: *pattern_angle,
                    pattern_scale: *pattern_scale,
                    pattern_double: *pattern_double,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Dimension {
                dimension_type,
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                text_rotation,
                dimension_style,
                measurement,
                style,
                layer,
                ..
            } => Entity::Dimension {
                id,
                dimension_type: *dimension_type,
                geometry_block: None,
                definition_point: self.mirror_point(definition_point),
                text_midpoint: self.mirror_point(text_midpoint),
                definition_point_1: definition_point_1.map(|p| self.mirror_point(&p)),
                definition_point_2: definition_point_2.map(|p| self.mirror_point(&p)),
                definition_point_3: definition_point_3.map(|p| self.mirror_point(&p)),
                text: text.clone(),
                text_rotation: *text_rotation,
                dimension_style: dimension_style.clone(),
                measurement: *measurement,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Insert {
                block_name,
                position,
                scale,
                rotation,
                style,
                layer,
                attributes,
                ..
            } => {
                let dx = self.mirror_line_end.x - self.mirror_line_start.x;
                let dy = self.mirror_line_end.y - self.mirror_line_start.y;
                let mirror_angle = dy.atan2(dx);

                Entity::Insert {
                    id,
                    block_name: block_name.clone(),
                    position: self.mirror_point(position),
                    scale: *scale,
                    rotation: 2.0 * mirror_angle - rotation,
                    style: style.clone(),
                    layer: layer.clone(),
                    attributes: attributes.clone(),
                }
            }
            Entity::ConstructionLine {
                position,
                direction,
                style,
                layer,
                ..
            } => {
                let dir_end = Point2D::new(position.x + direction.x, position.y + direction.y);
                let mirrored_pos = self.mirror_point(position);
                let mirrored_dir_end = self.mirror_point(&dir_end);

                Entity::ConstructionLine {
                    id,
                    position: mirrored_pos,
                    direction: Point2D::new(
                        mirrored_dir_end.x - mirrored_pos.x,
                        mirrored_dir_end.y - mirrored_pos.y,
                    ),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Ray {
                start,
                direction,
                style,
                layer,
                ..
            } => {
                let dir_end = Point2D::new(start.x + direction.x, start.y + direction.y);
                let mirrored_start = self.mirror_point(start);
                let mirrored_dir_end = self.mirror_point(&dir_end);

                Entity::Ray {
                    id,
                    start: mirrored_start,
                    direction: Point2D::new(
                        mirrored_dir_end.x - mirrored_start.x,
                        mirrored_dir_end.y - mirrored_start.y,
                    ),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                style,
                layer,
                ..
            } => Entity::Solid {
                id,
                point1: self.mirror_point(point1),
                point2: self.mirror_point(point2),
                point3: self.mirror_point(point3),
                point4: self.mirror_point(point4),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Leader {
                vertices,
                arrow_type,
                arrow_size,
                annotation_text,
                annotation_position,
                style,
                layer,
                ..
            } => {
                let new_vertices = vertices.iter().map(|p| self.mirror_point(p)).collect();
                Entity::Leader {
                    id,
                    vertices: new_vertices,
                    arrow_type: *arrow_type,
                    arrow_size: *arrow_size,
                    annotation_text: annotation_text.clone(),
                    annotation_position: annotation_position.map(|p| self.mirror_point(&p)),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
        }
    }
}

impl Command for MirrorCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for mirroring".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        if self.copy && self.new_entity_ids.len() != self.entity_ids.len() {
            return Err(CommandError::ExecutionFailed(format!(
                "Mirror command ID mismatch: expected {}, got {}",
                self.entity_ids.len(),
                self.new_entity_ids.len()
            )));
        }

        let mut index = 0;
        if self.copy {
            for entity_id in &self.entity_ids {
                if let Some(original_entity) = self.original_entities.get(entity_id) {
                    let new_id = *self.new_entity_ids.get(index).ok_or_else(|| {
                        CommandError::ExecutionFailed("Mirror command ID mismatch".to_string())
                    })?;
                    let mirrored_entity = self.mirror_entity_with_id(original_entity, new_id);
                    delta.add_entity(mirrored_entity);
                    index += 1;
                } else {
                    return Err(CommandError::ExecutionFailed(format!(
                        "Original entity not found for ID: {:?}",
                        entity_id
                    )));
                }
            }
        } else {
            for entity_id in &self.entity_ids {
                if let Some(original_entity) = self.original_entities.get(entity_id) {
                    let mirrored_entity = self.mirror_entity_with_id(original_entity, *entity_id);
                    delta.modify_entity(*entity_id, mirrored_entity);
                } else {
                    return Err(CommandError::ExecutionFailed(format!(
                        "Original entity not found for ID: {:?}",
                        entity_id
                    )));
                }
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if self.copy {
            for entity_id in &self.new_entity_ids {
                delta.remove_entity(*entity_id);
            }
        } else {
            for (entity_id, original_entity) in &self.original_entities {
                delta.modify_entity(*entity_id, original_entity.clone());
            }
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        let action = if self.copy { "Mirror copy" } else { "Mirror" };
        if self.entity_ids.len() == 1 {
            format!("{} entity", action)
        } else {
            format!("{} {} entities", action, self.entity_ids.len())
        }
    }

    fn command_type(&self) -> &'static str {
        "mirror"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for mirroring".to_string(),
            ));
        }

        let dx = self.mirror_line_end.x - self.mirror_line_start.x;
        let dy = self.mirror_line_end.y - self.mirror_line_start.y;
        if dx * dx + dy * dy < 1e-10 {
            return Err(CommandError::ValidationFailed(
                "Mirror line start and end points are too close".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for creating arrays of entities (rectangular, polar, path)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrayCommand {
    pub entity_ids: Vec<EntityId>,
    pub array_type: ArrayType,
    original_entities: HashMap<EntityId, Entity>,
    new_entity_ids: Vec<EntityId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ArrayType {
    Rectangular {
        rows: usize,
        columns: usize,
        row_spacing: f64,
        column_spacing: f64,
    },
    Polar {
        center: Point2D,
        count: usize,
        angle: f64,
        rotate_items: bool,
    },
    Path {
        path_points: Vec<Point2D>,
        count: usize,
        align_items: bool,
    },
}

impl ArrayCommand {
    pub fn rectangular(
        entity_ids: Vec<EntityId>,
        rows: usize,
        columns: usize,
        row_spacing: f64,
        column_spacing: f64,
    ) -> Self {
        Self {
            entity_ids,
            array_type: ArrayType::Rectangular {
                rows,
                columns,
                row_spacing,
                column_spacing,
            },
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn polar(
        entity_ids: Vec<EntityId>,
        center: Point2D,
        count: usize,
        angle: f64,
        rotate_items: bool,
    ) -> Self {
        Self {
            entity_ids,
            array_type: ArrayType::Polar {
                center,
                count,
                angle,
                rotate_items,
            },
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn path(
        entity_ids: Vec<EntityId>,
        path_points: Vec<Point2D>,
        count: usize,
        align_items: bool,
    ) -> Self {
        Self {
            entity_ids,
            array_type: ArrayType::Path {
                path_points,
                count,
                align_items,
            },
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn copy_entity_with_transform(
        &self,
        entity: &Entity,
        offset: Point2D,
        rotation: f64,
    ) -> Entity {
        let cos_a = rotation.cos();
        let sin_a = rotation.sin();

        let transform_point = |p: &Point2D| -> Point2D {
            if rotation.abs() < 1e-10 {
                Point2D::new(p.x + offset.x, p.y + offset.y)
            } else {
                let rotated_x = p.x * cos_a - p.y * sin_a;
                let rotated_y = p.x * sin_a + p.y * cos_a;
                Point2D::new(rotated_x + offset.x, rotated_y + offset.y)
            }
        };

        match entity {
            Entity::Line {
                start,
                end,
                style,
                layer,
                ..
            } => Entity::Line {
                id: uuid::Uuid::new_v4(),
                start: transform_point(start),
                end: transform_point(end),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                center,
                radius,
                style,
                layer,
                ..
            } => Entity::Circle {
                id: uuid::Uuid::new_v4(),
                center: transform_point(center),
                radius: *radius,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
                ..
            } => Entity::Arc {
                id: uuid::Uuid::new_v4(),
                center: transform_point(center),
                radius: *radius,
                start_angle: start_angle + rotation,
                end_angle: end_angle + rotation,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                layer,
                ..
            } => {
                let new_points = points.iter().map(|p| transform_point(p)).collect();
                Entity::Polyline {
                    id: uuid::Uuid::new_v4(),
                    points: new_points,
                    bulges: bulges.clone(),
                    closed: *closed,
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
            Entity::Text {
                position,
                content,
                height,
                rotation: text_rot,
                style,
                layer,
                text_style,
                ..
            } => Entity::Text {
                id: uuid::Uuid::new_v4(),
                position: transform_point(position),
                content: content.clone(),
                height: *height,
                rotation: text_rot + rotation,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            _ => {
                let mut cloned = entity.clone();
                match &mut cloned {
                    Entity::Line { id, .. }
                    | Entity::Circle { id, .. }
                    | Entity::Arc { id, .. }
                    | Entity::Polyline { id, .. }
                    | Entity::Ellipse { id, .. }
                    | Entity::Text { id, .. }
                    | Entity::Point { id, .. }
                    | Entity::Spline { id, .. }
                    | Entity::Hatch { id, .. }
                    | Entity::Dimension { id, .. }
                    | Entity::Insert { id, .. }
                    | Entity::ConstructionLine { id, .. }
                    | Entity::Ray { id, .. }
                    | Entity::Solid { id, .. }
                    | Entity::Leader { id, .. } => {
                        *id = uuid::Uuid::new_v4();
                    }
                }
                cloned
            }
        }
    }
}

impl Command for ArrayCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for array".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        match &self.array_type {
            ArrayType::Rectangular {
                rows,
                columns,
                row_spacing,
                column_spacing,
            } => {
                for entity_id in &self.entity_ids {
                    if let Some(original_entity) = self.original_entities.get(entity_id) {
                        for row in 0..*rows {
                            for col in 0..*columns {
                                if row == 0 && col == 0 {
                                    continue;
                                }
                                let offset = Point2D::new(
                                    col as f64 * column_spacing,
                                    row as f64 * row_spacing,
                                );
                                let copied_entity =
                                    self.copy_entity_with_transform(original_entity, offset, 0.0);
                                delta.add_entity(copied_entity);
                            }
                        }
                    }
                }
            }
            ArrayType::Polar {
                center,
                count,
                angle,
                rotate_items,
            } => {
                let angle_step = angle / (*count as f64 - 1.0);

                for entity_id in &self.entity_ids {
                    if let Some(original_entity) = self.original_entities.get(entity_id) {
                        let bbox = original_entity.bounding_box();
                        let entity_center = Point2D::new(
                            (bbox.min.x + bbox.max.x) / 2.0,
                            (bbox.min.y + bbox.max.y) / 2.0,
                        );
                        let radius = ((entity_center.x - center.x).powi(2)
                            + (entity_center.y - center.y).powi(2))
                        .sqrt();
                        let start_angle =
                            (entity_center.y - center.y).atan2(entity_center.x - center.x);

                        for i in 1..*count {
                            let current_angle = start_angle + angle_step * i as f64;
                            let offset = Point2D::new(
                                center.x + radius * current_angle.cos() - entity_center.x,
                                center.y + radius * current_angle.sin() - entity_center.y,
                            );
                            let rotation = if *rotate_items {
                                angle_step * i as f64
                            } else {
                                0.0
                            };
                            let copied_entity =
                                self.copy_entity_with_transform(original_entity, offset, rotation);
                            delta.add_entity(copied_entity);
                        }
                    }
                }
            }
            ArrayType::Path {
                path_points,
                count,
                align_items,
            } => {
                if path_points.len() < 2 {
                    return Err(CommandError::InvalidParameters(
                        "Path must have at least 2 points".to_string(),
                    ));
                }

                let mut total_length = 0.0;
                let mut segment_lengths = Vec::new();
                for i in 0..path_points.len() - 1 {
                    let dx = path_points[i + 1].x - path_points[i].x;
                    let dy = path_points[i + 1].y - path_points[i].y;
                    let length = (dx * dx + dy * dy).sqrt();
                    segment_lengths.push(length);
                    total_length += length;
                }

                let spacing = total_length / (*count as f64 - 1.0);

                for entity_id in &self.entity_ids {
                    if let Some(original_entity) = self.original_entities.get(entity_id) {
                        for i in 1..*count {
                            let target_distance = spacing * i as f64;
                            let mut accumulated = 0.0;
                            let mut segment_idx = 0;

                            while segment_idx < segment_lengths.len()
                                && accumulated + segment_lengths[segment_idx] < target_distance
                            {
                                accumulated += segment_lengths[segment_idx];
                                segment_idx += 1;
                            }

                            if segment_idx < segment_lengths.len() {
                                let t =
                                    (target_distance - accumulated) / segment_lengths[segment_idx];
                                let p1 = &path_points[segment_idx];
                                let p2 = &path_points[segment_idx + 1];

                                let offset = Point2D::new(
                                    p1.x + t * (p2.x - p1.x),
                                    p1.y + t * (p2.y - p1.y),
                                );

                                let rotation = if *align_items {
                                    (p2.y - p1.y).atan2(p2.x - p1.x)
                                } else {
                                    0.0
                                };

                                let copied_entity = self.copy_entity_with_transform(
                                    original_entity,
                                    offset,
                                    rotation,
                                );
                                delta.add_entity(copied_entity);
                            }
                        }
                    }
                }
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for entity_id in &self.new_entity_ids {
            delta.remove_entity(*entity_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        match &self.array_type {
            ArrayType::Rectangular { rows, columns, .. } => {
                format!(
                    "Rectangular array {} entities ({}x{})",
                    self.entity_ids.len(),
                    rows,
                    columns
                )
            }
            ArrayType::Polar { count, .. } => {
                format!(
                    "Polar array {} entities ({} items)",
                    self.entity_ids.len(),
                    count
                )
            }
            ArrayType::Path { count, .. } => {
                format!(
                    "Path array {} entities ({} items)",
                    self.entity_ids.len(),
                    count
                )
            }
        }
    }

    fn command_type(&self) -> &'static str {
        "array"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for array".to_string(),
            ));
        }

        match &self.array_type {
            ArrayType::Rectangular { rows, columns, .. } => {
                if *rows == 0 || *columns == 0 {
                    return Err(CommandError::ValidationFailed(
                        "Array rows and columns must be greater than 0".to_string(),
                    ));
                }
            }
            ArrayType::Polar { count, .. } => {
                if *count < 2 {
                    return Err(CommandError::ValidationFailed(
                        "Polar array count must be at least 2".to_string(),
                    ));
                }
            }
            ArrayType::Path {
                path_points, count, ..
            } => {
                if path_points.len() < 2 {
                    return Err(CommandError::ValidationFailed(
                        "Path array requires at least 2 path points".to_string(),
                    ));
                }
                if *count < 2 {
                    return Err(CommandError::ValidationFailed(
                        "Path array count must be at least 2".to_string(),
                    ));
                }
            }
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Factory for creating modification commands from serialized data
pub struct ModificationCommandFactory;

impl CommandFactory for ModificationCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "copy" => {
                let cmd: CopyCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "rotate" => {
                let cmd: RotateCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "scale" => {
                let cmd: ScaleCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "mirror" => {
                let cmd: MirrorCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "array" => {
                let cmd: ArrayCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            _ => Err(CommandError::SerializationError(serde_json::Error::io(
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Unknown command type: {}", serializable.command_type),
                ),
            ))),
        }
    }

    fn supported_types(&self) -> Vec<&'static str> {
        vec!["copy", "rotate", "scale", "mirror", "array"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;

    fn create_test_line(id: EntityId, start: Point2D, end: Point2D) -> Entity {
        Entity::Line {
            id,
            start,
            end,
            style: LineStyle::default(),
            layer: "test".to_string(),
        }
    }

    #[test]
    fn test_copy_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let offset = Point2D::new(5.0, 3.0);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = CopyCommand::single(entity_id, offset).with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "copy");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);

        if let Entity::Line { start, end, .. } = &delta.added[0] {
            assert_eq!(start.x, 5.0);
            assert_eq!(start.y, 3.0);
            assert_eq!(end.x, 15.0);
            assert_eq!(end.y, 13.0);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_rotate_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(1.0, 0.0), Point2D::new(2.0, 0.0));
        let center = Point2D::new(0.0, 0.0);
        let angle = std::f64::consts::PI / 2.0;

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = RotateCommand::new(vec![entity_id], center, angle)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "rotate");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        let (modified_id, modified_entity) = &delta.modified[0];
        assert_eq!(*modified_id, entity_id);

        if let Entity::Line { start, end, .. } = modified_entity {
            assert!((start.x - 0.0).abs() < 1e-10);
            assert!((start.y - 1.0).abs() < 1e-10);
            assert!((end.x - 0.0).abs() < 1e-10);
            assert!((end.y - 2.0).abs() < 1e-10);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_scale_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0));
        let base_point = Point2D::new(0.0, 0.0);
        let scale_factor = 2.0;

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = ScaleCommand::new(vec![entity_id], base_point, scale_factor)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "scale");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        let (modified_id, modified_entity) = &delta.modified[0];
        assert_eq!(*modified_id, entity_id);

        if let Entity::Line { start, end, .. } = modified_entity {
            assert_eq!(start.x, 2.0);
            assert_eq!(start.y, 2.0);
            assert_eq!(end.x, 4.0);
            assert_eq!(end.y, 4.0);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_mirror_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(1.0, 1.0), Point2D::new(2.0, 1.0));
        let mirror_start = Point2D::new(0.0, 0.0);
        let mirror_end = Point2D::new(1.0, 0.0);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = MirrorCommand::new(vec![entity_id], mirror_start, mirror_end, false)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "mirror");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        let (modified_id, modified_entity) = &delta.modified[0];
        assert_eq!(*modified_id, entity_id);

        if let Entity::Line { start, end, .. } = modified_entity {
            assert_eq!(start.x, 1.0);
            assert_eq!(start.y, -1.0);
            assert_eq!(end.x, 2.0);
            assert_eq!(end.y, -1.0);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_rectangular_array() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(1.0, 0.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = ArrayCommand::rectangular(vec![entity_id], 2, 3, 10.0, 5.0)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "array");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 5);
    }

    #[test]
    fn test_polar_array() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(10.0, 0.0), Point2D::new(11.0, 0.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let center = Point2D::new(0.0, 0.0);
        let cmd = ArrayCommand::polar(vec![entity_id], center, 4, 2.0 * std::f64::consts::PI, true)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "array");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 3);
    }

    #[test]
    fn test_command_validation() {
        let entity_id = uuid::Uuid::new_v4();

        let invalid_scale = ScaleCommand::new(vec![entity_id], Point2D::new(0.0, 0.0), -1.0);
        assert!(invalid_scale.validate().is_err());

        let invalid_mirror = MirrorCommand::new(
            vec![entity_id],
            Point2D::new(0.0, 0.0),
            Point2D::new(0.0, 0.0),
            false,
        );
        assert!(invalid_mirror.validate().is_err());

        let invalid_array = ArrayCommand::rectangular(vec![entity_id], 0, 0, 1.0, 1.0);
        assert!(invalid_array.validate().is_err());
    }

    #[test]
    fn test_command_serialization() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = CopyCommand::single(entity_id, Point2D::new(5.0, 5.0))
            .with_original_entities(original_entities);

        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = ModificationCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();

        assert_eq!(cmd.command_type(), deserialized.command_type());
        assert_eq!(cmd.description(), deserialized.description());
    }
}
