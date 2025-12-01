//! Document error types

use thiserror::Error;
use uuid::Uuid;

/// Errors that can occur during document operations
#[derive(Debug, Error)]
pub enum DocumentError {
    /// Entity not found in document
    #[error("Entity not found: {0}")]
    EntityNotFound(Uuid),

    /// Layer not found in document
    #[error("Layer not found: {0}")]
    LayerNotFound(String),

    /// CRDT synchronization error
    #[error("CRDT sync error: {0}")]
    CrdtError(String),

    /// Serialization/deserialization error
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}
