//! Scene Listener - Bridges Document events to Scene updates
//!
//! Implements DocumentListener to reactively update Scene when Document changes.

use std::collections::HashSet;
use std::sync::{Arc, RwLock};

use hycad_core_types::{EntityId, Scene};
use hycad_model::{Document, DocumentEvent, DocumentListener};

/// Adapter that listens to Document events and updates Scene accordingly
///
/// This provides the bridge between the Document (single source of truth)
/// and the Scene (rendering cache).
pub struct SceneListener {
    /// Reference to the scene to update
    scene: Arc<RwLock<Scene>>,
    /// Reference to the document for entity lookup
    document: Arc<RwLock<Document>>,
    /// Set of highlighted entity IDs for selection visualization
    highlighted_entities: HashSet<EntityId>,
    /// Dirty flag indicating scene needs re-render
    dirty: bool,
}

impl SceneListener {
    /// Create a new SceneListener
    pub fn new(scene: Arc<RwLock<Scene>>, document: Arc<RwLock<Document>>) -> Self {
        Self {
            scene,
            document,
            highlighted_entities: HashSet::new(),
            dirty: true,
        }
    }

    /// Perform initial sync from document to scene
    pub fn initial_sync(&mut self) {
        if let (Ok(doc), Ok(mut scene)) = (self.document.read(), self.scene.write()) {
            // Sync entities to geometry
            let geometry = scene.geometry_mut();
            geometry.entities.clear();
            for entity in doc.entities() {
                geometry.entities.push(entity.clone());
            }
            self.dirty = true;
        }
    }

    /// Check if scene is dirty
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Clear dirty flag
    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    /// Set highlight state for an entity
    pub fn set_highlight(&mut self, id: EntityId, highlighted: bool) {
        if highlighted {
            self.highlighted_entities.insert(id);
        } else {
            self.highlighted_entities.remove(&id);
        }
        self.dirty = true;
    }

    /// Clear all highlights
    pub fn clear_highlights(&mut self) {
        self.highlighted_entities.clear();
        self.dirty = true;
    }

    /// Get highlighted entity IDs
    pub fn highlighted_ids(&self) -> &HashSet<EntityId> {
        &self.highlighted_entities
    }

    /// Check if an entity is highlighted
    pub fn is_highlighted(&self, id: &EntityId) -> bool {
        self.highlighted_entities.contains(id)
    }
}

impl DocumentListener for SceneListener {
    fn on_document_event(&mut self, event: &DocumentEvent) {
        let doc_guard = match self.document.read() {
            Ok(guard) => guard,
            Err(_) => return, // Document lock poisoned
        };

        let mut scene_guard = match self.scene.write() {
            Ok(guard) => guard,
            Err(_) => return, // Scene lock poisoned
        };

        let geometry = scene_guard.geometry_mut();

        match event {
            DocumentEvent::EntityAdded(id) => {
                if let Some(entity) = doc_guard.get_entity(*id) {
                    geometry.entities.push(entity.clone());
                    self.dirty = true;
                }
            }
            DocumentEvent::EntityRemoved(id) => {
                geometry.entities.retain(|e| e.id() != *id);
                self.highlighted_entities.remove(id);
                self.dirty = true;
            }
            DocumentEvent::EntityModified(id) => {
                if let Some(entity) = doc_guard.get_entity(*id) {
                    // Find and update the entity
                    if let Some(existing) = geometry.entities.iter_mut().find(|e| e.id() == *id) {
                        *existing = entity.clone();
                        self.dirty = true;
                    }
                }
            }
            DocumentEvent::LayerAdded(name) => {
                if let Some(layer) = doc_guard.get_layer(name) {
                    geometry.layers.insert(name.clone(), layer.clone());
                    self.dirty = true;
                }
            }
            DocumentEvent::LayerRemoved(name) => {
                geometry.layers.remove(name);
                self.dirty = true;
            }
            DocumentEvent::LayerModified(name) => {
                if let Some(layer) = doc_guard.get_layer(name) {
                    geometry.layers.insert(name.clone(), layer.clone());
                    self.dirty = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Entity, LineStyle, Point2D};
    use uuid::Uuid;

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
    fn test_scene_listener_entity_added() {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));

        let entity = create_test_line();
        let entity_id = entity.id();

        // Add entity to document
        document.write().unwrap().add_entity(entity.clone());

        // Create listener and handle event
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.on_document_event(&DocumentEvent::EntityAdded(entity_id));

        // Verify scene was updated
        let scene_guard = scene.read().unwrap();
        assert!(
            scene_guard
                .geometry()
                .entities
                .iter()
                .any(|e| e.id() == entity_id)
        );
        assert!(listener.is_dirty());
    }

    #[test]
    fn test_scene_listener_entity_removed() {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));

        let entity = create_test_line();
        let entity_id = entity.id();

        // Add entity to both document and scene
        document.write().unwrap().add_entity(entity.clone());
        scene.write().unwrap().geometry_mut().entities.push(entity);

        // Remove from document
        document.write().unwrap().remove_entity(entity_id);

        // Create listener and handle event
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.on_document_event(&DocumentEvent::EntityRemoved(entity_id));

        // Verify scene was updated
        let scene_guard = scene.read().unwrap();
        assert!(
            !scene_guard
                .geometry()
                .entities
                .iter()
                .any(|e| e.id() == entity_id)
        );
    }

    #[test]
    fn test_scene_listener_initial_sync() {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));

        // Add entities to document
        let entity1 = create_test_line();
        let entity2 = create_test_line();
        let id1 = entity1.id();
        let id2 = entity2.id();

        document.write().unwrap().add_entity(entity1);
        document.write().unwrap().add_entity(entity2);

        // Perform initial sync
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.initial_sync();

        // Verify scene has all entities
        let scene_guard = scene.read().unwrap();
        assert_eq!(scene_guard.geometry().entities.len(), 2);
        assert!(
            scene_guard
                .geometry()
                .entities
                .iter()
                .any(|e| e.id() == id1)
        );
        assert!(
            scene_guard
                .geometry()
                .entities
                .iter()
                .any(|e| e.id() == id2)
        );
    }

    #[test]
    fn test_scene_listener_highlight() {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));

        let entity = create_test_line();
        let entity_id = entity.id();

        let mut listener = SceneListener::new(scene, document);

        // Set highlight
        listener.set_highlight(entity_id, true);
        assert!(listener.is_highlighted(&entity_id));

        // Clear highlight
        listener.set_highlight(entity_id, false);
        assert!(!listener.is_highlighted(&entity_id));
    }
}
