use crate::{
    Command, CommandError, CommandFactory, Entity, EntityId, GeometryDelta, Point2D,
    SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;

/// Command for trimming entities to boundaries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrimCommand {
    pub entity_ids: Vec<EntityId>,
    pub cutting_edge_ids: Vec<EntityId>,
    pub trim_points: Vec<Point2D>,
    original_entities: HashMap<EntityId, Entity>,
}

impl TrimCommand {
    pub fn new(
        entity_ids: Vec<EntityId>,
        cutting_edge_ids: Vec<EntityId>,
        trim_points: Vec<Point2D>,
    ) -> Self {
        Self {
            entity_ids,
            cutting_edge_ids,
            trim_points,
            original_entities: HashMap::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn line_param(&self, line_start: Point2D, line_end: Point2D, point: Point2D) -> Option<f64> {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;
        let length_sq = dx * dx + dy * dy;
        if length_sq < 1e-12 {
            return None;
        }

        Some(((point.x - line_start.x) * dx + (point.y - line_start.y) * dy) / length_sq)
    }

    fn line_line_intersection(
        &self,
        a_start: Point2D,
        a_end: Point2D,
        b_start: Point2D,
        b_end: Point2D,
    ) -> Option<Point2D> {
        let denom = (a_start.x - a_end.x) * (b_start.y - b_end.y)
            - (a_start.y - a_end.y) * (b_start.x - b_end.x);
        if denom.abs() < 1e-12 {
            return None;
        }

        let t = ((a_start.x - b_start.x) * (b_start.y - b_end.y)
            - (a_start.y - b_start.y) * (b_start.x - b_end.x))
            / denom;
        let u = ((a_start.x - b_start.x) * (a_start.y - a_end.y)
            - (a_start.y - b_start.y) * (a_start.x - a_end.x))
            / denom;

        if t < -1e-9 || t > 1.0 + 1e-9 || u < -1e-9 || u > 1.0 + 1e-9 {
            return None;
        }

        Some(Point2D::new(
            a_start.x + t * (a_end.x - a_start.x),
            a_start.y + t * (a_end.y - a_start.y),
        ))
    }

    fn trim_line(
        &self,
        line_start: Point2D,
        line_end: Point2D,
        trim_point: Point2D,
        intersection: Point2D,
    ) -> Option<(Point2D, Point2D)> {
        let t_trim = self.line_param(line_start, line_end, trim_point)?;
        let t_intersection = self.line_param(line_start, line_end, intersection)?;

        if t_trim <= t_intersection {
            Some((intersection, line_end))
        } else {
            Some((line_start, intersection))
        }
    }
}

impl Command for TrimCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for trim".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        for (idx, entity_id) in self.entity_ids.iter().enumerate() {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                let trim_point = if idx < self.trim_points.len() {
                    self.trim_points[idx]
                } else {
                    continue;
                };

                match original_entity {
                    Entity::Line {
                        id,
                        start,
                        end,
                        style,
                        layer,
                    } => {
                        let mut intersections = Vec::new();

                        for cutting_id in &self.cutting_edge_ids {
                            if let Some(edge_entity) = self.original_entities.get(cutting_id) {
                                if let Entity::Line {
                                    start: cut_start,
                                    end: cut_end,
                                    ..
                                } = edge_entity
                                {
                                    if let Some(intersection) = self
                                        .line_line_intersection(*start, *end, *cut_start, *cut_end)
                                    {
                                        intersections.push(intersection);
                                    }
                                }
                            }
                        }

                        if intersections.is_empty() {
                            continue;
                        }

                        let intersection = intersections
                            .iter()
                            .min_by(|a, b| {
                                let da =
                                    (a.x - trim_point.x).powi(2) + (a.y - trim_point.y).powi(2);
                                let db =
                                    (b.x - trim_point.x).powi(2) + (b.y - trim_point.y).powi(2);
                                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                            })
                            .copied();

                        if let Some(intersection) = intersection {
                            if let Some((new_start, new_end)) =
                                self.trim_line(*start, *end, trim_point, intersection)
                            {
                                let trimmed_entity = Entity::Line {
                                    id: *id,
                                    start: new_start,
                                    end: new_end,
                                    style: style.clone(),
                                    layer: layer.clone(),
                                };
                                delta.modify_entity(*entity_id, trimmed_entity);
                            }
                        }
                    }
                    _ => {
                        // For now, only support trimming lines
                        // Other entity types would require more complex intersection calculations
                    }
                }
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
        format!("Trim {} entities", self.entity_ids.len())
    }

    fn command_type(&self) -> &'static str {
        "trim"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for trim".to_string(),
            ));
        }

        if self.cutting_edge_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No cutting edges specified for trim".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for extending entities to boundaries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendCommand {
    pub entity_ids: Vec<EntityId>,
    pub boundary_edge_ids: Vec<EntityId>,
    pub extend_points: Vec<Point2D>,
    original_entities: HashMap<EntityId, Entity>,
}

impl ExtendCommand {
    pub fn new(
        entity_ids: Vec<EntityId>,
        boundary_edge_ids: Vec<EntityId>,
        extend_points: Vec<Point2D>,
    ) -> Self {
        Self {
            entity_ids,
            boundary_edge_ids,
            extend_points,
            original_entities: HashMap::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }
}

impl Command for ExtendCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for extend".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        // Simplified extend implementation - extends lines by a fixed amount
        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                match original_entity {
                    Entity::Line {
                        id,
                        start,
                        end,
                        style,
                        layer,
                    } => {
                        let dx = end.x - start.x;
                        let dy = end.y - start.y;
                        let length = (dx * dx + dy * dy).sqrt();

                        if length > 1e-10 {
                            let extend_factor = 1.2; // Extend by 20%
                            let new_end = Point2D::new(
                                start.x + dx * extend_factor,
                                start.y + dy * extend_factor,
                            );

                            let extended_entity = Entity::Line {
                                id: *id,
                                start: *start,
                                end: new_end,
                                style: style.clone(),
                                layer: layer.clone(),
                            };
                            delta.modify_entity(*entity_id, extended_entity);
                        }
                    }
                    _ => {
                        // For now, only support extending lines
                    }
                }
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
        format!("Extend {} entities", self.entity_ids.len())
    }

    fn command_type(&self) -> &'static str {
        "extend"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for extend".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for filleting (rounding) corners with a radius
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilletCommand {
    pub entity1_id: EntityId,
    pub entity2_id: EntityId,
    pub radius: f64,
    original_entities: HashMap<EntityId, Entity>,
    fillet_arc_id: Option<EntityId>,
}

impl FilletCommand {
    pub fn new(entity1_id: EntityId, entity2_id: EntityId, radius: f64) -> Self {
        Self {
            entity1_id,
            entity2_id,
            radius,
            original_entities: HashMap::new(),
            fillet_arc_id: None,
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        if self.fillet_arc_id.is_none() {
            self.fillet_arc_id = Some(uuid::Uuid::new_v4());
        }
        self
    }

    fn line_intersection(
        &self,
        line1_start: Point2D,
        line1_end: Point2D,
        line2_start: Point2D,
        line2_end: Point2D,
    ) -> Option<Point2D> {
        let dx1 = line1_end.x - line1_start.x;
        let dy1 = line1_end.y - line1_start.y;
        let dx2 = line2_end.x - line2_start.x;
        let dy2 = line2_end.y - line2_start.y;

        let det = dx1 * dy2 - dy1 * dx2;
        if det.abs() < 1e-12 {
            return None;
        }

        let t1 =
            ((line2_start.x - line1_start.x) * dy2 - (line2_start.y - line1_start.y) * dx2) / det;
        Some(Point2D::new(
            line1_start.x + t1 * dx1,
            line1_start.y + t1 * dy1,
        ))
    }

    fn direction_from_intersection(
        &self,
        line_start: Point2D,
        line_end: Point2D,
        intersection: Point2D,
    ) -> Option<(Point2D, Point2D)> {
        let dist_start = (line_start.x - intersection.x).hypot(line_start.y - intersection.y);
        let dist_end = (line_end.x - intersection.x).hypot(line_end.y - intersection.y);

        let keep = if dist_start >= dist_end {
            line_start
        } else {
            line_end
        };
        let dx = keep.x - intersection.x;
        let dy = keep.y - intersection.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-10 {
            return None;
        }

        Some((Point2D::new(dx / len, dy / len), keep))
    }
}

impl Command for FilletCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let entity1 = self.original_entities.get(&self.entity1_id);
        let entity2 = self.original_entities.get(&self.entity2_id);

        if let (
            Some(Entity::Line {
                start: s1,
                end: e1,
                style: style1,
                layer: layer1,
                ..
            }),
            Some(Entity::Line {
                start: s2,
                end: e2,
                style: style2,
                layer: layer2,
                ..
            }),
        ) = (entity1, entity2)
        {
            let arc_id = self.fillet_arc_id.ok_or_else(|| {
                CommandError::ExecutionFailed("Fillet arc ID missing".to_string())
            })?;

            let intersection = self.line_intersection(*s1, *e1, *s2, *e2).ok_or_else(|| {
                CommandError::ExecutionFailed("Fillet lines do not intersect".to_string())
            })?;

            let (dir1, keep1) = self
                .direction_from_intersection(*s1, *e1, intersection)
                .ok_or_else(|| {
                    CommandError::ExecutionFailed("Invalid first line for fillet".to_string())
                })?;
            let (dir2, keep2) = self
                .direction_from_intersection(*s2, *e2, intersection)
                .ok_or_else(|| {
                    CommandError::ExecutionFailed("Invalid second line for fillet".to_string())
                })?;

            let dot = (dir1.x * dir2.x + dir1.y * dir2.y).clamp(-1.0, 1.0);
            let angle = dot.acos();
            if angle.abs() < 1e-8 {
                return Err(CommandError::ExecutionFailed(
                    "Fillet lines are parallel".to_string(),
                ));
            }

            let tan_half = (angle / 2.0).tan();
            if tan_half.abs() < 1e-12 {
                return Err(CommandError::ExecutionFailed(
                    "Fillet angle too small".to_string(),
                ));
            }

            let offset_dist = self.radius / tan_half;
            let keep1_dist = (keep1.x - intersection.x).hypot(keep1.y - intersection.y);
            let keep2_dist = (keep2.x - intersection.x).hypot(keep2.y - intersection.y);
            if offset_dist > keep1_dist || offset_dist > keep2_dist {
                return Err(CommandError::ExecutionFailed(
                    "Fillet radius too large for line lengths".to_string(),
                ));
            }

            let tangent1 = Point2D::new(
                intersection.x + dir1.x * offset_dist,
                intersection.y + dir1.y * offset_dist,
            );
            let tangent2 = Point2D::new(
                intersection.x + dir2.x * offset_dist,
                intersection.y + dir2.y * offset_dist,
            );

            let bisector = Point2D::new(dir1.x + dir2.x, dir1.y + dir2.y);
            let bisector_len = (bisector.x * bisector.x + bisector.y * bisector.y).sqrt();
            if bisector_len < 1e-10 {
                return Err(CommandError::ExecutionFailed(
                    "Fillet bisector invalid".to_string(),
                ));
            }

            let bisector_unit = Point2D::new(bisector.x / bisector_len, bisector.y / bisector_len);
            let center_offset = self.radius / (angle / 2.0).sin();
            let center = Point2D::new(
                intersection.x + bisector_unit.x * center_offset,
                intersection.y + bisector_unit.y * center_offset,
            );

            let start_angle = (tangent1.y - center.y).atan2(tangent1.x - center.x);
            let end_angle = (tangent2.y - center.y).atan2(tangent2.x - center.x);

            let modified_line1 = Entity::Line {
                id: self.entity1_id,
                start: keep1,
                end: tangent1,
                style: style1.clone(),
                layer: layer1.clone(),
            };
            delta.modify_entity(self.entity1_id, modified_line1);

            let modified_line2 = Entity::Line {
                id: self.entity2_id,
                start: keep2,
                end: tangent2,
                style: style2.clone(),
                layer: layer2.clone(),
            };
            delta.modify_entity(self.entity2_id, modified_line2);

            let fillet_arc = Entity::Arc {
                id: arc_id,
                center,
                radius: self.radius,
                start_angle,
                end_angle,
                style: style1.clone(),
                layer: layer1.clone(),
            };
            delta.add_entity(fillet_arc);
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for (entity_id, original_entity) in &self.original_entities {
            delta.modify_entity(*entity_id, original_entity.clone());
        }

        if let Some(arc_id) = self.fillet_arc_id {
            delta.remove_entity(arc_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Fillet with radius {:.2}", self.radius)
    }

    fn command_type(&self) -> &'static str {
        "fillet"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.radius <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Fillet radius must be positive".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for chamfering (beveling) corners
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChamferCommand {
    pub entity1_id: EntityId,
    pub entity2_id: EntityId,
    pub distance1: f64,
    pub distance2: f64,
    original_entities: HashMap<EntityId, Entity>,
    chamfer_line_id: Option<EntityId>,
}

impl ChamferCommand {
    pub fn new(entity1_id: EntityId, entity2_id: EntityId, distance1: f64, distance2: f64) -> Self {
        Self {
            entity1_id,
            entity2_id,
            distance1,
            distance2,
            original_entities: HashMap::new(),
            chamfer_line_id: None,
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        if self.chamfer_line_id.is_none() {
            self.chamfer_line_id = Some(uuid::Uuid::new_v4());
        }
        self
    }

    fn direction_from_intersection(
        &self,
        line_start: Point2D,
        line_end: Point2D,
        intersection: Point2D,
    ) -> Option<(Point2D, Point2D)> {
        let dist_start = (line_start.x - intersection.x).hypot(line_start.y - intersection.y);
        let dist_end = (line_end.x - intersection.x).hypot(line_end.y - intersection.y);

        let keep = if dist_start >= dist_end {
            line_start
        } else {
            line_end
        };
        let dx = keep.x - intersection.x;
        let dy = keep.y - intersection.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-10 {
            return None;
        }

        Some((Point2D::new(dx / len, dy / len), keep))
    }
}

impl Command for ChamferCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let entity1 = self.original_entities.get(&self.entity1_id);
        let entity2 = self.original_entities.get(&self.entity2_id);

        if let (
            Some(Entity::Line {
                start: s1,
                end: e1,
                style: style1,
                layer: layer1,
                ..
            }),
            Some(Entity::Line {
                start: s2,
                end: e2,
                style: style2,
                layer: layer2,
                ..
            }),
        ) = (entity1, entity2)
        {
            let line_id = self.chamfer_line_id.ok_or_else(|| {
                CommandError::ExecutionFailed("Chamfer line ID missing".to_string())
            })?;

            let intersection = {
                let dx1 = e1.x - s1.x;
                let dy1 = e1.y - s1.y;
                let dx2 = e2.x - s2.x;
                let dy2 = e2.y - s2.y;
                let det = dx1 * dy2 - dy1 * dx2;
                if det.abs() < 1e-12 {
                    return Err(CommandError::ExecutionFailed(
                        "Chamfer lines are parallel".to_string(),
                    ));
                }
                let t1 = ((s2.x - s1.x) * dy2 - (s2.y - s1.y) * dx2) / det;
                Point2D::new(s1.x + t1 * dx1, s1.y + t1 * dy1)
            };

            let (dir1, keep1) = self
                .direction_from_intersection(*s1, *e1, intersection)
                .ok_or_else(|| {
                    CommandError::ExecutionFailed("Invalid first line for chamfer".to_string())
                })?;
            let (dir2, keep2) = self
                .direction_from_intersection(*s2, *e2, intersection)
                .ok_or_else(|| {
                    CommandError::ExecutionFailed("Invalid second line for chamfer".to_string())
                })?;

            let keep1_dist = (keep1.x - intersection.x).hypot(keep1.y - intersection.y);
            let keep2_dist = (keep2.x - intersection.x).hypot(keep2.y - intersection.y);
            if self.distance1 > keep1_dist || self.distance2 > keep2_dist {
                return Err(CommandError::ExecutionFailed(
                    "Chamfer distances too large for line lengths".to_string(),
                ));
            }

            let chamfer_point1 = Point2D::new(
                intersection.x + dir1.x * self.distance1,
                intersection.y + dir1.y * self.distance1,
            );
            let chamfer_point2 = Point2D::new(
                intersection.x + dir2.x * self.distance2,
                intersection.y + dir2.y * self.distance2,
            );

            let modified_line1 = Entity::Line {
                id: self.entity1_id,
                start: keep1,
                end: chamfer_point1,
                style: style1.clone(),
                layer: layer1.clone(),
            };
            delta.modify_entity(self.entity1_id, modified_line1);

            let modified_line2 = Entity::Line {
                id: self.entity2_id,
                start: keep2,
                end: chamfer_point2,
                style: style2.clone(),
                layer: layer2.clone(),
            };
            delta.modify_entity(self.entity2_id, modified_line2);

            let chamfer_line = Entity::Line {
                id: line_id,
                start: chamfer_point1,
                end: chamfer_point2,
                style: style1.clone(),
                layer: layer1.clone(),
            };
            delta.add_entity(chamfer_line);
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for (entity_id, original_entity) in &self.original_entities {
            delta.modify_entity(*entity_id, original_entity.clone());
        }

        if let Some(line_id) = self.chamfer_line_id {
            delta.remove_entity(line_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        format!(
            "Chamfer with distances {:.2} and {:.2}",
            self.distance1, self.distance2
        )
    }

    fn command_type(&self) -> &'static str {
        "chamfer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.distance1 <= 0.0 || self.distance2 <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Chamfer distances must be positive".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for offsetting entities (creating parallel copies at a distance)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffsetCommand {
    pub entity_ids: Vec<EntityId>,
    pub distance: f64,
    pub side_point: Point2D,
    original_entities: HashMap<EntityId, Entity>,
    new_entity_ids: Vec<EntityId>,
}

impl OffsetCommand {
    pub fn new(entity_ids: Vec<EntityId>, distance: f64, side_point: Point2D) -> Self {
        Self {
            entity_ids,
            distance,
            side_point,
            original_entities: HashMap::new(),
            new_entity_ids: Vec::new(),
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        if self.new_entity_ids.is_empty() {
            for entity_id in &self.entity_ids {
                if let Some(entity) = self.original_entities.get(entity_id) {
                    if Self::is_offset_supported(entity) {
                        self.new_entity_ids.push(uuid::Uuid::new_v4());
                    }
                }
            }
        }
        self
    }

    fn is_offset_supported(entity: &Entity) -> bool {
        matches!(
            entity,
            Entity::Line { .. }
                | Entity::Circle { .. }
                | Entity::Arc { .. }
                | Entity::Polyline { .. }
        )
    }

    fn offset_line(&self, start: Point2D, end: Point2D) -> (Point2D, Point2D) {
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let length = (dx * dx + dy * dy).sqrt();

        if length < 1e-10 {
            return (start, end);
        }

        // Perpendicular vector
        let perp_x = -dy / length;
        let perp_y = dx / length;

        // Determine offset direction based on side point
        let mid_x = (start.x + end.x) / 2.0;
        let mid_y = (start.y + end.y) / 2.0;

        let to_side_x = self.side_point.x - mid_x;
        let to_side_y = self.side_point.y - mid_y;

        let dot = perp_x * to_side_x + perp_y * to_side_y;
        let direction = if dot > 0.0 { 1.0 } else { -1.0 };

        let offset_x = perp_x * self.distance * direction;
        let offset_y = perp_y * self.distance * direction;

        (
            Point2D::new(start.x + offset_x, start.y + offset_y),
            Point2D::new(end.x + offset_x, end.y + offset_y),
        )
    }

    fn offset_circle(&self, center: Point2D, radius: f64) -> (Point2D, f64) {
        let dx = self.side_point.x - center.x;
        let dy = self.side_point.y - center.y;
        let dist_to_side = (dx * dx + dy * dy).sqrt();

        let new_radius = if dist_to_side > radius {
            // Offset outward
            radius + self.distance
        } else {
            // Offset inward
            (radius - self.distance).max(0.1)
        };

        (center, new_radius)
    }
}

impl Command for OffsetCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for offset".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();
        let mut id_index = 0;
        let expected_count = self.new_entity_ids.len();

        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                if !Self::is_offset_supported(original_entity) {
                    continue;
                }

                let new_id = *self.new_entity_ids.get(id_index).ok_or_else(|| {
                    CommandError::ExecutionFailed("Offset command ID mismatch".to_string())
                })?;
                id_index += 1;

                match original_entity {
                    Entity::Line {
                        start,
                        end,
                        style,
                        layer,
                        ..
                    } => {
                        let (new_start, new_end) = self.offset_line(*start, *end);
                        let offset_line = Entity::Line {
                            id: new_id,
                            start: new_start,
                            end: new_end,
                            style: style.clone(),
                            layer: layer.clone(),
                        };
                        delta.add_entity(offset_line);
                    }
                    Entity::Circle {
                        center,
                        radius,
                        style,
                        layer,
                        ..
                    } => {
                        let (new_center, new_radius) = self.offset_circle(*center, *radius);
                        let offset_circle = Entity::Circle {
                            id: new_id,
                            center: new_center,
                            radius: new_radius,
                            style: style.clone(),
                            layer: layer.clone(),
                        };
                        delta.add_entity(offset_circle);
                    }
                    Entity::Arc {
                        center,
                        radius,
                        start_angle,
                        end_angle,
                        style,
                        layer,
                        ..
                    } => {
                        let (new_center, new_radius) = self.offset_circle(*center, *radius);
                        let offset_arc = Entity::Arc {
                            id: new_id,
                            center: new_center,
                            radius: new_radius,
                            start_angle: *start_angle,
                            end_angle: *end_angle,
                            style: style.clone(),
                            layer: layer.clone(),
                        };
                        delta.add_entity(offset_arc);
                    }
                    Entity::Polyline {
                        points,
                        bulges,
                        closed,
                        style,
                        layer,
                        ..
                    } => {
                        if points.len() < 2 {
                            continue;
                        }

                        // Simplified polyline offset - offset each segment
                        let mut new_points = Vec::new();
                        for i in 0..points.len() - 1 {
                            let (start, _) = self.offset_line(points[i], points[i + 1]);
                            new_points.push(start);
                        }
                        if let Some(last_point) = points.last() {
                            if let Some(second_last) = points.get(points.len() - 2) {
                                let (_, end) = self.offset_line(*second_last, *last_point);
                                new_points.push(end);
                            }
                        }

                        if !new_points.is_empty() {
                            let offset_polyline = Entity::Polyline {
                                id: new_id,
                                points: new_points,
                                bulges: bulges.clone(),
                                closed: *closed,
                                style: style.clone(),
                                layer: layer.clone(),
                            };
                            delta.add_entity(offset_polyline);
                        }
                    }
                    _ => {}
                }
            }
        }

        if id_index != expected_count {
            return Err(CommandError::ExecutionFailed(
                "Offset command ID mismatch".to_string(),
            ));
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
        format!(
            "Offset {} entities by {:.2}",
            self.entity_ids.len(),
            self.distance
        )
    }

    fn command_type(&self) -> &'static str {
        "offset"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for offset".to_string(),
            ));
        }

        if self.distance <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Offset distance must be positive".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for breaking entities at specified points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakCommand {
    pub entity_id: EntityId,
    pub break_point1: Point2D,
    pub break_point2: Option<Point2D>,
    original_entity: Option<Entity>,
    new_entity_ids: Vec<EntityId>,
}

impl BreakCommand {
    pub fn new(entity_id: EntityId, break_point1: Point2D, break_point2: Option<Point2D>) -> Self {
        Self {
            entity_id,
            break_point1,
            break_point2,
            original_entity: None,
            new_entity_ids: Vec::new(),
        }
    }

    pub fn with_original_entity(mut self, entity: Entity) -> Self {
        self.original_entity = Some(entity);
        self
    }

    fn project_point_on_line(
        &self,
        point: Point2D,
        line_start: Point2D,
        line_end: Point2D,
    ) -> Point2D {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;
        let length_sq = dx * dx + dy * dy;

        if length_sq < 1e-10 {
            return line_start;
        }

        let t = ((point.x - line_start.x) * dx + (point.y - line_start.y) * dy) / length_sq;
        let t = t.clamp(0.0, 1.0);

        Point2D::new(line_start.x + t * dx, line_start.y + t * dy)
    }
}

impl Command for BreakCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            match original_entity {
                Entity::Line {
                    start,
                    end,
                    style,
                    layer,
                    ..
                } => {
                    let proj_point1 = self.project_point_on_line(self.break_point1, *start, *end);

                    if let Some(break_point2) = self.break_point2 {
                        let proj_point2 = self.project_point_on_line(break_point2, *start, *end);

                        // Create two line segments
                        let segment1 = Entity::Line {
                            id: uuid::Uuid::new_v4(),
                            start: *start,
                            end: proj_point1,
                            style: style.clone(),
                            layer: layer.clone(),
                        };

                        let segment2 = Entity::Line {
                            id: uuid::Uuid::new_v4(),
                            start: proj_point2,
                            end: *end,
                            style: style.clone(),
                            layer: layer.clone(),
                        };

                        delta.remove_entity(self.entity_id);
                        delta.add_entity(segment1);
                        delta.add_entity(segment2);
                    } else {
                        // Break at single point - create one segment
                        let segment = Entity::Line {
                            id: uuid::Uuid::new_v4(),
                            start: *start,
                            end: proj_point1,
                            style: style.clone(),
                            layer: layer.clone(),
                        };

                        delta.remove_entity(self.entity_id);
                        delta.add_entity(segment);
                    }
                }
                Entity::Circle {
                    center,
                    radius,
                    style,
                    layer,
                    ..
                } => {
                    // Convert circle to arc when breaking
                    let angle1 =
                        (self.break_point1.y - center.y).atan2(self.break_point1.x - center.x);
                    let angle2 = if let Some(bp2) = self.break_point2 {
                        (bp2.y - center.y).atan2(bp2.x - center.x)
                    } else {
                        angle1 + std::f64::consts::PI
                    };

                    let arc = Entity::Arc {
                        id: uuid::Uuid::new_v4(),
                        center: *center,
                        radius: *radius,
                        start_angle: angle1,
                        end_angle: angle2,
                        style: style.clone(),
                        layer: layer.clone(),
                    };

                    delta.remove_entity(self.entity_id);
                    delta.add_entity(arc);
                }
                _ => {
                    // Other entity types not supported for break yet
                }
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(original_entity) = &self.original_entity {
            delta.add_entity(original_entity.clone());
        }

        for entity_id in &self.new_entity_ids {
            delta.remove_entity(*entity_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.break_point2.is_some() {
            "Break entity at two points".to_string()
        } else {
            "Break entity at point".to_string()
        }
    }

    fn command_type(&self) -> &'static str {
        "break"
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

/// Command for joining collinear or continuous entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinCommand {
    pub entity_ids: Vec<EntityId>,
    original_entities: HashMap<EntityId, Entity>,
    joined_entity_id: Option<EntityId>,
}

impl JoinCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self {
            entity_ids,
            original_entities: HashMap::new(),
            joined_entity_id: None,
        }
    }

    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    fn are_lines_collinear(
        &self,
        line1_start: Point2D,
        line1_end: Point2D,
        line2_start: Point2D,
        line2_end: Point2D,
    ) -> bool {
        let dx1 = line1_end.x - line1_start.x;
        let dy1 = line1_end.y - line1_start.y;
        let dx2 = line2_end.x - line2_start.x;
        let dy2 = line2_end.y - line2_start.y;

        // Check if vectors are parallel
        let cross = dx1 * dy2 - dy1 * dx2;
        if cross.abs() > 1e-6 {
            return false;
        }

        // Check if lines are on the same line
        let dx = line2_start.x - line1_start.x;
        let dy = line2_start.y - line1_start.y;
        let cross2 = dx1 * dy - dy1 * dx;

        cross2.abs() < 1e-6
    }
}

impl Command for JoinCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.len() < 2 {
            return Err(CommandError::InvalidParameters(
                "At least 2 entities required for join".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        // Collect all line entities
        let mut lines: Vec<(Point2D, Point2D, crate::LineStyle, String)> = Vec::new();
        for entity_id in &self.entity_ids {
            if let Some(Entity::Line {
                start,
                end,
                style,
                layer,
                ..
            }) = self.original_entities.get(entity_id)
            {
                lines.push((*start, *end, style.clone(), layer.clone()));
            }
        }

        if lines.len() >= 2 {
            // Check if all lines are collinear and connected
            let mut can_join = true;
            for i in 0..lines.len() - 1 {
                if !self.are_lines_collinear(lines[i].0, lines[i].1, lines[i + 1].0, lines[i + 1].1)
                {
                    can_join = false;
                    break;
                }
            }

            if can_join {
                // Find the overall start and end points
                let mut all_points = Vec::new();
                for (start, end, _, _) in &lines {
                    all_points.push(*start);
                    all_points.push(*end);
                }

                // Find the two endpoints (points that appear only once)
                let mut endpoints = Vec::new();
                for point in &all_points {
                    let count = all_points
                        .iter()
                        .filter(|p| {
                            let dx = p.x - point.x;
                            let dy = p.y - point.y;
                            (dx * dx + dy * dy).sqrt() < 1e-6
                        })
                        .count();

                    if count == 1 {
                        endpoints.push(*point);
                    }
                }

                if endpoints.len() == 2 {
                    // Create joined line
                    let joined_line = Entity::Line {
                        id: uuid::Uuid::new_v4(),
                        start: endpoints[0],
                        end: endpoints[1],
                        style: lines[0].2.clone(),
                        layer: lines[0].3.clone(),
                    };

                    // Remove original entities
                    for entity_id in &self.entity_ids {
                        delta.remove_entity(*entity_id);
                    }

                    delta.add_entity(joined_line);
                }
            }
        }

        // Try to join polylines
        let mut polyline_points: Vec<Point2D> = Vec::new();
        let mut polyline_style = None;
        let mut polyline_layer = None;

        for entity_id in &self.entity_ids {
            if let Some(Entity::Polyline {
                points,
                style,
                layer,
                ..
            }) = self.original_entities.get(entity_id)
            {
                if polyline_style.is_none() {
                    polyline_style = Some(style.clone());
                    polyline_layer = Some(layer.clone());
                }
                polyline_points.extend(points.iter());
            }
        }

        if polyline_points.len() > 2 {
            if let (Some(style), Some(layer)) = (polyline_style, polyline_layer) {
                let bulges = vec![0.0; polyline_points.len()];
                let joined_polyline = Entity::Polyline {
                    id: uuid::Uuid::new_v4(),
                    points: polyline_points,
                    bulges,
                    closed: false,
                    style,
                    layer,
                };

                for entity_id in &self.entity_ids {
                    delta.remove_entity(*entity_id);
                }

                delta.add_entity(joined_polyline);
            }
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if let Some(joined_id) = self.joined_entity_id {
            delta.remove_entity(joined_id);
        }

        for (_entity_id, original_entity) in &self.original_entities {
            delta.add_entity(original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Join {} entities", self.entity_ids.len())
    }

    fn command_type(&self) -> &'static str {
        "join"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.len() < 2 {
            return Err(CommandError::ValidationFailed(
                "At least 2 entities required for join".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Factory for creating geometry editing commands from serialized data
pub struct GeometryEditingCommandFactory;

impl CommandFactory for GeometryEditingCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "trim" => {
                let cmd: TrimCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "extend" => {
                let cmd: ExtendCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "fillet" => {
                let cmd: FilletCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "chamfer" => {
                let cmd: ChamferCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "offset" => {
                let cmd: OffsetCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "break" => {
                let cmd: BreakCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "join" => {
                let cmd: JoinCommand = serde_json::from_str(&serializable.data)?;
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
        vec![
            "trim", "extend", "fillet", "chamfer", "offset", "break", "join",
        ]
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
    fn test_trim_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let cutting_id = uuid::Uuid::new_v4();
        let cutting_edge =
            create_test_line(cutting_id, Point2D::new(5.0, -5.0), Point2D::new(5.0, 5.0));
        let trim_point = Point2D::new(3.0, 0.0);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);
        original_entities.insert(cutting_id, cutting_edge);

        let cmd = TrimCommand::new(vec![entity_id], vec![cutting_id], vec![trim_point])
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "trim");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);
        if let Entity::Line { start, end, .. } = &delta.modified[0].1 {
            assert!((start.x - 5.0).abs() < 1e-6);
            assert!((start.y - 0.0).abs() < 1e-6);
            assert!((end.x - 10.0).abs() < 1e-6);
            assert!((end.y - 0.0).abs() < 1e-6);
        } else {
            panic!("Expected trimmed line entity");
        }
    }

    #[test]
    fn test_extend_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = ExtendCommand::new(vec![entity_id], vec![], vec![])
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "extend");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);
    }

    #[test]
    fn test_fillet_command() {
        let entity1_id = uuid::Uuid::new_v4();
        let entity2_id = uuid::Uuid::new_v4();
        let entity1 = create_test_line(entity1_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let entity2 = create_test_line(
            entity2_id,
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        );

        let mut original_entities = HashMap::new();
        original_entities.insert(entity1_id, entity1);
        original_entities.insert(entity2_id, entity2);

        let cmd = FilletCommand::new(entity1_id, entity2_id, 2.0)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "fillet");
        assert!(cmd.validate().is_ok());

        let arc_id = cmd.fillet_arc_id.expect("Fillet arc ID should be set");
        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);
        assert_eq!(delta.added[0].id(), arc_id);

        let undo = cmd.undo().unwrap();
        assert!(undo.removed.contains(&arc_id));
    }

    #[test]
    fn test_chamfer_command() {
        let entity1_id = uuid::Uuid::new_v4();
        let entity2_id = uuid::Uuid::new_v4();
        let entity1 = create_test_line(entity1_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let entity2 = create_test_line(
            entity2_id,
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        );

        let mut original_entities = HashMap::new();
        original_entities.insert(entity1_id, entity1);
        original_entities.insert(entity2_id, entity2);

        let cmd = ChamferCommand::new(entity1_id, entity2_id, 2.0, 2.0)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "chamfer");
        assert!(cmd.validate().is_ok());

        let line_id = cmd.chamfer_line_id.expect("Chamfer line ID should be set");
        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);
        assert_eq!(delta.added[0].id(), line_id);

        let undo = cmd.undo().unwrap();
        assert!(undo.removed.contains(&line_id));
    }

    #[test]
    fn test_offset_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let side_point = Point2D::new(5.0, 5.0);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = OffsetCommand::new(vec![entity_id], 2.0, side_point)
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "offset");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);
        assert_eq!(cmd.new_entity_ids.len(), 1);
        assert_eq!(delta.added[0].id(), cmd.new_entity_ids[0]);

        let undo = cmd.undo().unwrap();
        assert!(undo.removed.contains(&cmd.new_entity_ids[0]));

        if let Entity::Line { start, end, .. } = &delta.added[0] {
            // Offset line should be parallel and 2 units away
            assert!((start.y - 2.0).abs() < 0.1);
            assert!((end.y - 2.0).abs() < 0.1);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_break_command() {
        let entity_id = uuid::Uuid::new_v4();
        let entity = create_test_line(entity_id, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let break_point1 = Point2D::new(3.0, 0.0);
        let break_point2 = Point2D::new(7.0, 0.0);

        let cmd = BreakCommand::new(entity_id, break_point1, Some(break_point2))
            .with_original_entity(entity);

        assert_eq!(cmd.command_type(), "break");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        // Should remove original and add two segments
        assert_eq!(delta.removed.len(), 1);
        assert_eq!(delta.added.len(), 2);
    }

    #[test]
    fn test_join_command() {
        let entity1_id = uuid::Uuid::new_v4();
        let entity2_id = uuid::Uuid::new_v4();
        let entity1 = create_test_line(entity1_id, Point2D::new(0.0, 0.0), Point2D::new(5.0, 0.0));
        let entity2 = create_test_line(entity2_id, Point2D::new(5.0, 0.0), Point2D::new(10.0, 0.0));

        let mut original_entities = HashMap::new();
        original_entities.insert(entity1_id, entity1);
        original_entities.insert(entity2_id, entity2);

        let cmd = JoinCommand::new(vec![entity1_id, entity2_id])
            .with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "join");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        // Should remove originals and add joined line
        assert!(delta.removed.len() >= 2 || delta.added.len() >= 1);
    }

    #[test]
    fn test_offset_validation() {
        let cmd = OffsetCommand::new(vec![], 2.0, Point2D::origin());
        assert!(cmd.validate().is_err());

        let entity_id = uuid::Uuid::new_v4();
        let cmd = OffsetCommand::new(vec![entity_id], -1.0, Point2D::origin());
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_fillet_validation() {
        let entity1_id = uuid::Uuid::new_v4();
        let entity2_id = uuid::Uuid::new_v4();

        let cmd = FilletCommand::new(entity1_id, entity2_id, -1.0);
        assert!(cmd.validate().is_err());

        let cmd = FilletCommand::new(entity1_id, entity2_id, 0.0);
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_join_validation() {
        let cmd = JoinCommand::new(vec![]);
        assert!(cmd.validate().is_err());

        let entity_id = uuid::Uuid::new_v4();
        let cmd = JoinCommand::new(vec![entity_id]);
        assert!(cmd.validate().is_err());
    }
}
