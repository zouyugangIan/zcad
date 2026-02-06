use crate::{
    BlockDefinition, Command, CommandError, CommandFactory, Entity, GeometryDelta, LineStyle,
    Point2D, SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use uuid::Uuid;

/// Command for creating a block definition from selected entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBlockCommand {
    pub name: String,
    pub base_point: Point2D,
    pub entity_ids: Vec<Uuid>,
    /// Stored entities for undo
    stored_entities: Vec<Entity>,
}

impl CreateBlockCommand {
    pub fn new(name: String, base_point: Point2D, entity_ids: Vec<Uuid>) -> Self {
        Self {
            name,
            base_point,
            entity_ids,
            stored_entities: Vec::new(),
        }
    }
}

impl Command for CreateBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Validate block name
        if self.name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.entity_ids.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block must contain at least one entity".to_string(),
            ));
        }

        // Note: In a real implementation, we would need access to the current geometry
        // to extract the entities. For now, we'll create a delta that signals block creation.
        // The actual implementation would need to be integrated with the scene/geometry manager.

        let delta = GeometryDelta::new();
        // Block creation is handled at the GeometryData level
        // This command serves as a record for undo/redo

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Remove the block definition
        let delta = GeometryDelta::new();
        // Block removal would be handled at the GeometryData level
        Ok(delta)
    }

    fn description(&self) -> String {
        format!(
            "Create block '{}' with {} entities",
            self.name,
            self.entity_ids.len()
        )
    }

    fn command_type(&self) -> &'static str {
        "create_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.entity_ids.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block must contain at least one entity".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for inserting a block instance into the drawing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsertBlockCommand {
    pub block_name: String,
    pub position: Point2D,
    pub scale: Point2D,
    pub rotation: f64,
    pub layer: String,
    pub style: LineStyle,
    pub explode_on_insert: bool,
    entity_id: Option<Uuid>,
    /// Stored exploded entities if explode_on_insert is true
    exploded_entities: Vec<Entity>,
}

impl InsertBlockCommand {
    pub fn new(
        block_name: String,
        position: Point2D,
        scale: Point2D,
        rotation: f64,
        layer: String,
        style: LineStyle,
        explode_on_insert: bool,
    ) -> Self {
        Self {
            block_name,
            position,
            scale,
            rotation,
            layer,
            style,
            explode_on_insert,
            entity_id: None,
            exploded_entities: Vec::new(),
        }
    }

    /// Create with default scale (1.0, 1.0) and no rotation
    pub fn new_simple(
        block_name: String,
        position: Point2D,
        layer: String,
        style: LineStyle,
    ) -> Self {
        Self::new(
            block_name,
            position,
            Point2D::new(1.0, 1.0),
            0.0,
            layer,
            style,
            false,
        )
    }

    /// Transform a point based on block insertion parameters
    pub fn transform_point(&self, point: Point2D) -> Point2D {
        // Apply scale
        let scaled_x = point.x * self.scale.x;
        let scaled_y = point.y * self.scale.y;

        // Apply rotation
        let cos_r = self.rotation.cos();
        let sin_r = self.rotation.sin();
        let rotated_x = scaled_x * cos_r - scaled_y * sin_r;
        let rotated_y = scaled_x * sin_r + scaled_y * cos_r;

        // Apply translation
        Point2D::new(rotated_x + self.position.x, rotated_y + self.position.y)
    }

    /// Transform an entity based on block insertion parameters
    pub fn transform_entity(&self, entity: &Entity) -> Entity {
        match entity {
            Entity::Line {
                id: _,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: Uuid::new_v4(),
                start: self.transform_point(*start),
                end: self.transform_point(*end),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                id: _,
                center,
                radius,
                style,
                layer,
            } => Entity::Circle {
                id: Uuid::new_v4(),
                center: self.transform_point(*center),
                radius: radius * self.scale.x.max(self.scale.y),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                id: _,
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
            } => Entity::Arc {
                id: Uuid::new_v4(),
                center: self.transform_point(*center),
                radius: radius * self.scale.x.max(self.scale.y),
                start_angle: start_angle + self.rotation,
                end_angle: end_angle + self.rotation,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                id: _,
                points,
                bulges,
                closed,
                style,
                layer,
            } => Entity::Polyline {
                id: Uuid::new_v4(),
                points: points.iter().map(|p| self.transform_point(*p)).collect(),
                bulges: bulges.clone(),
                closed: *closed,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Text {
                id: _,
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
            } => Entity::Text {
                id: Uuid::new_v4(),
                position: self.transform_point(*position),
                content: content.clone(),
                height: height * self.scale.y,
                rotation: rotation + self.rotation,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                id: _,
                position,
                style,
                layer,
            } => Entity::Point {
                id: Uuid::new_v4(),
                position: self.transform_point(*position),
                style: style.clone(),
                layer: layer.clone(),
            },
            // For other entity types, return a clone with new ID
            _ => {
                let cloned = entity.clone();
                // Note: This is a simplified implementation
                // A full implementation would transform all entity types properly
                cloned
            }
        }
    }
}

impl Command for InsertBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Validate block insertion parameters
        if self.block_name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.scale.x == 0.0 || self.scale.y == 0.0 {
            return Err(CommandError::InvalidParameters(
                "Block scale cannot be zero".to_string(),
            ));
        }

        let mut delta = GeometryDelta::new();

        if self.explode_on_insert {
            // If exploding on insert, we would need to:
            // 1. Get the block definition
            // 2. Transform each entity in the block
            // 3. Add transformed entities to the delta
            // This requires access to GeometryData, which would be passed in a real implementation

            // For now, we'll create a placeholder
            // In a real implementation, this would be handled by the command manager
            // with access to the current geometry
        } else {
            // Create an Insert entity
            let entity_id = Uuid::new_v4();
            let entity = Entity::Insert {
                id: entity_id,
                block_name: self.block_name.clone(),
                position: self.position,
                scale: self.scale,
                rotation: self.rotation,
                style: self.style.clone(),
                layer: self.layer.clone(),
                attributes: Vec::new(),
            };

            delta.add_entity(entity);
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        if self.explode_on_insert {
            // Remove all exploded entities
            for entity in &self.exploded_entities {
                delta.remove_entity(entity.id());
            }
        } else if let Some(entity_id) = self.entity_id {
            // Remove the Insert entity
            delta.remove_entity(entity_id);
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        if self.explode_on_insert {
            format!(
                "Insert and explode block '{}' at ({:.2}, {:.2})",
                self.block_name, self.position.x, self.position.y
            )
        } else {
            format!(
                "Insert block '{}' at ({:.2}, {:.2})",
                self.block_name, self.position.x, self.position.y
            )
        }
    }

    fn command_type(&self) -> &'static str {
        "insert_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.scale.x == 0.0 || self.scale.y == 0.0 {
            return Err(CommandError::ValidationFailed(
                "Block scale cannot be zero".to_string(),
            ));
        }

        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for editing a block definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditBlockCommand {
    pub block_name: String,
    pub new_entities: Vec<Entity>,
    /// Stored original entities for undo
    original_entities: Vec<Entity>,
}

impl EditBlockCommand {
    pub fn new(block_name: String, new_entities: Vec<Entity>) -> Self {
        Self {
            block_name,
            new_entities,
            original_entities: Vec::new(),
        }
    }
}

impl Command for EditBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        // Block editing would update the block definition in GeometryData
        // and trigger updates to all instances
        let delta = GeometryDelta::new();
        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore original block definition
        let delta = GeometryDelta::new();
        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Edit block '{}'", self.block_name)
    }

    fn command_type(&self) -> &'static str {
        "edit_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for redefining a block (updates all instances)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedefineBlockCommand {
    pub block_name: String,
    pub new_definition: BlockDefinition,
    /// Stored original definition for undo
    original_definition: Option<BlockDefinition>,
}

impl RedefineBlockCommand {
    pub fn new(block_name: String, new_definition: BlockDefinition) -> Self {
        Self {
            block_name,
            new_definition,
            original_definition: None,
        }
    }
}

impl Command for RedefineBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        // Redefining a block updates the definition and all instances
        // This would trigger a re-render of all Insert entities referencing this block
        let delta = GeometryDelta::new();
        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore original block definition
        let delta = GeometryDelta::new();
        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Redefine block '{}'", self.block_name)
    }

    fn command_type(&self) -> &'static str {
        "redefine_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for exploding a block instance into individual entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplodeBlockCommand {
    pub insert_entity_id: Uuid,
    /// Stored exploded entities for undo
    exploded_entities: Vec<Entity>,
    /// Stored original insert entity for undo
    original_insert: Option<Entity>,
}

impl ExplodeBlockCommand {
    pub fn new(insert_entity_id: Uuid) -> Self {
        Self {
            insert_entity_id,
            exploded_entities: Vec::new(),
            original_insert: None,
        }
    }
}

impl Command for ExplodeBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Exploding a block:
        // 1. Find the Insert entity
        // 2. Get the block definition
        // 3. Transform each entity in the block
        // 4. Remove the Insert entity
        // 5. Add transformed entities

        let mut delta = GeometryDelta::new();

        // Remove the Insert entity
        delta.remove_entity(self.insert_entity_id);

        // Add exploded entities (would be populated from block definition)
        for entity in &self.exploded_entities {
            delta.add_entity(entity.clone());
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        // Remove exploded entities
        for entity in &self.exploded_entities {
            delta.remove_entity(entity.id());
        }

        // Restore original Insert entity
        if let Some(insert) = &self.original_insert {
            delta.add_entity(insert.clone());
        }

        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Explode block instance")
    }

    fn command_type(&self) -> &'static str {
        "explode_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for writing a block to a file (WBLOCK)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteBlockCommand {
    pub block_name: String,
    pub file_path: String,
}

impl WriteBlockCommand {
    pub fn new(block_name: String, file_path: String) -> Self {
        Self {
            block_name,
            file_path,
        }
    }
}

impl Command for WriteBlockCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.file_path.is_empty() {
            return Err(CommandError::InvalidParameters(
                "File path cannot be empty".to_string(),
            ));
        }

        // Writing a block to file doesn't change the geometry
        // It's an export operation
        // The actual file writing would be handled by the file system layer

        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // WBLOCK doesn't modify the drawing, so undo is a no-op
        // In a full implementation, we might delete the created file
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Write block '{}' to file '{}'",
            self.block_name, self.file_path
        )
    }

    fn command_type(&self) -> &'static str {
        "write_block"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.file_path.is_empty() {
            return Err(CommandError::ValidationFailed(
                "File path cannot be empty".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Factory for creating block commands from serialized data
pub struct BlockCommandFactory;

impl CommandFactory for BlockCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "create_block" => {
                let cmd: CreateBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "insert_block" => {
                let cmd: InsertBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "edit_block" => {
                let cmd: EditBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "redefine_block" => {
                let cmd: RedefineBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "explode_block" => {
                let cmd: ExplodeBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "write_block" => {
                let cmd: WriteBlockCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "add_block_attribute" => {
                let cmd: AddBlockAttributeCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_block_attribute_values" => {
                let cmd: SetBlockAttributeValuesCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            _ => Err(CommandError::SerializationError(serde_json::Error::io(
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Unknown block command type: {}", serializable.command_type),
                ),
            ))),
        }
    }

    fn supported_types(&self) -> Vec<&'static str> {
        vec![
            "create_block",
            "insert_block",
            "edit_block",
            "redefine_block",
            "explode_block",
            "write_block",
            "add_block_attribute",
            "set_block_attribute_values",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_block_command() {
        let cmd = CreateBlockCommand::new(
            "TestBlock".to_string(),
            Point2D::new(0.0, 0.0),
            vec![Uuid::new_v4(), Uuid::new_v4()],
        );

        assert_eq!(cmd.command_type(), "create_block");
        assert!(cmd.validate().is_ok());
        assert_eq!(cmd.name, "TestBlock");
    }

    #[test]
    fn test_insert_block_command() {
        let cmd = InsertBlockCommand::new_simple(
            "TestBlock".to_string(),
            Point2D::new(10.0, 20.0),
            "0".to_string(),
            LineStyle::default(),
        );

        assert_eq!(cmd.command_type(), "insert_block");
        assert!(cmd.validate().is_ok());
        assert_eq!(cmd.scale.x, 1.0);
        assert_eq!(cmd.scale.y, 1.0);
        assert_eq!(cmd.rotation, 0.0);
    }

    #[test]
    fn test_insert_block_with_transform() {
        let cmd = InsertBlockCommand::new(
            "TestBlock".to_string(),
            Point2D::new(10.0, 20.0),
            Point2D::new(2.0, 2.0),
            std::f64::consts::PI / 4.0, // 45 degrees
            "0".to_string(),
            LineStyle::default(),
            false,
        );

        assert!(cmd.validate().is_ok());

        // Test point transformation
        let original_point = Point2D::new(1.0, 0.0);
        let transformed = cmd.transform_point(original_point);

        // After scaling by 2 and rotating 45 degrees, then translating
        // Expected: (2*cos(45°) + 10, 2*sin(45°) + 20)
        let expected_x = 2.0 * (std::f64::consts::PI / 4.0).cos() + 10.0;
        let expected_y = 2.0 * (std::f64::consts::PI / 4.0).sin() + 20.0;

        assert!((transformed.x - expected_x).abs() < 0.001);
        assert!((transformed.y - expected_y).abs() < 0.001);
    }

    #[test]
    fn test_explode_block_command() {
        let insert_id = Uuid::new_v4();
        let cmd = ExplodeBlockCommand::new(insert_id);

        assert_eq!(cmd.command_type(), "explode_block");
        assert_eq!(cmd.insert_entity_id, insert_id);
    }

    #[test]
    fn test_write_block_command() {
        let cmd = WriteBlockCommand::new("TestBlock".to_string(), "/path/to/block.dxf".to_string());

        assert_eq!(cmd.command_type(), "write_block");
        assert!(cmd.validate().is_ok());
    }

    #[test]
    fn test_command_validation() {
        // Test empty block name
        let invalid_create =
            CreateBlockCommand::new("".to_string(), Point2D::new(0.0, 0.0), vec![Uuid::new_v4()]);
        assert!(invalid_create.validate().is_err());

        // Test zero scale
        let invalid_insert = InsertBlockCommand::new(
            "TestBlock".to_string(),
            Point2D::new(0.0, 0.0),
            Point2D::new(0.0, 1.0),
            0.0,
            "0".to_string(),
            LineStyle::default(),
            false,
        );
        assert!(invalid_insert.validate().is_err());
    }

    #[test]
    fn test_command_serialization() {
        let cmd = InsertBlockCommand::new_simple(
            "TestBlock".to_string(),
            Point2D::new(5.0, 10.0),
            "0".to_string(),
            LineStyle::default(),
        );

        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = BlockCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();

        assert_eq!(cmd.command_type(), deserialized.command_type());
    }
}

/// Command for adding an attribute to a block definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddBlockAttributeCommand {
    pub block_name: String,
    pub attribute: crate::BlockAttribute,
}

impl AddBlockAttributeCommand {
    pub fn new(block_name: String, attribute: crate::BlockAttribute) -> Self {
        Self {
            block_name,
            attribute,
        }
    }
}

impl Command for AddBlockAttributeCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::InvalidParameters(
                "Block name cannot be empty".to_string(),
            ));
        }

        // Adding attribute to block definition would be handled at GeometryData level
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Remove the attribute from block definition
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Add attribute '{}' to block '{}'",
            self.attribute.tag, self.block_name
        )
    }

    fn command_type(&self) -> &'static str {
        "add_block_attribute"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.block_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Block name cannot be empty".to_string(),
            ));
        }

        if self.attribute.tag.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Attribute tag cannot be empty".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for setting attribute values on a block insert
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetBlockAttributeValuesCommand {
    pub insert_entity_id: Uuid,
    pub attribute_values: Vec<crate::BlockAttributeInstance>,
    /// Stored original values for undo
    original_values: Vec<crate::BlockAttributeInstance>,
}

impl SetBlockAttributeValuesCommand {
    pub fn new(
        insert_entity_id: Uuid,
        attribute_values: Vec<crate::BlockAttributeInstance>,
    ) -> Self {
        Self {
            insert_entity_id,
            attribute_values,
            original_values: Vec::new(),
        }
    }
}

impl Command for SetBlockAttributeValuesCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Setting attribute values would modify the Insert entity
        // This would be handled at the GeometryData level
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Restore original attribute values
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Set {} attribute values on block insert",
            self.attribute_values.len()
        )
    }

    fn command_type(&self) -> &'static str {
        "set_block_attribute_values"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
