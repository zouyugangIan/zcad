//! Document-based command system
//!
//! Commands that operate directly on Document for the new architecture.

use std::any::Any;

use hycad_model::Document;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors that can occur during command execution
#[derive(Debug, Error)]
pub enum DocumentCommandError {
    #[error("Command execution failed: {0}")]
    ExecutionFailed(String),
    
    #[error("Undo failed: {0}")]
    UndoFailed(String),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    
    #[error("Document error: {0}")]
    DocumentError(#[from] hycad_model::DocumentError),
}

/// Core trait for commands that operate on Document
///
/// This trait represents the new command pattern where commands
/// directly modify the Document (single source of truth).
pub trait DocumentCommand: Send + Sync {
    /// Execute the command on the document
    fn execute(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError>;
    
    /// Undo the command on the document
    fn undo(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError>;
    
    /// Get a human-readable description
    fn description(&self) -> String;
    
    /// Get the command type identifier
    fn command_type(&self) -> &'static str;
    
    /// Serialize the command to JSON
    fn serialize(&self) -> Result<String, DocumentCommandError>;
    
    /// Get command as Any for downcasting
    fn as_any(&self) -> &dyn Any;
}

/// Manages document command execution with undo/redo support
pub struct DocumentCommandManager {
    /// Command history stack for undo operations
    undo_stack: Vec<Box<dyn DocumentCommand>>,
    
    /// Command history stack for redo operations
    redo_stack: Vec<Box<dyn DocumentCommand>>,
    
    /// Maximum number of commands to keep in history
    max_history_size: usize,
}

impl DocumentCommandManager {
    /// Create a new command manager with default history size
    pub fn new() -> Self {
        Self::with_history_size(100)
    }
    
    /// Create a new command manager with specified history size
    pub fn with_history_size(max_history_size: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_size,
        }
    }
    
    /// Execute a command on the document and add it to the undo stack
    pub fn execute(
        &mut self,
        mut command: Box<dyn DocumentCommand>,
        doc: &mut Document,
    ) -> Result<(), DocumentCommandError> {
        // Execute the command
        command.execute(doc)?;
        
        // Clear redo stack when new command is executed
        self.redo_stack.clear();
        
        // Add to undo stack
        self.undo_stack.push(command);
        
        // Maintain history size limit
        if self.undo_stack.len() > self.max_history_size {
            self.undo_stack.remove(0);
        }
        
        Ok(())
    }
    
    /// Undo the last command
    pub fn undo(&mut self, doc: &mut Document) -> Result<bool, DocumentCommandError> {
        if let Some(mut command) = self.undo_stack.pop() {
            command.undo(doc)?;
            
            // Move command to redo stack
            self.redo_stack.push(command);
            
            // Maintain redo stack size
            if self.redo_stack.len() > self.max_history_size {
                self.redo_stack.remove(0);
            }
            
            Ok(true)
        } else {
            Ok(false)
        }
    }
    
    /// Redo the last undone command
    pub fn redo(&mut self, doc: &mut Document) -> Result<bool, DocumentCommandError> {
        if let Some(mut command) = self.redo_stack.pop() {
            command.execute(doc)?;
            
            // Move command back to undo stack
            self.undo_stack.push(command);
            
            Ok(true)
        } else {
            Ok(false)
        }
    }
    
    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }
    
    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
    
    /// Get the description of the next command that would be undone
    pub fn undo_description(&self) -> Option<String> {
        self.undo_stack.last().map(|cmd| cmd.description())
    }
    
    /// Get the description of the next command that would be redone
    pub fn redo_description(&self) -> Option<String> {
        self.redo_stack.last().map(|cmd| cmd.description())
    }
    
    /// Clear all command history
    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
    
    /// Get the current undo stack size
    pub fn undo_stack_size(&self) -> usize {
        self.undo_stack.len()
    }
    
    /// Get the current redo stack size
    pub fn redo_stack_size(&self) -> usize {
        self.redo_stack.len()
    }
}

impl Default for DocumentCommandManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Serializable command data for persistence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializableDocumentCommand {
    pub command_type: String,
    pub data: String,
    pub description: String,
    pub timestamp: u64,
}

impl SerializableDocumentCommand {
    pub fn new(command: &dyn DocumentCommand) -> Result<Self, DocumentCommandError> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Entity, LineStyle, Point2D};
    use uuid::Uuid;

    /// A simple test command that adds an entity
    struct AddEntityCommand {
        entity: Entity,
        added: bool,
    }

    impl AddEntityCommand {
        fn new(entity: Entity) -> Self {
            Self {
                entity,
                added: false,
            }
        }
    }

    impl DocumentCommand for AddEntityCommand {
        fn execute(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError> {
            doc.add_entity(self.entity.clone());
            self.added = true;
            Ok(())
        }

        fn undo(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError> {
            if self.added {
                doc.remove_entity(self.entity.id());
                self.added = false;
            }
            Ok(())
        }

        fn description(&self) -> String {
            "Add Entity".to_string()
        }

        fn command_type(&self) -> &'static str {
            "add_entity"
        }

        fn serialize(&self) -> Result<String, DocumentCommandError> {
            Ok("{}".to_string())
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    fn create_test_line() -> Entity {
        Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        }
    }

    #[test]
    fn test_command_manager_execute() {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let entity = create_test_line();
        let entity_id = entity.id();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();

        assert!(doc.contains_entity(&entity_id));
        assert_eq!(manager.undo_stack_size(), 1);
    }

    #[test]
    fn test_command_manager_undo() {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let entity = create_test_line();
        let entity_id = entity.id();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();
        assert!(doc.contains_entity(&entity_id));

        manager.undo(&mut doc).unwrap();
        assert!(!doc.contains_entity(&entity_id));
        assert_eq!(manager.undo_stack_size(), 0);
        assert_eq!(manager.redo_stack_size(), 1);
    }

    #[test]
    fn test_command_manager_redo() {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let entity = create_test_line();
        let entity_id = entity.id();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();
        manager.undo(&mut doc).unwrap();
        assert!(!doc.contains_entity(&entity_id));

        manager.redo(&mut doc).unwrap();
        assert!(doc.contains_entity(&entity_id));
        assert_eq!(manager.undo_stack_size(), 1);
        assert_eq!(manager.redo_stack_size(), 0);
    }
}
