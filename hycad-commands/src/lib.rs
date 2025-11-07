pub use hycad_core_types::*;


use thiserror::Error;

mod command_trait;
mod command_manager;
mod drawing_commands;
mod editing_commands;

pub use command_trait::*;
pub use command_manager::*;
pub use drawing_commands::*;
pub use editing_commands::*;

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("Command execution failed: {0}")]
    ExecutionFailed(String),
    
    #[error("Command undo failed: {0}")]
    UndoFailed(String),
    
    #[error("Invalid command parameters: {0}")]
    InvalidParameters(String),
    
    #[error("Command validation failed: {0}")]
    ValidationFailed(String),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}

/// High-level command enum for WebAssembly interface
#[derive(Debug, Clone)]
pub enum WebCommand {
    DrawLine { start: Point2D, end: Point2D, style: LineStyle, layer: String },
    DrawCircle { center: Point2D, radius: f64, style: LineStyle, layer: String },
    Move { entity_ids: Vec<EntityId>, offset: Point2D },
    Delete { entity_ids: Vec<EntityId> },
    Zoom { factor: f64, center_x: f64, center_y: f64 },
    Pan { dx: f64, dy: f64 },
}

impl WebCommand {
    /// Convert to a boxed command trait object
    pub fn to_command_trait(&self) -> Box<dyn Command> {
        match self {
            WebCommand::DrawLine { start, end, style, layer } => {
                Box::new(DrawLineCommand::new(*start, *end, style.clone(), layer.clone()))
            }
            WebCommand::DrawCircle { center, radius, style, layer } => {
                Box::new(DrawCircleCommand::new(*center, *radius, style.clone(), layer.clone()))
            }
            WebCommand::Move { entity_ids, offset } => {
                Box::new(MoveCommand::new(entity_ids.clone(), *offset))
            }
            WebCommand::Delete { entity_ids } => {
                Box::new(DeleteCommand::new(entity_ids.clone()))
            }
            _ => {
                // For view commands, we'll need to handle them differently
                // For now, return a no-op command
                Box::new(DrawLineCommand::new(
                    Point2D::origin(),
                    Point2D::origin(),
                    LineStyle::default(),
                    "temp".to_string()
                ))
            }
        }
    }
}