use crate::{Command, CommandError, CommandFactory, SerializableCommand};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// Manages command execution, undo/redo history, and persistence
pub struct CommandManager {
    /// Command history stack for undo operations
    undo_stack: VecDeque<Box<dyn Command>>,

    /// Command history stack for redo operations
    redo_stack: VecDeque<Box<dyn Command>>,

    /// Maximum number of commands to keep in history
    max_history_size: usize,

    /// Command factories for deserialization
    factories: HashMap<String, Arc<dyn CommandFactory>>,

    /// Current execution state
    is_executing: bool,
}

impl CommandManager {
    /// Create a new command manager with default history size
    pub fn new() -> Self {
        Self::with_history_size(100)
    }

    /// Create a new command manager with specified history size
    pub fn with_history_size(max_history_size: usize) -> Self {
        Self {
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            max_history_size,
            factories: HashMap::new(),
            is_executing: false,
        }
    }

    /// Register a command factory for deserialization
    pub fn register_factory(&mut self, factory: Arc<dyn CommandFactory>) {
        for command_type in factory.supported_types() {
            self.factories
                .insert(command_type.to_string(), factory.clone());
        }
    }

    /// Execute a command and add it to the undo stack
    pub fn execute_command(
        &mut self,
        command: Box<dyn Command>,
    ) -> Result<crate::GeometryDelta, CommandError> {
        if self.is_executing {
            return Err(CommandError::ExecutionFailed(
                "Command already executing".to_string(),
            ));
        }

        // Reject invalid commands without entering the execution state or
        // changing either history stack.
        command.validate()?;

        self.is_executing = true;

        // Execute the command
        let result = command.execute();

        match result {
            Ok(delta) => {
                // Clear redo stack when new command is executed
                self.redo_stack.clear();

                // Add to undo stack
                self.undo_stack.push_back(command);

                // Maintain history size limit
                if self.undo_stack.len() > self.max_history_size {
                    self.undo_stack.pop_front();
                }

                self.is_executing = false;
                Ok(delta)
            }
            Err(e) => {
                self.is_executing = false;
                Err(e)
            }
        }
    }

    /// Undo the last command
    pub fn undo(&mut self) -> Result<Option<crate::GeometryDelta>, CommandError> {
        if self.is_executing {
            return Err(CommandError::UndoFailed(
                "Cannot undo while executing command".to_string(),
            ));
        }

        match self.undo_stack.pop_back() {
            Some(command) => {
                self.is_executing = true;

                let result = command.undo();

                match result {
                    Ok(delta) => {
                        // Move command to redo stack
                        self.redo_stack.push_back(command);

                        // Maintain redo stack size
                        if self.redo_stack.len() > self.max_history_size {
                            self.redo_stack.pop_front();
                        }

                        self.is_executing = false;
                        Ok(Some(delta))
                    }
                    Err(e) => {
                        // Put command back on undo stack if undo failed
                        self.undo_stack.push_back(command);
                        self.is_executing = false;
                        Err(e)
                    }
                }
            }
            _ => Ok(None),
        }
    }

    /// Redo the last undone command
    pub fn redo(&mut self) -> Result<Option<crate::GeometryDelta>, CommandError> {
        if self.is_executing {
            return Err(CommandError::ExecutionFailed(
                "Cannot redo while executing command".to_string(),
            ));
        }

        match self.redo_stack.pop_back() {
            Some(command) => {
                self.is_executing = true;

                let result = command.execute();

                match result {
                    Ok(delta) => {
                        // Move command back to undo stack
                        self.undo_stack.push_back(command);
                        self.is_executing = false;
                        Ok(Some(delta))
                    }
                    Err(e) => {
                        // Put command back on redo stack if redo failed
                        self.redo_stack.push_back(command);
                        self.is_executing = false;
                        Err(e)
                    }
                }
            }
            _ => Ok(None),
        }
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty() && !self.is_executing
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty() && !self.is_executing
    }

    /// Get the description of the next command that would be undone
    pub fn undo_description(&self) -> Option<String> {
        self.undo_stack.back().map(|cmd| cmd.description())
    }

    /// Get the description of the next command that would be redone
    pub fn redo_description(&self) -> Option<String> {
        self.redo_stack.back().map(|cmd| cmd.description())
    }

    /// Clear all command history
    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Get the current history size
    pub fn history_size(&self) -> usize {
        self.undo_stack.len()
    }

    /// Serialize the command history for session persistence
    pub fn serialize_history(&self) -> Result<String, CommandError> {
        let mut serializable_commands = Vec::new();

        for command in &self.undo_stack {
            serializable_commands.push(SerializableCommand::new(command.as_ref())?);
        }

        let history = CommandHistory {
            commands: serializable_commands,
            max_history_size: self.max_history_size,
        };

        serde_json::to_string(&history).map_err(CommandError::from)
    }

    /// Deserialize and restore command history from session data
    pub fn deserialize_history(&mut self, data: &str) -> Result<(), CommandError> {
        let history: CommandHistory = serde_json::from_str(data)?;

        self.clear_history();
        self.max_history_size = history.max_history_size;

        for serializable in history.commands {
            if let Some(factory) = self.factories.get(&serializable.command_type) {
                let command = factory.create_command(&serializable)?;
                self.undo_stack.push_back(command);
            }
        }

        Ok(())
    }

    /// Execute multiple commands as a batch operation
    pub fn execute_batch(
        &mut self,
        commands: Vec<Box<dyn Command>>,
    ) -> Result<Vec<crate::GeometryDelta>, CommandError> {
        if commands.is_empty() {
            return Ok(Vec::new());
        }

        let mut results = Vec::new();
        let mut executed_commands = Vec::new();

        // Execute all commands
        for command in commands {
            match self.execute_command(command) {
                Ok(delta) => {
                    results.push(delta);
                    if let Some(executed) = self.undo_stack.pop_back() {
                        executed_commands.push(executed);
                    }
                }
                Err(e) => {
                    // Rollback all executed commands in this batch
                    for cmd in executed_commands.into_iter().rev() {
                        let _ = cmd.undo(); // Ignore undo errors during rollback
                    }
                    return Err(e);
                }
            }
        }

        // Create a batch command that contains all executed commands
        let batch_command = BatchCommand::new(executed_commands);
        self.undo_stack.push_back(Box::new(batch_command));

        Ok(results)
    }
}

impl Default for CommandManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Serializable command history for session persistence
#[derive(Debug, Serialize, Deserialize)]
struct CommandHistory {
    commands: Vec<SerializableCommand>,
    max_history_size: usize,
}

/// A command that represents a batch of other commands
struct BatchCommand {
    commands: Vec<Box<dyn Command>>,
    description: String,
}

impl BatchCommand {
    fn new(commands: Vec<Box<dyn Command>>) -> Self {
        let description = if commands.len() == 1 {
            commands[0].description()
        } else {
            format!("Batch of {} commands", commands.len())
        };

        Self {
            commands,
            description,
        }
    }
}

impl Command for BatchCommand {
    fn execute(&self) -> Result<crate::GeometryDelta, CommandError> {
        let mut combined_delta = crate::GeometryDelta::default();

        for command in &self.commands {
            let delta = command.execute()?;
            combined_delta.merge(delta);
        }

        Ok(combined_delta)
    }

    fn undo(&self) -> Result<crate::GeometryDelta, CommandError> {
        let mut combined_delta = crate::GeometryDelta::default();

        // Undo commands in reverse order
        for command in self.commands.iter().rev() {
            let delta = command.undo()?;
            combined_delta.merge(delta);
        }

        Ok(combined_delta)
    }

    fn description(&self) -> String {
        self.description.clone()
    }

    fn command_type(&self) -> &'static str {
        "batch"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        // Batch commands are not directly serializable
        Err(CommandError::SerializationError(serde_json::Error::io(
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Batch commands cannot be serialized directly",
            ),
        )))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
