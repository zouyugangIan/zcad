use crate::{CommandError, GeometryDelta};
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Core trait that all CAD commands must implement
pub trait Command: Send + Sync {
    /// Execute the command and return the geometry changes
    fn execute(&self) -> Result<GeometryDelta, CommandError>;

    /// Undo the command and return the reverse geometry changes
    fn undo(&self) -> Result<GeometryDelta, CommandError>;

    /// Get a human-readable description of the command
    fn description(&self) -> String;

    /// Get the command type identifier for serialization
    fn command_type(&self) -> &'static str;

    /// Serialize the command to JSON for persistence
    fn serialize(&self) -> Result<String, CommandError>;

    /// Validate command parameters before execution
    fn validate(&self) -> Result<(), CommandError> {
        Ok(())
    }

    /// Check if this command can be merged with another command of the same type
    fn can_merge_with(&self, _other: &dyn Command) -> bool {
        false
    }

    /// Merge this command with another command (used for command compression)
    fn merge_with(&mut self, _other: Box<dyn Command>) -> Result<(), CommandError> {
        Err(CommandError::ExecutionFailed(
            "Command merging not supported".to_string(),
        ))
    }

    /// Get command as Any for downcasting
    fn as_any(&self) -> &dyn Any;
}

/// Serializable command data for persistence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializableCommand {
    pub command_type: String,
    pub data: String,
    pub description: String,
    pub timestamp: u64,
}

impl SerializableCommand {
    pub fn new(command: &dyn Command) -> Result<Self, CommandError> {
        Ok(Self {
            command_type: command.command_type().to_string(),
            data: command.serialize()?,
            description: command.description(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        })
    }
}

/// Factory trait for creating commands from serialized data
pub trait CommandFactory: Send + Sync {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError>;
    fn supported_types(&self) -> Vec<&'static str>;
}
