use crate::{
    Color, Command, CommandError, CommandFactory, GeometryDelta, Layer, LineType,
    SerializableCommand,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::HashMap;

/// Command for creating a new layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLayerCommand {
    pub layer_name: String,
    pub color: Color,
    pub line_type: LineType,
    pub line_weight: f32,
    /// Store whether the layer was actually created (for undo)
    was_created: bool,
}

impl CreateLayerCommand {
    pub fn new(layer_name: String) -> Self {
        Self {
            layer_name,
            color: Color::Index(7), // Default white/black
            line_type: LineType::Solid,
            line_weight: 1.0,
            was_created: false,
        }
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn with_line_type(mut self, line_type: LineType) -> Self {
        self.line_type = line_type;
        self
    }

    pub fn with_line_weight(mut self, line_weight: f32) -> Self {
        self.line_weight = line_weight;
        self
    }
}

impl Command for CreateLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer creation will be handled by the application
        // This command just signals the intent
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would delete the layer
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Create layer '{}'", self.layer_name)
    }

    fn command_type(&self) -> &'static str {
        "create_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }

        // Check for invalid characters in layer name
        if self.layer_name.contains(|c: char| {
            c == '<'
                || c == '>'
                || c == '/'
                || c == '\\'
                || c == ':'
                || c == '"'
                || c == '|'
                || c == '?'
                || c == '*'
        }) {
            return Err(CommandError::ValidationFailed(
                "Layer name contains invalid characters".to_string(),
            ));
        }

        if self.line_weight < 0.0 {
            return Err(CommandError::ValidationFailed(
                "Line weight cannot be negative".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for deleting a layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteLayerCommand {
    pub layer_name: String,
    /// Store the deleted layer for undo
    deleted_layer: Option<Layer>,
}

impl DeleteLayerCommand {
    pub fn new(layer_name: String) -> Self {
        Self {
            layer_name,
            deleted_layer: None,
        }
    }

    pub fn with_deleted_layer(mut self, layer: Layer) -> Self {
        self.deleted_layer = Some(layer);
        self
    }
}

impl Command for DeleteLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer deletion will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the layer
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Delete layer '{}'", self.layer_name)
    }

    fn command_type(&self) -> &'static str {
        "delete_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }

        // Prevent deletion of layer "0" (default layer in CAD systems)
        if self.layer_name == "0" {
            return Err(CommandError::ValidationFailed(
                "Cannot delete default layer '0'".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for renaming a layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameLayerCommand {
    pub old_name: String,
    pub new_name: String,
}

impl RenameLayerCommand {
    pub fn new(old_name: String, new_name: String) -> Self {
        Self { old_name, new_name }
    }
}

impl Command for RenameLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer renaming will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the old name
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Rename layer '{}' to '{}'", self.old_name, self.new_name)
    }

    fn command_type(&self) -> &'static str {
        "rename_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.old_name.is_empty() || self.new_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer names cannot be empty".to_string(),
            ));
        }

        if self.old_name == self.new_name {
            return Err(CommandError::ValidationFailed(
                "New name must be different from old name".to_string(),
            ));
        }

        // Check for invalid characters in new layer name
        if self.new_name.contains(|c: char| {
            c == '<'
                || c == '>'
                || c == '/'
                || c == '\\'
                || c == ':'
                || c == '"'
                || c == '|'
                || c == '?'
                || c == '*'
        }) {
            return Err(CommandError::ValidationFailed(
                "New layer name contains invalid characters".to_string(),
            ));
        }

        // Prevent renaming layer "0"
        if self.old_name == "0" {
            return Err(CommandError::ValidationFailed(
                "Cannot rename default layer '0'".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for setting the current/active layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetCurrentLayerCommand {
    pub layer_name: String,
    /// Store the previous current layer for undo
    previous_current_layer: Option<String>,
}

impl SetCurrentLayerCommand {
    pub fn new(layer_name: String) -> Self {
        Self {
            layer_name,
            previous_current_layer: None,
        }
    }

    pub fn with_previous_layer(mut self, previous_layer: String) -> Self {
        self.previous_current_layer = Some(previous_layer);
        self
    }
}

impl Command for SetCurrentLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual current layer change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous current layer
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Set current layer to '{}'", self.layer_name)
    }

    fn command_type(&self) -> &'static str {
        "set_current_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for freezing/thawing a layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeLayerCommand {
    pub layer_name: String,
    pub freeze: bool, // true = freeze, false = thaw
}

impl FreezeLayerCommand {
    pub fn freeze(layer_name: String) -> Self {
        Self {
            layer_name,
            freeze: true,
        }
    }

    pub fn thaw(layer_name: String) -> Self {
        Self {
            layer_name,
            freeze: false,
        }
    }
}

impl Command for FreezeLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer freeze/thaw will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would toggle the freeze state
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        if self.freeze {
            format!("Freeze layer '{}'", self.layer_name)
        } else {
            format!("Thaw layer '{}'", self.layer_name)
        }
    }

    fn command_type(&self) -> &'static str {
        "freeze_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for locking/unlocking a layer
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockLayerCommand {
    pub layer_name: String,
    pub lock: bool, // true = lock, false = unlock
}

impl LockLayerCommand {
    pub fn lock(layer_name: String) -> Self {
        Self {
            layer_name,
            lock: true,
        }
    }

    pub fn unlock(layer_name: String) -> Self {
        Self {
            layer_name,
            lock: false,
        }
    }
}

impl Command for LockLayerCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer lock/unlock will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would toggle the lock state
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        if self.lock {
            format!("Lock layer '{}'", self.layer_name)
        } else {
            format!("Unlock layer '{}'", self.layer_name)
        }
    }

    fn command_type(&self) -> &'static str {
        "lock_layer"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for toggling layer visibility (on/off)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleLayerVisibilityCommand {
    pub layer_name: String,
    pub visible: bool, // true = on, false = off
}

impl ToggleLayerVisibilityCommand {
    pub fn show(layer_name: String) -> Self {
        Self {
            layer_name,
            visible: true,
        }
    }

    pub fn hide(layer_name: String) -> Self {
        Self {
            layer_name,
            visible: false,
        }
    }
}

impl Command for ToggleLayerVisibilityCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer visibility toggle will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would toggle the visibility state
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        if self.visible {
            format!("Show layer '{}'", self.layer_name)
        } else {
            format!("Hide layer '{}'", self.layer_name)
        }
    }

    fn command_type(&self) -> &'static str {
        "toggle_layer_visibility"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Layer manager for handling layer operations
pub struct LayerManager {
    layers: HashMap<String, Layer>,
    current_layer: String,
}

impl LayerManager {
    pub fn new() -> Self {
        let mut layers = HashMap::new();
        // Create default layer "0"
        layers.insert("0".to_string(), Layer::new("0".to_string()));

        Self {
            layers,
            current_layer: "0".to_string(),
        }
    }

    /// Create a new layer
    pub fn create_layer(&mut self, command: &CreateLayerCommand) -> Result<(), CommandError> {
        if self.layers.contains_key(&command.layer_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' already exists",
                command.layer_name
            )));
        }

        let mut layer = Layer::new(command.layer_name.clone());
        layer.color = command.color;

        self.layers.insert(command.layer_name.clone(), layer);
        Ok(())
    }

    /// Delete a layer
    pub fn delete_layer(&mut self, command: &DeleteLayerCommand) -> Result<Layer, CommandError> {
        if !self.layers.contains_key(&command.layer_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )));
        }

        if command.layer_name == "0" {
            return Err(CommandError::ExecutionFailed(
                "Cannot delete default layer '0'".to_string(),
            ));
        }

        // If deleting the current layer, switch to layer "0"
        if self.current_layer == command.layer_name {
            self.current_layer = "0".to_string();
        }

        let layer = self.layers.remove(&command.layer_name).unwrap();
        Ok(layer)
    }

    /// Rename a layer
    pub fn rename_layer(&mut self, command: &RenameLayerCommand) -> Result<(), CommandError> {
        if !self.layers.contains_key(&command.old_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.old_name
            )));
        }

        if self.layers.contains_key(&command.new_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' already exists",
                command.new_name
            )));
        }

        let mut layer = self.layers.remove(&command.old_name).unwrap();
        layer.name = command.new_name.clone();
        self.layers.insert(command.new_name.clone(), layer);

        // Update current layer if it was renamed
        if self.current_layer == command.old_name {
            self.current_layer = command.new_name.clone();
        }

        Ok(())
    }

    /// Set the current layer
    pub fn set_current_layer(
        &mut self,
        command: &SetCurrentLayerCommand,
    ) -> Result<String, CommandError> {
        if !self.layers.contains_key(&command.layer_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )));
        }

        let previous = self.current_layer.clone();
        self.current_layer = command.layer_name.clone();
        Ok(previous)
    }

    /// Get the current layer name
    pub fn get_current_layer(&self) -> &str {
        &self.current_layer
    }

    /// Freeze or thaw a layer
    pub fn freeze_layer(&mut self, command: &FreezeLayerCommand) -> Result<(), CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            // In CAD systems, frozen layers are not visible and not selectable
            // We'll use the visible flag to represent frozen state
            layer.visible = !command.freeze;
            Ok(())
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Lock or unlock a layer
    pub fn lock_layer(&mut self, command: &LockLayerCommand) -> Result<(), CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            layer.locked = command.lock;
            Ok(())
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Toggle layer visibility
    pub fn toggle_visibility(
        &mut self,
        command: &ToggleLayerVisibilityCommand,
    ) -> Result<(), CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            layer.visible = command.visible;
            Ok(())
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Get a layer by name
    pub fn get_layer(&self, name: &str) -> Option<&Layer> {
        self.layers.get(name)
    }

    /// Get a mutable layer by name
    pub fn get_layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        self.layers.get_mut(name)
    }

    /// Get all layers
    pub fn get_all_layers(&self) -> &HashMap<String, Layer> {
        &self.layers
    }

    /// Check if a layer exists
    pub fn layer_exists(&self, name: &str) -> bool {
        self.layers.contains_key(name)
    }
}

impl Default for LayerManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Factory for creating layer commands from serialized data
pub struct LayerCommandFactory;

impl CommandFactory for LayerCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "create_layer" => {
                let cmd: CreateLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "delete_layer" => {
                let cmd: DeleteLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "rename_layer" => {
                let cmd: RenameLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_current_layer" => {
                let cmd: SetCurrentLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "freeze_layer" => {
                let cmd: FreezeLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "lock_layer" => {
                let cmd: LockLayerCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "toggle_layer_visibility" => {
                let cmd: ToggleLayerVisibilityCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_layer_color" => {
                let cmd: SetLayerColorCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_layer_line_type" => {
                let cmd: SetLayerLineTypeCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_layer_line_weight" => {
                let cmd: SetLayerLineWeightCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_layer_transparency" => {
                let cmd: SetLayerTransparencyCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "set_layer_printable" => {
                let cmd: SetLayerPrintableCommand = serde_json::from_str(&serializable.data)?;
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
            "create_layer",
            "delete_layer",
            "rename_layer",
            "set_current_layer",
            "freeze_layer",
            "lock_layer",
            "toggle_layer_visibility",
            "set_layer_color",
            "set_layer_line_type",
            "set_layer_line_weight",
            "set_layer_transparency",
            "set_layer_printable",
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_layer_command() {
        let cmd = CreateLayerCommand::new("TestLayer".to_string()).with_color(Color::Index(1));

        assert_eq!(cmd.command_type(), "create_layer");
        assert!(cmd.validate().is_ok());
        assert_eq!(cmd.description(), "Create layer 'TestLayer'");
    }

    #[test]
    fn test_create_layer_validation() {
        // Empty name
        let cmd = CreateLayerCommand::new("".to_string());
        assert!(cmd.validate().is_err());

        // Invalid characters
        let cmd = CreateLayerCommand::new("Test<Layer".to_string());
        assert!(cmd.validate().is_err());

        // Negative line weight
        let cmd = CreateLayerCommand::new("Test".to_string()).with_line_weight(-1.0);
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_delete_layer_command() {
        let cmd = DeleteLayerCommand::new("TestLayer".to_string());

        assert_eq!(cmd.command_type(), "delete_layer");
        assert!(cmd.validate().is_ok());

        // Cannot delete layer "0"
        let cmd = DeleteLayerCommand::new("0".to_string());
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_rename_layer_command() {
        let cmd = RenameLayerCommand::new("OldName".to_string(), "NewName".to_string());

        assert_eq!(cmd.command_type(), "rename_layer");
        assert!(cmd.validate().is_ok());

        // Same name
        let cmd = RenameLayerCommand::new("Same".to_string(), "Same".to_string());
        assert!(cmd.validate().is_err());

        // Cannot rename layer "0"
        let cmd = RenameLayerCommand::new("0".to_string(), "NewName".to_string());
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_layer_manager() {
        let mut manager = LayerManager::new();

        // Default layer "0" should exist
        assert!(manager.layer_exists("0"));
        assert_eq!(manager.get_current_layer(), "0");

        // Create a new layer
        let cmd = CreateLayerCommand::new("Layer1".to_string());
        assert!(manager.create_layer(&cmd).is_ok());
        assert!(manager.layer_exists("Layer1"));

        // Cannot create duplicate layer
        assert!(manager.create_layer(&cmd).is_err());

        // Set current layer
        let cmd = SetCurrentLayerCommand::new("Layer1".to_string());
        assert!(manager.set_current_layer(&cmd).is_ok());
        assert_eq!(manager.get_current_layer(), "Layer1");

        // Rename layer
        let cmd = RenameLayerCommand::new("Layer1".to_string(), "Layer2".to_string());
        assert!(manager.rename_layer(&cmd).is_ok());
        assert!(!manager.layer_exists("Layer1"));
        assert!(manager.layer_exists("Layer2"));
        assert_eq!(manager.get_current_layer(), "Layer2");

        // Lock layer
        let cmd = LockLayerCommand::lock("Layer2".to_string());
        assert!(manager.lock_layer(&cmd).is_ok());
        assert!(manager.get_layer("Layer2").unwrap().locked);

        // Unlock layer
        let cmd = LockLayerCommand::unlock("Layer2".to_string());
        assert!(manager.lock_layer(&cmd).is_ok());
        assert!(!manager.get_layer("Layer2").unwrap().locked);

        // Toggle visibility
        let cmd = ToggleLayerVisibilityCommand::hide("Layer2".to_string());
        assert!(manager.toggle_visibility(&cmd).is_ok());
        assert!(!manager.get_layer("Layer2").unwrap().visible);

        // Delete layer
        let cmd = DeleteLayerCommand::new("Layer2".to_string());
        assert!(manager.delete_layer(&cmd).is_ok());
        assert!(!manager.layer_exists("Layer2"));
        assert_eq!(manager.get_current_layer(), "0"); // Should switch back to "0"
    }

    #[test]
    fn test_freeze_thaw_layer() {
        let mut manager = LayerManager::new();
        let create_cmd = CreateLayerCommand::new("TestLayer".to_string());
        manager.create_layer(&create_cmd).unwrap();

        // Freeze layer
        let cmd = FreezeLayerCommand::freeze("TestLayer".to_string());
        assert!(manager.freeze_layer(&cmd).is_ok());
        assert!(!manager.get_layer("TestLayer").unwrap().visible);

        // Thaw layer
        let cmd = FreezeLayerCommand::thaw("TestLayer".to_string());
        assert!(manager.freeze_layer(&cmd).is_ok());
        assert!(manager.get_layer("TestLayer").unwrap().visible);
    }

    #[test]
    fn test_command_serialization() {
        let cmd = CreateLayerCommand::new("TestLayer".to_string()).with_color(Color::Index(3));

        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = LayerCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();

        assert_eq!(cmd.command_type(), deserialized.command_type());
        assert_eq!(cmd.description(), deserialized.description());
    }
}

/// Command for setting layer color
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLayerColorCommand {
    pub layer_name: String,
    pub color: Color,
    /// Store the previous color for undo
    previous_color: Option<Color>,
}

impl SetLayerColorCommand {
    pub fn new(layer_name: String, color: Color) -> Self {
        Self {
            layer_name,
            color,
            previous_color: None,
        }
    }

    pub fn with_previous_color(mut self, color: Color) -> Self {
        self.previous_color = Some(color);
        self
    }
}

impl Command for SetLayerColorCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer color change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous color
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Set color for layer '{}'", self.layer_name)
    }

    fn command_type(&self) -> &'static str {
        "set_layer_color"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for setting layer line type
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLayerLineTypeCommand {
    pub layer_name: String,
    pub line_type: LineType,
    /// Store the previous line type for undo
    previous_line_type: Option<LineType>,
}

impl SetLayerLineTypeCommand {
    pub fn new(layer_name: String, line_type: LineType) -> Self {
        Self {
            layer_name,
            line_type,
            previous_line_type: None,
        }
    }

    pub fn with_previous_line_type(mut self, line_type: LineType) -> Self {
        self.previous_line_type = Some(line_type);
        self
    }
}

impl Command for SetLayerLineTypeCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer line type change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous line type
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!("Set line type for layer '{}'", self.layer_name)
    }

    fn command_type(&self) -> &'static str {
        "set_layer_line_type"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for setting layer line weight
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLayerLineWeightCommand {
    pub layer_name: String,
    pub line_weight: f32,
    /// Store the previous line weight for undo
    previous_line_weight: Option<f32>,
}

impl SetLayerLineWeightCommand {
    pub fn new(layer_name: String, line_weight: f32) -> Self {
        Self {
            layer_name,
            line_weight,
            previous_line_weight: None,
        }
    }

    pub fn with_previous_line_weight(mut self, line_weight: f32) -> Self {
        self.previous_line_weight = Some(line_weight);
        self
    }
}

impl Command for SetLayerLineWeightCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer line weight change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous line weight
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Set line weight for layer '{}' to {:.2}",
            self.layer_name, self.line_weight
        )
    }

    fn command_type(&self) -> &'static str {
        "set_layer_line_weight"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }

        if self.line_weight < 0.0 {
            return Err(CommandError::ValidationFailed(
                "Line weight cannot be negative".to_string(),
            ));
        }

        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for setting layer transparency
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLayerTransparencyCommand {
    pub layer_name: String,
    pub transparency: u8, // 0 = opaque, 255 = fully transparent
    /// Store the previous transparency for undo
    previous_transparency: Option<u8>,
}

impl SetLayerTransparencyCommand {
    pub fn new(layer_name: String, transparency: u8) -> Self {
        Self {
            layer_name,
            transparency,
            previous_transparency: None,
        }
    }

    pub fn with_previous_transparency(mut self, transparency: u8) -> Self {
        self.previous_transparency = Some(transparency);
        self
    }
}

impl Command for SetLayerTransparencyCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer transparency change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous transparency
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Set transparency for layer '{}' to {}",
            self.layer_name, self.transparency
        )
    }

    fn command_type(&self) -> &'static str {
        "set_layer_transparency"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

/// Command for setting layer printable flag
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLayerPrintableCommand {
    pub layer_name: String,
    pub printable: bool,
    /// Store the previous printable state for undo
    previous_printable: Option<bool>,
}

impl SetLayerPrintableCommand {
    pub fn new(layer_name: String, printable: bool) -> Self {
        Self {
            layer_name,
            printable,
            previous_printable: None,
        }
    }

    pub fn with_previous_printable(mut self, printable: bool) -> Self {
        self.previous_printable = Some(printable);
        self
    }
}

impl Command for SetLayerPrintableCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // The actual layer printable flag change will be handled by the application
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Undo would restore the previous printable state
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        if self.printable {
            format!("Set layer '{}' as printable", self.layer_name)
        } else {
            format!("Set layer '{}' as non-printable", self.layer_name)
        }
    }

    fn command_type(&self) -> &'static str {
        "set_layer_printable"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer_name.is_empty() {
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

impl LayerManager {
    /// Set layer color
    pub fn set_layer_color(
        &mut self,
        command: &SetLayerColorCommand,
    ) -> Result<Color, CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            let previous = layer.color;
            layer.set_color(command.color);
            Ok(previous)
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Set layer line type
    pub fn set_layer_line_type(
        &mut self,
        command: &SetLayerLineTypeCommand,
    ) -> Result<LineType, CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            let previous = layer.line_type.clone();
            layer.set_line_type(command.line_type.clone());
            Ok(previous)
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Set layer line weight
    pub fn set_layer_line_weight(
        &mut self,
        command: &SetLayerLineWeightCommand,
    ) -> Result<f32, CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            let previous = layer.line_weight;
            layer.set_line_weight(command.line_weight);
            Ok(previous)
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Set layer transparency
    pub fn set_layer_transparency(
        &mut self,
        command: &SetLayerTransparencyCommand,
    ) -> Result<u8, CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            let previous = layer.transparency;
            layer.set_transparency(command.transparency);
            Ok(previous)
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }

    /// Set layer printable flag
    pub fn set_layer_printable(
        &mut self,
        command: &SetLayerPrintableCommand,
    ) -> Result<bool, CommandError> {
        if let Some(layer) = self.layers.get_mut(&command.layer_name) {
            let previous = layer.printable;
            layer.set_printable(command.printable);
            Ok(previous)
        } else {
            Err(CommandError::ExecutionFailed(format!(
                "Layer '{}' does not exist",
                command.layer_name
            )))
        }
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn test_set_layer_color_command() {
        let cmd = SetLayerColorCommand::new("TestLayer".to_string(), Color::Index(1));

        assert_eq!(cmd.command_type(), "set_layer_color");
        assert!(cmd.validate().is_ok());
    }

    #[test]
    fn test_set_layer_line_type_command() {
        let cmd = SetLayerLineTypeCommand::new("TestLayer".to_string(), LineType::Dashed);

        assert_eq!(cmd.command_type(), "set_layer_line_type");
        assert!(cmd.validate().is_ok());
    }

    #[test]
    fn test_set_layer_line_weight_command() {
        let cmd = SetLayerLineWeightCommand::new("TestLayer".to_string(), 2.5);

        assert_eq!(cmd.command_type(), "set_layer_line_weight");
        assert!(cmd.validate().is_ok());

        // Negative line weight should fail validation
        let cmd = SetLayerLineWeightCommand::new("TestLayer".to_string(), -1.0);
        assert!(cmd.validate().is_err());
    }

    #[test]
    fn test_set_layer_transparency_command() {
        let cmd = SetLayerTransparencyCommand::new("TestLayer".to_string(), 128);

        assert_eq!(cmd.command_type(), "set_layer_transparency");
        assert!(cmd.validate().is_ok());
    }

    #[test]
    fn test_set_layer_printable_command() {
        let cmd = SetLayerPrintableCommand::new("TestLayer".to_string(), false);

        assert_eq!(cmd.command_type(), "set_layer_printable");
        assert!(cmd.validate().is_ok());
    }

    #[test]
    fn test_layer_properties_management() {
        let mut manager = LayerManager::new();

        // Create a test layer
        let create_cmd = CreateLayerCommand::new("TestLayer".to_string());
        manager.create_layer(&create_cmd).unwrap();

        // Set color
        let cmd = SetLayerColorCommand::new("TestLayer".to_string(), Color::Index(3));
        let prev_color = manager.set_layer_color(&cmd).unwrap();
        assert_eq!(prev_color, Color::Index(7)); // Default color
        assert_eq!(
            manager.get_layer("TestLayer").unwrap().color,
            Color::Index(3)
        );

        // Set line type
        let cmd = SetLayerLineTypeCommand::new("TestLayer".to_string(), LineType::Dashed);
        let prev_line_type = manager.set_layer_line_type(&cmd).unwrap();
        assert_eq!(prev_line_type, LineType::Solid); // Default line type
        assert_eq!(
            manager.get_layer("TestLayer").unwrap().line_type,
            LineType::Dashed
        );

        // Set line weight
        let cmd = SetLayerLineWeightCommand::new("TestLayer".to_string(), 2.5);
        let prev_weight = manager.set_layer_line_weight(&cmd).unwrap();
        assert_eq!(prev_weight, 0.25); // Default line weight (0.25mm)
        assert_eq!(manager.get_layer("TestLayer").unwrap().line_weight, 2.5);

        // Set transparency
        let cmd = SetLayerTransparencyCommand::new("TestLayer".to_string(), 128);
        let prev_transparency = manager.set_layer_transparency(&cmd).unwrap();
        assert_eq!(prev_transparency, 0); // Default transparency (opaque)
        assert_eq!(manager.get_layer("TestLayer").unwrap().transparency, 128);

        // Set printable
        let cmd = SetLayerPrintableCommand::new("TestLayer".to_string(), false);
        let prev_printable = manager.set_layer_printable(&cmd).unwrap();
        assert!(prev_printable); // Default is printable
        assert!(!manager.get_layer("TestLayer").unwrap().printable);
    }

    #[test]
    fn test_layer_rgba_color_with_transparency() {
        let mut layer = Layer::new("TestLayer".to_string());
        layer.set_color(Color::Index(1)); // Red
        layer.set_transparency(128); // 50% transparent

        let (r, g, b, a) = layer.get_rgba_color();
        assert_eq!(r, 255); // Red
        assert_eq!(g, 0);
        assert_eq!(b, 0);
        assert_eq!(a, 127); // 255 - 128 = 127 alpha
    }
}
