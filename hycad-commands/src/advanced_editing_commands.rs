use crate::{
    Command, CommandError, CommandFactory, Entity, EntityId, GeometryDelta, HatchBoundaryPath,
    Point2D, SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;

/// Command for stretching selected geometry
/// Moves vertices within a selection window while keeping other vertices fixed
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StretchCommand {
    pub entity_ids: Vec<EntityId>,
    pub selection_window: (Point2D, Point2D),
    pub displacement: Point2D,
    original_entities: HashMap<EntityId, Entity>,
}

impl StretchCommand {
    pub fn new(
        entity_ids: Vec<EntityId>,
        selection_window: (Point2D, Point2D),
        displacement: Point2D,
    ) -> Self {
        Self {
            entity_ids,
            selection_window,
            displacement,
            original_entities: HashMap::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn is_point_in_window(&self, point: &Point2D) -> bool {
        let (min_x, max_x) = if self.selection_window.0.x < self.selection_window.1.x {
            (self.selection_window.0.x, self.selection_window.1.x)
        } else {
            (self.selection_window.1.x, self.selection_window.0.x)
        };

        let (min_y, max_y) = if self.selection_window.0.y < self.selection_window.1.y {
            (self.selection_window.0.y, self.selection_window.1.y)
        } else {
            (self.selection_window.1.y, self.selection_window.0.y)
        };

        point.x >= min_x && point.x <= max_x && point.y >= min_y && point.y <= max_y
    }

    fn stretch_point(&self, point: &Point2D) -> Point2D {
        if self.is_point_in_window(point) {
            Point2D::new(point.x + self.displacement.x, point.y + self.displacement.y)
        } else {
            *point
        }
    }

    fn stretch_entity(&self, entity: &Entity) -> Entity {
        match entity {
            Entity::Line {
                id,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: *id,
                start: self.stretch_point(start),
                end: self.stretch_point(end),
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
                center: self.stretch_point(center),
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
                center: self.stretch_point(center),
                radius: *radius,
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
                let new_points = points.iter().map(|p| self.stretch_point(p)).collect();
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
                center: self.stretch_point(center),
                major_axis: *major_axis,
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
                position: self.stretch_point(position),
                content: content.clone(),
                height: *height,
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
                position: self.stretch_point(position),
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
                    .map(|p| self.stretch_point(p))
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
                            vertices: vertices.iter().map(|p| self.stretch_point(p)).collect(),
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
                definition_point: self.stretch_point(definition_point),
                text_midpoint: self.stretch_point(text_midpoint),
                definition_point_1: definition_point_1.map(|p| self.stretch_point(&p)),
                definition_point_2: definition_point_2.map(|p| self.stretch_point(&p)),
                definition_point_3: definition_point_3.map(|p| self.stretch_point(&p)),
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
                position: self.stretch_point(position),
                scale: *scale,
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
                position: self.stretch_point(position),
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
                start: self.stretch_point(start),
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
                point1: self.stretch_point(point1),
                point2: self.stretch_point(point2),
                point3: self.stretch_point(point3),
                point4: self.stretch_point(point4),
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
                let new_vertices = vertices.iter().map(|p| self.stretch_point(p)).collect();
                Entity::Leader {
                    id: *id,
                    vertices: new_vertices,
                    arrow_type: *arrow_type,
                    arrow_size: *arrow_size,
                    annotation_text: annotation_text.clone(),
                    annotation_position: annotation_position.map(|p| self.stretch_point(&p)),
                    style: style.clone(),
                    layer: layer.clone(),
                }
            }
        }
    }
}

impl Command for StretchCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for stretch".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                let stretched_entity = self.stretch_entity(original_entity);
                delta.modify_entity(*entity_id, stretched_entity);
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
        format!(
            "Stretch {} entities by ({:.2}, {:.2})",
            self.entity_ids.len(),
            self.displacement.x,
            self.displacement.y
        )
    }

    fn command_type(&self) -> &'static str {
        "stretch"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for stretch".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for changing the length of entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LengthenCommand {
    pub entity_id: EntityId,
    pub length_mode: LengthMode,
    pub value: f64,
    original_entity: Option<Entity>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum LengthMode {
    /// Set absolute length
    Total,
    /// Add/subtract from current length (positive or negative)
    Delta,
    /// Set length as percentage of current length
    Percent,
    /// Extend to a specific point
    Dynamic,
}

impl LengthenCommand {
    pub fn new(entity_id: EntityId, length_mode: LengthMode, value: f64) -> Self {
        Self {
            entity_id,
            length_mode,
            value,
            original_entity: None,
        }
    }

    pub fn with_original_entity(mut self, entity: Entity) -> Self {
        self.original_entity = Some(entity);
        self
    }

    fn lengthen_line(&self, start: Point2D, end: Point2D) -> (Point2D, Point2D) {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let current_length = (dx * dx + dy * dy).sqrt();

        if current_length < 1e-10 {
            return (start, end);
        }

        let new_length = match self.length_mode {
            LengthMode::Total => self.value,
            LengthMode::Delta => current_length + self.value,
            LengthMode::Percent => current_length * (self.value / 100.0),
            LengthMode::Dynamic => self.value,
        };

        let scale = new_length / current_length;
        let new_end = Point2D::new(start.x + dx * scale, start.y + dy * scale);

        (start, new_end)
    }

    fn lengthen_arc(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> (Point2D, f64, f64, f64) {
        let current_angle = (end_angle - start_angle).abs();
        let current_length = radius * current_angle;

        let new_length = match self.length_mode {
            LengthMode::Total => self.value,
            LengthMode::Delta => current_length + self.value,
            LengthMode::Percent => current_length * (self.value / 100.0),
            LengthMode::Dynamic => self.value,
        };

        let new_angle = new_length / radius;
        let new_end_angle = start_angle + new_angle;

        (center, radius, start_angle, new_end_angle)
    }
}

impl Command for LengthenCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            match original_entity {
                Entity::Line {
                    id,
                    start,
                    end,
                    style,
                    layer,
                } => {
                    let (new_start, new_end) = self.lengthen_line(*start, *end);
                    let lengthened_line = Entity::Line {
                        id: *id,
                        start: new_start,
                        end: new_end,
                        style: style.clone(),
                        layer: layer.clone(),
                    };
                    delta.modify_entity(self.entity_id, lengthened_line);
                }
                Entity::Arc {
                    id,
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style,
                    layer,
                } => {
                    let (new_center, new_radius, new_start_angle, new_end_angle) =
                        self.lengthen_arc(*center, *radius, *start_angle, *end_angle);
                    let lengthened_arc = Entity::Arc {
                        id: *id,
                        center: new_center,
                        radius: new_radius,
                        start_angle: new_start_angle,
                        end_angle: new_end_angle,
                        style: style.clone(),
                        layer: layer.clone(),
                    };
                    delta.modify_entity(self.entity_id, lengthened_arc);
                }
                _ => {
                    return Err(CommandError::ExecutionFailed(
                        "Lengthen only supports lines and arcs".to_string(),
                    ));
                }
            }
        } else {
            return Err(CommandError::ExecutionFailed(
                "Original entity not found".to_string(),
            ));
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            delta.modify_entity(self.entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        match self.length_mode {
            LengthMode::Total => format!("Set length to {:.2}", self.value),
            LengthMode::Delta => format!("Change length by {:.2}", self.value),
            LengthMode::Percent => format!("Set length to {:.0}%", self.value),
            LengthMode::Dynamic => format!("Extend to length {:.2}", self.value),
        }
    }

    fn command_type(&self) -> &'static str {
        "lengthen"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        match self.length_mode {
            LengthMode::Total | LengthMode::Dynamic => {
                if self.value <= 0.0 {
                    return Err(CommandError::ValidationFailed(
                        "Length must be positive".to_string(),
                    ));
                }
            }
            LengthMode::Percent => {
                if self.value <= 0.0 {
                    return Err(CommandError::ValidationFailed(
                        "Percentage must be positive".to_string(),
                    ));
                }
            }
            LengthMode::Delta => {
                // Delta can be negative
            }
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for exploding complex entities into simple ones
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplodeCommand {
    pub entity_ids: Vec<EntityId>,
    original_entities: HashMap<EntityId, Entity>,
    new_entity_ids: Vec<EntityId>,
}

impl ExplodeCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self {
            entity_ids,
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn explode_polyline(
        &self,
        points: &[Point2D],
        style: &crate::LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        let mut entities = Vec::new();

        for i in 0..points.len() - 1 {
            entities.push(Entity::Line {
                id: uuid::Uuid::new_v4(),
                start: points[i],
                end: points[i + 1],
                style: style.clone(),
                layer: layer.to_string(),
            });
        }

        entities
    }

    pub fn explode_rectangle(
        &self,
        corner1: Point2D,
        corner2: Point2D,
        style: &crate::LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        let mut entities = Vec::new();

        let p1 = corner1;
        let p2 = Point2D::new(corner2.x, corner1.y);
        let p3 = corner2;
        let p4 = Point2D::new(corner1.x, corner2.y);

        entities.push(Entity::Line {
            id: uuid::Uuid::new_v4(),
            start: p1,
            end: p2,
            style: style.clone(),
            layer: layer.to_string(),
        });

        entities.push(Entity::Line {
            id: uuid::Uuid::new_v4(),
            start: p2,
            end: p3,
            style: style.clone(),
            layer: layer.to_string(),
        });

        entities.push(Entity::Line {
            id: uuid::Uuid::new_v4(),
            start: p3,
            end: p4,
            style: style.clone(),
            layer: layer.to_string(),
        });

        entities.push(Entity::Line {
            id: uuid::Uuid::new_v4(),
            start: p4,
            end: p1,
            style: style.clone(),
            layer: layer.to_string(),
        });

        entities
    }

    fn explode_hatch(
        &self,
        boundary_paths: &[hycad_core_types::HatchBoundaryPath],
        style: &crate::LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        let mut entities = Vec::new();

        for path in boundary_paths {
            match path {
                hycad_core_types::HatchBoundaryPath::Polyline {
                    vertices,
                    bulges,
                    closed,
                } => {
                    if vertices.len() >= 2 {
                        entities.push(Entity::Polyline {
                            id: uuid::Uuid::new_v4(),
                            points: vertices.clone(),
                            bulges: bulges.clone(),
                            closed: *closed,
                            style: style.clone(),
                            layer: layer.to_string(),
                        });
                    }
                }
                hycad_core_types::HatchBoundaryPath::Edges(edges) => {
                    // Convert edges to individual line entities
                    for edge in edges {
                        match edge {
                            hycad_core_types::HatchEdge::Line { start, end } => {
                                entities.push(Entity::Line {
                                    id: uuid::Uuid::new_v4(),
                                    start: *start,
                                    end: *end,
                                    style: style.clone(),
                                    layer: layer.to_string(),
                                });
                            }
                            hycad_core_types::HatchEdge::Arc {
                                center,
                                radius,
                                start_angle,
                                end_angle,
                                ..
                            } => {
                                entities.push(Entity::Arc {
                                    id: uuid::Uuid::new_v4(),
                                    center: *center,
                                    radius: *radius,
                                    start_angle: *start_angle,
                                    end_angle: *end_angle,
                                    style: style.clone(),
                                    layer: layer.to_string(),
                                });
                            }
                            _ => {
                                // Skip elliptic arcs and splines for now
                            }
                        }
                    }
                }
            }
        }

        entities
    }
}

impl Command for ExplodeCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for explode".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                match original_entity {
                    Entity::Polyline {
                        points,
                        style,
                        layer,
                        ..
                    } => {
                        let exploded = self.explode_polyline(points, style, layer);
                        delta.remove_entity(*entity_id);
                        for entity in exploded {
                            delta.add_entity(entity);
                        }
                    }
                    Entity::Hatch {
                        boundary_paths,
                        style,
                        layer,
                        ..
                    } => {
                        let exploded = self.explode_hatch(boundary_paths, style, layer);
                        delta.remove_entity(*entity_id);
                        for entity in exploded {
                            delta.add_entity(entity);
                        }
                    }
                    Entity::Insert {
                        position,
                        style,
                        layer,
                        ..
                    } => {
                        // For block inserts, we would need to look up the block definition
                        // and create instances of all entities in the block
                        // For now, just remove the insert
                        delta.remove_entity(*entity_id);

                        // Add a placeholder point to indicate where the block was
                        delta.add_entity(Entity::Point {
                            id: uuid::Uuid::new_v4(),
                            position: *position,
                            style: style.clone(),
                            layer: layer.clone(),
                        });
                    }
                    // Simple entities cannot be exploded further
                    Entity::Line { .. }
                    | Entity::Circle { .. }
                    | Entity::Arc { .. }
                    | Entity::Ellipse { .. }
                    | Entity::Text { .. }
                    | Entity::Point { .. }
                    | Entity::Spline { .. }
                    | Entity::Dimension { .. }
                    | Entity::ConstructionLine { .. }
                    | Entity::Ray { .. }
                    | Entity::Solid { .. }
                    | Entity::Leader { .. } => {
                        // These entities are already simple, no explosion needed
                    }
                }
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        // Remove all new entities
        for entity_id in &self.new_entity_ids {
            delta.remove_entity(*entity_id);
        }

        // Restore original entities
        for (_entity_id, original_entity) in &self.original_entities {
            delta.add_entity(original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Explode {} entities", self.entity_ids.len())
    }

    fn command_type(&self) -> &'static str {
        "explode"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for explode".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for editing polyline vertices
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeditCommand {
    pub entity_id: EntityId,
    pub operation: PolylineEditOperation,
    original_entity: Option<Entity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PolylineEditOperation {
    /// Add a vertex at the specified index
    AddVertex { index: usize, point: Point2D },
    /// Remove a vertex at the specified index
    RemoveVertex { index: usize },
    /// Move a vertex to a new position
    MoveVertex { index: usize, new_position: Point2D },
    /// Close or open the polyline
    ToggleClosed,
    /// Join with another polyline
    Join { other_entity_id: EntityId },
    /// Fit a spline through the vertices
    FitSpline,
    /// Straighten all segments
    Decurve,
}

impl PeditCommand {
    pub fn new(entity_id: EntityId, operation: PolylineEditOperation) -> Self {
        Self {
            entity_id,
            operation,
            original_entity: None,
        }
    }

    pub fn with_original_entity(mut self, entity: Entity) -> Self {
        self.original_entity = Some(entity);
        self
    }

    fn apply_operation(
        &self,
        points: &[Point2D],
        closed: bool,
    ) -> Result<(Vec<Point2D>, bool), CommandError> {
        match &self.operation {
            PolylineEditOperation::AddVertex { index, point } => {
                if *index > points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid vertex index".to_string(),
                    ));
                }

                let mut new_points = points.to_vec();
                new_points.insert(*index, *point);
                Ok((new_points, closed))
            }
            PolylineEditOperation::RemoveVertex { index } => {
                if *index >= points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid vertex index".to_string(),
                    ));
                }

                if points.len() <= 2 {
                    return Err(CommandError::InvalidParameters(
                        "Cannot remove vertex: polyline must have at least 2 vertices".to_string(),
                    ));
                }

                let mut new_points = points.to_vec();
                new_points.remove(*index);
                Ok((new_points, closed))
            }
            PolylineEditOperation::MoveVertex {
                index,
                new_position,
            } => {
                if *index >= points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid vertex index".to_string(),
                    ));
                }

                let mut new_points = points.to_vec();
                new_points[*index] = *new_position;
                Ok((new_points, closed))
            }
            PolylineEditOperation::ToggleClosed => Ok((points.to_vec(), !closed)),
            PolylineEditOperation::Join { .. } => {
                // Join operation would require access to other entities
                // For now, just return the original points
                Ok((points.to_vec(), closed))
            }
            PolylineEditOperation::FitSpline => {
                // Fit spline would convert the polyline to a spline
                // For now, just return the original points
                Ok((points.to_vec(), closed))
            }
            PolylineEditOperation::Decurve => {
                // Decurve would straighten all segments
                // Already straight for polylines
                Ok((points.to_vec(), closed))
            }
        }
    }
}

impl Command for PeditCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            match original_entity {
                Entity::Polyline {
                    id,
                    points,
                    bulges,
                    closed,
                    style,
                    layer,
                } => {
                    let (new_points, new_closed) = self.apply_operation(points, *closed)?;

                    let edited_polyline = Entity::Polyline {
                        id: *id,
                        points: new_points,
                        bulges: bulges.clone(),
                        closed: new_closed,
                        style: style.clone(),
                        layer: layer.clone(),
                    };
                    delta.modify_entity(self.entity_id, edited_polyline);
                }
                _ => {
                    return Err(CommandError::ExecutionFailed(
                        "Pedit only supports polyline entities".to_string(),
                    ));
                }
            }
        } else {
            return Err(CommandError::ExecutionFailed(
                "Original entity not found".to_string(),
            ));
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            delta.modify_entity(self.entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        match &self.operation {
            PolylineEditOperation::AddVertex { .. } => "Add polyline vertex".to_string(),
            PolylineEditOperation::RemoveVertex { .. } => "Remove polyline vertex".to_string(),
            PolylineEditOperation::MoveVertex { .. } => "Move polyline vertex".to_string(),
            PolylineEditOperation::ToggleClosed => "Toggle polyline closed".to_string(),
            PolylineEditOperation::Join { .. } => "Join polylines".to_string(),
            PolylineEditOperation::FitSpline => "Fit spline to polyline".to_string(),
            PolylineEditOperation::Decurve => "Decurve polyline".to_string(),
        }
    }

    fn command_type(&self) -> &'static str {
        "pedit"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for editing spline control points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplineeditCommand {
    pub entity_id: EntityId,
    pub operation: SplineEditOperation,
    original_entity: Option<Entity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SplineEditOperation {
    /// Add a control point at the specified index
    AddControlPoint { index: usize, point: Point2D },
    /// Remove a control point at the specified index
    RemoveControlPoint { index: usize },
    /// Move a control point to a new position
    MoveControlPoint { index: usize, new_position: Point2D },
    /// Change the degree of the spline
    ChangeDegree { new_degree: i32 },
    /// Toggle closed/open spline
    ToggleClosed,
    /// Reverse the direction of the spline
    Reverse,
    /// Refine the spline by adding more control points
    Refine { segments: usize },
}

impl SplineeditCommand {
    pub fn new(entity_id: EntityId, operation: SplineEditOperation) -> Self {
        Self {
            entity_id,
            operation,
            original_entity: None,
        }
    }

    pub fn with_original_entity(mut self, entity: Entity) -> Self {
        self.original_entity = Some(entity);
        self
    }

    fn apply_operation(
        &self,
        control_points: &[Point2D],
        degree: i32,
        closed: bool,
        knots: &[f64],
    ) -> Result<(Vec<Point2D>, i32, bool, Vec<f64>), CommandError> {
        match &self.operation {
            SplineEditOperation::AddControlPoint { index, point } => {
                if *index > control_points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid control point index".to_string(),
                    ));
                }

                let mut new_points = control_points.to_vec();
                new_points.insert(*index, *point);

                // Recalculate knot vector
                let new_knots = self.generate_knot_vector(new_points.len(), degree, closed);

                Ok((new_points, degree, closed, new_knots))
            }
            SplineEditOperation::RemoveControlPoint { index } => {
                if *index >= control_points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid control point index".to_string(),
                    ));
                }

                let min_points = if closed { 3 } else { 2 };
                if control_points.len() <= min_points {
                    return Err(CommandError::InvalidParameters(format!(
                        "Cannot remove control point: spline must have at least {} points",
                        min_points
                    )));
                }

                let mut new_points = control_points.to_vec();
                new_points.remove(*index);

                // Recalculate knot vector
                let new_knots = self.generate_knot_vector(new_points.len(), degree, closed);

                Ok((new_points, degree, closed, new_knots))
            }
            SplineEditOperation::MoveControlPoint {
                index,
                new_position,
            } => {
                if *index >= control_points.len() {
                    return Err(CommandError::InvalidParameters(
                        "Invalid control point index".to_string(),
                    ));
                }

                let mut new_points = control_points.to_vec();
                new_points[*index] = *new_position;

                Ok((new_points, degree, closed, knots.to_vec()))
            }
            SplineEditOperation::ChangeDegree { new_degree } => {
                if *new_degree < 1 || *new_degree > 10 {
                    return Err(CommandError::InvalidParameters(
                        "Spline degree must be between 1 and 10".to_string(),
                    ));
                }

                if *new_degree as usize > control_points.len() - 1 {
                    return Err(CommandError::InvalidParameters(
                        "Spline degree cannot exceed number of control points minus 1".to_string(),
                    ));
                }

                // Recalculate knot vector for new degree
                let new_knots =
                    self.generate_knot_vector(control_points.len(), *new_degree, closed);

                Ok((control_points.to_vec(), *new_degree, closed, new_knots))
            }
            SplineEditOperation::ToggleClosed => {
                let new_closed = !closed;
                let new_knots = self.generate_knot_vector(control_points.len(), degree, new_closed);

                Ok((control_points.to_vec(), degree, new_closed, new_knots))
            }
            SplineEditOperation::Reverse => {
                let mut new_points = control_points.to_vec();
                new_points.reverse();

                Ok((new_points, degree, closed, knots.to_vec()))
            }
            SplineEditOperation::Refine { segments } => {
                // Add intermediate control points between existing ones
                let mut new_points = Vec::new();

                for i in 0..control_points.len() - 1 {
                    new_points.push(control_points[i]);

                    // Add intermediate points
                    for j in 1..=*segments {
                        let t = j as f64 / (*segments as f64 + 1.0);
                        let interp_point = Point2D::new(
                            control_points[i].x
                                + t * (control_points[i + 1].x - control_points[i].x),
                            control_points[i].y
                                + t * (control_points[i + 1].y - control_points[i].y),
                        );
                        new_points.push(interp_point);
                    }
                }
                new_points.push(*control_points.last().unwrap());

                let new_knots = self.generate_knot_vector(new_points.len(), degree, closed);

                Ok((new_points, degree, closed, new_knots))
            }
        }
    }

    fn generate_knot_vector(
        &self,
        num_control_points: usize,
        degree: i32,
        closed: bool,
    ) -> Vec<f64> {
        let n = num_control_points;
        let p = degree as usize;
        let m = n + p + 1;

        let mut knots = Vec::with_capacity(m);

        if closed {
            // Uniform knot vector for closed splines
            for i in 0..m {
                knots.push(i as f64);
            }
        } else {
            // Clamped knot vector for open splines
            for _ in 0..=p {
                knots.push(0.0);
            }

            for i in 1..=(n - p - 1) {
                knots.push(i as f64);
            }

            for _ in 0..=p {
                knots.push((n - p) as f64);
            }
        }

        knots
    }
}

impl Command for SplineeditCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            match original_entity {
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
                    let (new_points, new_degree, new_closed, new_knots) =
                        self.apply_operation(control_points, *degree, *closed, knots)?;

                    let edited_spline = Entity::Spline {
                        id: *id,
                        control_points: new_points,
                        degree: new_degree,
                        closed: new_closed,
                        knots: new_knots,
                        weights: weights.clone(),
                        style: style.clone(),
                        layer: layer.clone(),
                    };
                    delta.modify_entity(self.entity_id, edited_spline);
                }
                _ => {
                    return Err(CommandError::ExecutionFailed(
                        "Splineedit only supports spline entities".to_string(),
                    ));
                }
            }
        } else {
            return Err(CommandError::ExecutionFailed(
                "Original entity not found".to_string(),
            ));
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            delta.modify_entity(self.entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        match &self.operation {
            SplineEditOperation::AddControlPoint { .. } => "Add spline control point".to_string(),
            SplineEditOperation::RemoveControlPoint { .. } => {
                "Remove spline control point".to_string()
            }
            SplineEditOperation::MoveControlPoint { .. } => "Move spline control point".to_string(),
            SplineEditOperation::ChangeDegree { new_degree } => {
                format!("Change spline degree to {}", new_degree)
            }
            SplineEditOperation::ToggleClosed => "Toggle spline closed".to_string(),
            SplineEditOperation::Reverse => "Reverse spline direction".to_string(),
            SplineEditOperation::Refine { segments } => {
                format!("Refine spline with {} segments", segments)
            }
        }
    }

    fn command_type(&self) -> &'static str {
        "splineedit"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Factory for creating advanced editing commands from serialized data
pub struct AdvancedEditingCommandFactory;

impl CommandFactory for AdvancedEditingCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "stretch" => {
                let cmd: StretchCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "lengthen" => {
                let cmd: LengthenCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "explode" => {
                let cmd: ExplodeCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "pedit" => {
                let cmd: PeditCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "splineedit" => {
                let cmd: SplineeditCommand = serde_json::from_str(&serializable.data)?;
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
        vec!["stretch", "lengthen", "explode", "pedit", "splineedit"]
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

    fn create_test_polyline(id: EntityId, points: Vec<Point2D>) -> Entity {
        let bulges = vec![0.0; points.len()];
        Entity::Polyline {
            id,
            points,
            bulges,
            closed: false,
            style: LineStyle::default(),
            layer: "test".to_string(),
        }
    }

    fn create_test_spline(id: EntityId, control_points: Vec<Point2D>) -> Entity {
        Entity::Spline {
            id,
            control_points,
            degree: 3,
            closed: false,
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            weights: Vec::new(),
            style: LineStyle::default(),
            layer: "test".to_string(),
        }
    }

    #[test]
    fn test_stretch_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let selection_window = (Point2D::new(8.0, 8.0), Point2D::new(12.0, 12.0));
        let displacement = Point2D::new(5.0, 5.0);

        let cmd = StretchCommand::new(vec![entity_id], selection_window, displacement)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "stretch");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        if let Entity::Line { start, end, .. } = &delta.modified[0].1 {
            // Start point should not move (outside window)
            assert_eq!(start.x, 0.0);
            assert_eq!(start.y, 0.0);
            // End point should move (inside window)
            assert_eq!(end.x, 15.0);
            assert_eq!(end.y, 15.0);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_lengthen_command_total() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));

        let cmd =
            LengthenCommand::new(entity_id, LengthMode::Total, 20.0).with_original_entity(entity);

        assert_eq!(cmd.command_type(), "lengthen");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        if let Entity::Line { start, end, .. } = &delta.modified[0].1 {
            let length = ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt();
            assert!((length - 20.0).abs() < 0.01);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_lengthen_command_delta() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));

        let cmd =
            LengthenCommand::new(entity_id, LengthMode::Delta, 5.0).with_original_entity(entity);

        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        if let Entity::Line { start, end, .. } = &delta.modified[0].1 {
            let length = ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt();
            assert!((length - 15.0).abs() < 0.01);
        }
    }

    #[test]
    fn test_explode_polyline() {
        let entity_id = uuid::Uuid::new_v4();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
            Point2D::new(0.0, 10.0),
        ];
        let entity = create_test_polyline(entity_id, points);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = ExplodeCommand::new(vec![entity_id]).with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "explode");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.removed.len(), 1);
        assert_eq!(delta.added.len(), 3); // 4 points = 3 line segments
    }

    #[test]
    fn test_pedit_add_vertex() {
        let entity_id = uuid::Uuid::new_v4();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        ];
        let entity = create_test_polyline(entity_id, points);

        let operation = PolylineEditOperation::AddVertex {
            index: 1,
            point: Point2D::new(5.0, 0.0),
        };

        let cmd = PeditCommand::new(entity_id, operation).with_original_entity(entity);

        assert_eq!(cmd.command_type(), "pedit");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        if let Entity::Polyline { points, .. } = &delta.modified[0].1 {
            assert_eq!(points.len(), 4);
            assert_eq!(points[1], Point2D::new(5.0, 0.0));
        } else {
            panic!("Expected polyline entity");
        }
    }

    #[test]
    fn test_pedit_remove_vertex() {
        let entity_id = uuid::Uuid::new_v4();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        ];
        let entity = create_test_polyline(entity_id, points);

        let operation = PolylineEditOperation::RemoveVertex { index: 1 };

        let cmd = PeditCommand::new(entity_id, operation).with_original_entity(entity);

        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        if let Entity::Polyline { points, .. } = &delta.modified[0].1 {
            assert_eq!(points.len(), 3);
        }
    }

    #[test]
    fn test_pedit_toggle_closed() {
        let entity_id = uuid::Uuid::new_v4();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        ];
        let entity = create_test_polyline(entity_id, points);

        let operation = PolylineEditOperation::ToggleClosed;

        let cmd = PeditCommand::new(entity_id, operation).with_original_entity(entity);

        let delta = cmd.execute().unwrap();
        if let Entity::Polyline { closed, .. } = &delta.modified[0].1 {
            assert_eq!(*closed, true);
        }
    }

    #[test]
    fn test_splineedit_add_control_point() {
        let entity_id = uuid::Uuid::new_v4();
        let control_points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(15.0, 10.0),
        ];
        let entity = create_test_spline(entity_id, control_points);

        let operation = SplineEditOperation::AddControlPoint {
            index: 2,
            point: Point2D::new(7.5, 5.0),
        };

        let cmd = SplineeditCommand::new(entity_id, operation).with_original_entity(entity);

        assert_eq!(cmd.command_type(), "splineedit");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        if let Entity::Spline { control_points, .. } = &delta.modified[0].1 {
            assert_eq!(control_points.len(), 5);
            assert_eq!(control_points[2], Point2D::new(7.5, 5.0));
        } else {
            panic!("Expected spline entity");
        }
    }

    #[test]
    fn test_splineedit_move_control_point() {
        let entity_id = uuid::Uuid::new_v4();
        let control_points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(15.0, 10.0),
        ];
        let entity = create_test_spline(entity_id, control_points);

        let operation = SplineEditOperation::MoveControlPoint {
            index: 1,
            new_position: Point2D::new(5.0, 15.0),
        };

        let cmd = SplineeditCommand::new(entity_id, operation).with_original_entity(entity);

        let delta = cmd.execute().unwrap();
        if let Entity::Spline { control_points, .. } = &delta.modified[0].1 {
            assert_eq!(control_points[1], Point2D::new(5.0, 15.0));
        }
    }

    #[test]
    fn test_splineedit_change_degree() {
        let entity_id = uuid::Uuid::new_v4();
        let control_points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(15.0, 10.0),
        ];
        let entity = create_test_spline(entity_id, control_points);

        let operation = SplineEditOperation::ChangeDegree { new_degree: 2 };

        let cmd = SplineeditCommand::new(entity_id, operation).with_original_entity(entity);

        let delta = cmd.execute().unwrap();
        if let Entity::Spline { degree, .. } = &delta.modified[0].1 {
            assert_eq!(*degree, 2);
        }
    }

    #[test]
    fn test_splineedit_reverse() {
        let entity_id = uuid::Uuid::new_v4();
        let control_points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
        ];
        let entity = create_test_spline(entity_id, control_points.clone());

        let operation = SplineEditOperation::Reverse;

        let cmd = SplineeditCommand::new(entity_id, operation).with_original_entity(entity);

        let delta = cmd.execute().unwrap();
        if let Entity::Spline {
            control_points: new_points,
            ..
        } = &delta.modified[0].1
        {
            assert_eq!(new_points[0], control_points[2]);
            assert_eq!(new_points[2], control_points[0]);
        }
    }

    #[test]
    fn test_lengthen_validation() {
        let entity_id = uuid::Uuid::new_v4();

        let cmd = LengthenCommand::new(entity_id, LengthMode::Total, -5.0);
        assert!(cmd.validate().is_err());

        let cmd = LengthenCommand::new(entity_id, LengthMode::Percent, 0.0);
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_explode_validation() {
        let cmd = ExplodeCommand::new(vec![]);
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_stretch_validation() {
        let cmd = StretchCommand::new(
            vec![],
            (Point2D::origin(), Point2D::new(10.0, 10.0)),
            Point2D::new(5.0, 5.0),
        );
        assert!(cmd.validate().is_err());
    }
}
