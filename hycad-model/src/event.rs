//! Document events and listener system

use uuid::Uuid;

/// Events emitted by Document when changes occur
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentEvent {
    /// An entity was added to the document
    EntityAdded(Uuid),
    /// An entity was removed from the document
    EntityRemoved(Uuid),
    /// An entity was modified in the document
    EntityModified(Uuid),
    /// A layer was added to the document
    LayerAdded(String),
    /// A layer was removed from the document
    LayerRemoved(String),
    /// A layer was modified in the document
    LayerModified(String),
}

/// Trait for listening to document changes
pub trait DocumentListener: Send + Sync {
    /// Called when a document event occurs
    fn on_document_event(&mut self, event: &DocumentEvent);
}
