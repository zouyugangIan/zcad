//! Controller error types

use hycad_core_types::EntityId;
use thiserror::Error;

/// Errors that can occur during controller operations
#[derive(Debug, Error)]
pub enum ControllerError {
    /// No entities are selected
    #[error("No entities selected")]
    EmptySelection,

    /// Entity not found in document
    #[error("Entity not found: {0}")]
    EntityNotFound(EntityId),

    /// Command execution failed
    #[error("Command execution failed: {0}")]
    CommandFailed(String),

    /// Document error
    #[error("Document error: {0}")]
    DocumentError(#[from] hycad_model::DocumentError),
}
