use crate::{
    Command, CommandError, CommandFactory, Entity, EntityId, GeometryDelta, HatchBoundaryPath,
    Point2D, SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;

/// Command for moving entities by a specified offset
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveCommand {
    pub entity_ids: Vec<EntityId>,
    pub offset: Point2D,
    original_entities: HashMap<EntityId, Entity>,
}

impl MoveCommand {
    pub fn new(entity_ids: Vec<EntityId>, offset: Point2D) -> Self {
        Self {
            entity_ids,
            offset,
            original_entities: HashMap::new(),
        }
    }

    /// Create a move command for a single entity
    pub fn single(entity_id: EntityId, offset: Point2D) -> Self {
        Self::new(vec![entity_id], offset)
    }

    /// Set the original entities for undo purposes
    pub fn with_original_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.original_entities = entities;
        self
    }

    /// Apply the move offset to an entity
    fn move_entity(&self, entity: &Entity) -> Entity {
        let offset_x = self.offset.x;
        let offset_y = self.offset.y;

        match entity {
            Entity::Line {
                id,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: *id,
                start: Point2D::new(start.x + offset_x, start.y + offset_y),
                end: Point2D::new(end.x + offset_x, end.y + offset_y),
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
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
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
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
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
                let new_points = points
                    .iter()
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                    .collect();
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
                center: Point2D::new(center.x + offset_x, center.y + offset_y),
                major_axis: major_axis.clone(),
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
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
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
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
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
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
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
                            vertices: vertices
                                .iter()
                                .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                                .collect(),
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
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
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
                position: Point2D::new(position.x + offset_x, position.y + offset_y),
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
                start: Point2D::new(start.x + offset_x, start.y + offset_y),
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
                point1: Point2D::new(point1.x + offset_x, point1.y + offset_y),
                point2: Point2D::new(point2.x + offset_x, point2.y + offset_y),
                point3: Point2D::new(point3.x + offset_x, point3.y + offset_y),
                point4: Point2D::new(point4.x + offset_x, point4.y + offset_y),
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
                let new_vertices = vertices
                    .iter()
                    .map(|p| Point2D::new(p.x + offset_x, p.y + offset_y))
                    .collect();
                Entity::Leader {
                    id: *id,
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

impl Command for MoveCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for move".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        // For each entity, create a modified version with the offset applied
        for entity_id in &self.entity_ids {
            if let Some(original_entity) = self.original_entities.get(entity_id) {
                let moved_entity = self.move_entity(original_entity);
                delta.modify_entity(*entity_id, moved_entity);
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

        // Restore original entities
        for (entity_id, original_entity) in &self.original_entities {
            delta.modify_entity(*entity_id, original_entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.entity_ids.len() == 1 {
            format!(
                "Move entity by ({:.2}, {:.2})",
                self.offset.x, self.offset.y
            )
        } else {
            format!(
                "Move {} entities by ({:.2}, {:.2})",
                self.entity_ids.len(),
                self.offset.x,
                self.offset.y
            )
        }
    }

    fn command_type(&self) -> &'static str {
        "move"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for move".to_string(),
            ));
        }

        if self.offset.x == 0.0 && self.offset.y == 0.0 {
            return Err(CommandError::ValidationFailed(
                "Move offset cannot be zero".to_string(),
            ));
        }

        Ok(())
    }

    fn can_merge_with(&self, other: &dyn Command) -> bool {
        if let Some(other_move) = other.as_any().downcast_ref::<MoveCommand>() {
            // Can merge if operating on the same entities
            self.entity_ids == other_move.entity_ids
        } else {
            false
        }
    }

    fn merge_with(&mut self, other: Box<dyn Command>) -> Result<(), CommandError> {
        // First check if we can merge by looking at the reference
        if let Some(other_move) = other.as_any().downcast_ref::<MoveCommand>() {
            if self.entity_ids == other_move.entity_ids {
                // Combine the offsets
                self.offset.x += other_move.offset.x;
                self.offset.y += other_move.offset.y;
                Ok(())
            } else {
                Err(CommandError::ExecutionFailed(
                    "Cannot merge moves on different entities".to_string(),
                ))
            }
        } else {
            Err(CommandError::ExecutionFailed(
                "Cannot merge with non-move command".to_string(),
            ))
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for deleting entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteCommand {
    pub entity_ids: Vec<EntityId>,
    deleted_entities: HashMap<EntityId, Entity>,
}

impl DeleteCommand {
    pub fn new(entity_ids: Vec<EntityId>) -> Self {
        Self {
            entity_ids,
            deleted_entities: HashMap::new(),
        }
    }

    /// Create a delete command for a single entity
    pub fn single(entity_id: EntityId) -> Self {
        Self::new(vec![entity_id])
    }

    /// Set the entities to be deleted for undo purposes
    pub fn with_entities(mut self, entities: HashMap<EntityId, Entity>) -> Self {
        self.deleted_entities = entities;
        self
    }
}

impl Command for DeleteCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No entities specified for deletion".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        // Mark all entities for removal
        for entity_id in &self.entity_ids {
            delta.remove_entity(*entity_id);
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        // Restore deleted entities
        for (_entity_id, entity) in &self.deleted_entities {
            delta.add_entity(entity.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.entity_ids.len() == 1 {
            "Delete entity".to_string()
        } else {
            format!("Delete {} entities", self.entity_ids.len())
        }
    }

    fn command_type(&self) -> &'static str {
        "delete"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "No entities specified for deletion".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Validator for command constraints and business rules
pub struct CommandValidator {
    /// Minimum distance for move operations
    pub min_move_distance: f64,
    /// Maximum number of entities in batch operations
    pub max_batch_size: usize,
}

impl CommandValidator {
    pub fn new() -> Self {
        Self {
            min_move_distance: 0.001, // Minimum meaningful move distance
            max_batch_size: 1000,     // Maximum entities in one operation
        }
    }

    /// Validate a move command against constraints
    pub fn validate_move(&self, command: &MoveCommand) -> Result<(), CommandError> {
        // Check batch size
        if command.entity_ids.len() > self.max_batch_size {
            return Err(CommandError::ValidationFailed(format!(
                "Batch size {} exceeds maximum {}",
                command.entity_ids.len(),
                self.max_batch_size
            )));
        }

        // Check minimum move distance
        let distance = (command.offset.x.powi(2) + command.offset.y.powi(2)).sqrt();
        if distance < self.min_move_distance {
            return Err(CommandError::ValidationFailed(format!(
                "Move distance {:.6} is below minimum {:.6}",
                distance, self.min_move_distance
            )));
        }

        Ok(())
    }

    /// Validate a delete command against constraints
    pub fn validate_delete(&self, command: &DeleteCommand) -> Result<(), CommandError> {
        // Check batch size
        if command.entity_ids.len() > self.max_batch_size {
            return Err(CommandError::ValidationFailed(format!(
                "Batch size {} exceeds maximum {}",
                command.entity_ids.len(),
                self.max_batch_size
            )));
        }

        Ok(())
    }
}

impl Default for CommandValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// Batch command executor for multiple entity operations
pub struct BatchCommandExecutor {
    validator: CommandValidator,
}

impl BatchCommandExecutor {
    pub fn new() -> Self {
        Self {
            validator: CommandValidator::new(),
        }
    }

    pub fn with_validator(validator: CommandValidator) -> Self {
        Self { validator }
    }

    /// Execute a move operation on multiple entities
    pub fn execute_batch_move(
        &self,
        entities: &HashMap<EntityId, Entity>,
        entity_ids: Vec<EntityId>,
        offset: Point2D,
    ) -> Result<Box<dyn Command>, CommandError> {
        // Filter entities that actually exist
        let mut valid_entities = HashMap::new();
        let mut valid_ids = Vec::new();

        for entity_id in entity_ids {
            if let Some(entity) = entities.get(&entity_id) {
                valid_entities.insert(entity_id, entity.clone());
                valid_ids.push(entity_id);
            }
        }

        if valid_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No valid entities found for move".to_string(),
            ));
        }

        let command = MoveCommand::new(valid_ids, offset).with_original_entities(valid_entities);

        // Validate the command
        self.validator.validate_move(&command)?;
        command.validate()?;

        Ok(Box::new(command))
    }

    /// Execute a delete operation on multiple entities
    pub fn execute_batch_delete(
        &self,
        entities: &HashMap<EntityId, Entity>,
        entity_ids: Vec<EntityId>,
    ) -> Result<Box<dyn Command>, CommandError> {
        // Filter entities that actually exist
        let mut valid_entities = HashMap::new();
        let mut valid_ids = Vec::new();

        for entity_id in entity_ids {
            if let Some(entity) = entities.get(&entity_id) {
                valid_entities.insert(entity_id, entity.clone());
                valid_ids.push(entity_id);
            }
        }

        if valid_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "No valid entities found for deletion".to_string(),
            ));
        }

        let command = DeleteCommand::new(valid_ids).with_entities(valid_entities);

        // Validate the command
        self.validator.validate_delete(&command)?;
        command.validate()?;

        Ok(Box::new(command))
    }
}

impl Default for BatchCommandExecutor {
    fn default() -> Self {
        Self::new()
    }
}

/// Factory for creating editing commands from serialized data
pub struct EditingCommandFactory;

impl CommandFactory for EditingCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "move" => {
                let cmd: MoveCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "delete" => {
                let cmd: DeleteCommand = serde_json::from_str(&serializable.data)?;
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
        vec!["move", "delete"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;
    use uuid::Uuid;

    fn create_test_entity(id: EntityId) -> Entity {
        Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        }
    }

    #[test]
    fn test_move_command() {
        let entity_id = Uuid::new_v4();
        let entity = create_test_entity(entity_id);
        let offset = Point2D::new(5.0, 3.0);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = MoveCommand::single(entity_id, offset).with_original_entities(original_entities);

        assert_eq!(cmd.command_type(), "move");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 1);

        let (modified_id, modified_entity) = &delta.modified[0];
        assert_eq!(*modified_id, entity_id);

        if let Entity::Line { start, end, .. } = modified_entity {
            assert_eq!(start.x, 5.0);
            assert_eq!(start.y, 3.0);
            assert_eq!(end.x, 15.0);
            assert_eq!(end.y, 13.0);
        } else {
            panic!("Expected line entity");
        }
    }

    #[test]
    fn test_delete_command() {
        let entity_id = Uuid::new_v4();
        let entity = create_test_entity(entity_id);

        let mut entities = HashMap::new();
        entities.insert(entity_id, entity);

        let cmd = DeleteCommand::single(entity_id).with_entities(entities);

        assert_eq!(cmd.command_type(), "delete");
        assert!(cmd.validate().is_ok());

        let delta = cmd.execute().unwrap();
        assert_eq!(delta.removed.len(), 1);
        assert_eq!(delta.removed[0], entity_id);

        // Test undo
        let undo_delta = cmd.undo().unwrap();
        assert_eq!(undo_delta.added.len(), 1);
        assert_eq!(undo_delta.added[0].id(), entity_id);
    }

    #[test]
    fn test_command_validation() {
        // Test invalid move (zero offset)
        let entity_id = Uuid::new_v4();
        let invalid_move = MoveCommand::single(entity_id, Point2D::new(0.0, 0.0));
        assert!(invalid_move.validate().is_err());

        // Test invalid delete (no entities)
        let invalid_delete = DeleteCommand::new(vec![]);
        assert!(invalid_delete.validate().is_err());
    }

    #[test]
    fn test_batch_operations() {
        let executor = BatchCommandExecutor::new();
        let mut entities = HashMap::new();

        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        entities.insert(id1, create_test_entity(id1));
        entities.insert(id2, create_test_entity(id2));

        // Test batch move
        let move_cmd = executor
            .execute_batch_move(&entities, vec![id1, id2], Point2D::new(1.0, 1.0))
            .unwrap();

        let delta = move_cmd.execute().unwrap();
        assert_eq!(delta.modified.len(), 2);

        // Test batch delete
        let delete_cmd = executor
            .execute_batch_delete(&entities, vec![id1, id2])
            .unwrap();
        let delta = delete_cmd.execute().unwrap();
        assert_eq!(delta.removed.len(), 2);
    }

    #[test]
    fn test_command_merging() {
        let entity_id = Uuid::new_v4();
        let entity = create_test_entity(entity_id);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let mut cmd1 = MoveCommand::single(entity_id, Point2D::new(1.0, 1.0))
            .with_original_entities(original_entities.clone());
        let cmd2 = MoveCommand::single(entity_id, Point2D::new(2.0, 2.0))
            .with_original_entities(original_entities);

        assert!(cmd1.can_merge_with(&cmd2));
        cmd1.merge_with(Box::new(cmd2)).unwrap();

        // After merging, the offset should be combined
        assert_eq!(cmd1.offset.x, 3.0);
        assert_eq!(cmd1.offset.y, 3.0);
    }

    #[test]
    fn test_command_serialization() {
        let entity_id = Uuid::new_v4();
        let entity = create_test_entity(entity_id);

        let mut original_entities = HashMap::new();
        original_entities.insert(entity_id, entity);

        let cmd = MoveCommand::single(entity_id, Point2D::new(5.0, 5.0))
            .with_original_entities(original_entities);

        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = EditingCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();

        assert_eq!(cmd.command_type(), deserialized.command_type());
        assert_eq!(cmd.description(), deserialized.description());
    }
}
