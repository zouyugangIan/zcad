//! Document model - single source of truth for CAD data

use std::collections::HashMap;

use hycad_core_types::{Entity, EntityId, Layer};

use crate::error::DocumentError;
use crate::event::{DocumentEvent, DocumentListener};

/// Document metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DocumentMetadata {
    /// Document name
    pub name: String,
    /// Creation timestamp (Unix epoch seconds)
    pub created_at: u64,
    /// Last modification timestamp (Unix epoch seconds)
    pub modified_at: u64,
    /// Document version number
    pub version: u64,
}

impl Default for DocumentMetadata {
    fn default() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            name: "Untitled".to_string(),
            created_at: now,
            modified_at: now,
            version: 1,
        }
    }
}

/// The single source of truth for all CAD data
///
/// Document stores all geometric entities, layers, and styles in a single
/// data structure. It emits events when changes occur, allowing reactive
/// updates to the Scene and other listeners.
pub struct Document {
    /// Entity storage (HashMap for O(1) lookup)
    entities: HashMap<EntityId, Entity>,
    /// Layer definitions
    layers: HashMap<String, Layer>,
    /// Document metadata
    metadata: DocumentMetadata,
    /// Event listeners (not serialized)
    #[allow(clippy::type_complexity)]
    listeners: Vec<Box<dyn DocumentListener>>,
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Document")
            .field("entities", &self.entities)
            .field("layers", &self.layers)
            .field("metadata", &self.metadata)
            .field(
                "listeners",
                &format!("[{} listeners]", self.listeners.len()),
            )
            .finish()
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    /// Create a new empty document
    pub fn new() -> Self {
        let mut layers = HashMap::new();
        // Add default layer "0" like AutoCAD
        layers.insert("0".to_string(), Layer::new("0".to_string()));

        Self {
            entities: HashMap::new(),
            layers,
            metadata: DocumentMetadata::default(),
            listeners: Vec::new(),
        }
    }

    /// Create a document with a specific name
    pub fn with_name(name: String) -> Self {
        let mut doc = Self::new();
        doc.metadata.name = name;
        doc
    }

    /// Add an entity to the document
    ///
    /// Returns the entity ID of the added entity.
    /// Emits an EntityAdded event to all listeners.
    pub fn add_entity(&mut self, entity: Entity) -> EntityId {
        let id = entity.id();
        self.entities.insert(id, entity);
        self.update_modified();
        self.emit_event(DocumentEvent::EntityAdded(id));
        id
    }

    /// Remove an entity from the document
    ///
    /// Returns the removed entity if it existed.
    /// Emits an EntityRemoved event to all listeners.
    pub fn remove_entity(&mut self, id: EntityId) -> Option<Entity> {
        let entity = self.entities.remove(&id);
        if entity.is_some() {
            self.update_modified();
            self.emit_event(DocumentEvent::EntityRemoved(id));
        }
        entity
    }

    /// Modify an entity in the document
    ///
    /// Applies the given function to the entity if it exists.
    /// Emits an EntityModified event to all listeners.
    ///
    /// Returns Ok(()) if the entity was modified, or an error if not found.
    pub fn modify_entity<F>(&mut self, id: EntityId, f: F) -> Result<(), DocumentError>
    where
        F: FnOnce(&mut Entity),
    {
        if let Some(entity) = self.entities.get_mut(&id) {
            f(entity);
            self.update_modified();
            self.emit_event(DocumentEvent::EntityModified(id));
            Ok(())
        } else {
            Err(DocumentError::EntityNotFound(id))
        }
    }

    /// Get an entity by ID (read-only)
    pub fn get_entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.get(&id)
    }

    /// Get a mutable reference to an entity by ID
    ///
    /// Note: This does NOT emit events. Use `modify_entity` for tracked changes.
    pub fn get_entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        self.entities.get_mut(&id)
    }

    /// Get all entities (read-only iterator)
    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities.values()
    }

    /// Get all entity IDs
    pub fn entity_ids(&self) -> impl Iterator<Item = &EntityId> {
        self.entities.keys()
    }

    /// Get the number of entities in the document
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Check if the document contains an entity with the given ID
    pub fn contains_entity(&self, id: &EntityId) -> bool {
        self.entities.contains_key(id)
    }

    /// Add a layer to the document
    pub fn add_layer(&mut self, layer: Layer) {
        let name = layer.name.clone();
        self.layers.insert(name.clone(), layer);
        self.update_modified();
        self.emit_event(DocumentEvent::LayerAdded(name));
    }

    /// Remove a layer from the document
    pub fn remove_layer(&mut self, name: &str) -> Option<Layer> {
        let layer = self.layers.remove(name);
        if layer.is_some() {
            self.update_modified();
            self.emit_event(DocumentEvent::LayerRemoved(name.to_string()));
        }
        layer
    }

    /// Get a layer by name
    pub fn get_layer(&self, name: &str) -> Option<&Layer> {
        self.layers.get(name)
    }

    /// Get a mutable reference to a layer
    pub fn get_layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        self.layers.get_mut(name)
    }

    /// Modify a layer in the document
    pub fn modify_layer<F>(&mut self, name: &str, f: F) -> Result<(), DocumentError>
    where
        F: FnOnce(&mut Layer),
    {
        if let Some(layer) = self.layers.get_mut(name) {
            f(layer);
            self.update_modified();
            self.emit_event(DocumentEvent::LayerModified(name.to_string()));
            Ok(())
        } else {
            Err(DocumentError::LayerNotFound(name.to_string()))
        }
    }

    /// Get all layers
    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers.values()
    }

    /// Get the number of layers
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Get document metadata
    pub fn metadata(&self) -> &DocumentMetadata {
        &self.metadata
    }

    /// Set document name
    pub fn set_name(&mut self, name: String) {
        self.metadata.name = name;
        self.update_modified();
    }

    /// Register a listener for document changes
    pub fn add_listener(&mut self, listener: Box<dyn DocumentListener>) {
        self.listeners.push(listener);
    }

    /// Clear all listeners
    pub fn clear_listeners(&mut self) {
        self.listeners.clear();
    }

    /// Clear all entities from the document
    pub fn clear_entities(&mut self) {
        let ids: Vec<EntityId> = self.entities.keys().copied().collect();
        self.entities.clear();
        self.update_modified();
        for id in ids {
            self.emit_event(DocumentEvent::EntityRemoved(id));
        }
    }

    /// Emit an event to all listeners
    fn emit_event(&mut self, event: DocumentEvent) {
        for listener in &mut self.listeners {
            listener.on_document_event(&event);
        }
    }

    /// Update the modified timestamp
    fn update_modified(&mut self) {
        self.metadata.modified_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.metadata.version += 1;
    }
}

/// Serialization support for Document
impl Document {
    /// Serialize the document to JSON
    pub fn to_json(&self) -> Result<String, DocumentError> {
        // #[allow(json_in_hot_path)] Document persistence keeps human-readable interchange.
        let serializable = SerializableDocument {
            entities: self.entities.clone(),
            layers: self.layers.clone(),
            metadata: self.metadata.clone(),
        };
        serde_json::to_string(&serializable).map_err(DocumentError::from)
    }

    /// Deserialize a document from JSON
    pub fn from_json(json: &str) -> Result<Self, DocumentError> {
        // #[allow(json_in_hot_path)] Document persistence keeps human-readable interchange.
        let serializable: SerializableDocument = serde_json::from_str(json)?;
        Ok(Self {
            entities: serializable.entities,
            layers: serializable.layers,
            metadata: serializable.metadata,
            listeners: Vec::new(),
        })
    }
}

/// Serializable version of Document (without listeners)
#[derive(serde::Serialize, serde::Deserialize)]
struct SerializableDocument {
    entities: HashMap<EntityId, Entity>,
    layers: HashMap<String, Layer>,
    metadata: DocumentMetadata,
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{LineStyle, Point2D};
    use uuid::Uuid;

    fn create_test_line(id: Uuid) -> Entity {
        Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        }
    }

    #[test]
    fn test_document_new() {
        let doc = Document::new();
        assert_eq!(doc.entity_count(), 0);
        assert_eq!(doc.layer_count(), 1); // Default layer "0"
        assert!(doc.get_layer("0").is_some());
    }

    #[test]
    fn test_add_entity() {
        let mut doc = Document::new();
        let id = Uuid::new_v4();
        let entity = create_test_line(id);

        let returned_id = doc.add_entity(entity);

        assert_eq!(returned_id, id);
        assert_eq!(doc.entity_count(), 1);
        assert!(doc.contains_entity(&id));
    }

    #[test]
    fn test_remove_entity() {
        let mut doc = Document::new();
        let id = Uuid::new_v4();
        let entity = create_test_line(id);
        doc.add_entity(entity);

        let removed = doc.remove_entity(id);

        assert!(removed.is_some());
        assert_eq!(doc.entity_count(), 0);
        assert!(!doc.contains_entity(&id));
    }

    #[test]
    fn test_modify_entity() {
        let mut doc = Document::new();
        let id = Uuid::new_v4();
        let entity = create_test_line(id);
        doc.add_entity(entity);

        let result = doc.modify_entity(id, |e| {
            if let Entity::Line { end, .. } = e {
                *end = Point2D::new(20.0, 20.0);
            }
        });

        assert!(result.is_ok());
        if let Some(Entity::Line { end, .. }) = doc.get_entity(id) {
            assert_eq!(end.x, 20.0);
            assert_eq!(end.y, 20.0);
        } else {
            panic!("Entity not found or wrong type");
        }
    }

    #[test]
    fn test_modify_nonexistent_entity() {
        let mut doc = Document::new();
        let id = Uuid::new_v4();

        let result = doc.modify_entity(id, |_| {});

        assert!(matches!(result, Err(DocumentError::EntityNotFound(_))));
    }

    #[test]
    fn test_json_serialization() {
        let mut doc = Document::new();
        let id = Uuid::new_v4();
        let entity = create_test_line(id);
        doc.add_entity(entity);

        let json = doc.to_json().unwrap();
        let restored = Document::from_json(&json).unwrap();

        assert_eq!(restored.entity_count(), 1);
        assert!(restored.contains_entity(&id));
    }
}
