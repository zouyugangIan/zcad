//! Property-based tests for Scene-Document consistency
//!
//! **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**

use std::sync::{Arc, RwLock};

use proptest::prelude::*;
use uuid::Uuid;

use hycad_core::{SceneListener, Scene};
use hycad_core_types::{Entity, LineStyle, Point2D};
use hycad_model::{Document, DocumentEvent, DocumentListener};

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random Line entity
fn arb_line() -> impl Strategy<Value = Entity> {
    (arb_point2d(), arb_point2d()).prop_map(|(start, end)| Entity::Line {
        id: Uuid::new_v4(),
        start,
        end,
        style: LineStyle::default(),
        layer: "0".to_string(),
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**
    /// **Validates: Requirements 1.1, 1.3**
    ///
    /// For any Document and its associated Scene, after initial sync,
    /// the Scene SHALL contain exactly the same entities as the Document.
    #[test]
    fn prop_initial_sync_consistency(entities in prop::collection::vec(arb_line(), 1..20)) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        // Add entities to document
        for entity in &entities {
            document.write().unwrap().add_entity(entity.clone());
        }
        
        // Perform initial sync
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.initial_sync();
        
        // Verify consistency
        let doc_guard = document.read().unwrap();
        let scene_guard = scene.read().unwrap();
        
        prop_assert_eq!(scene_guard.geometry().entities.len(), doc_guard.entity_count());
        
        for entity in doc_guard.entities() {
            let found = scene_guard.geometry().entities.iter().any(|e| e.id() == entity.id());
            prop_assert!(found, "Entity {} not found in scene", entity.id());
        }
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**
    /// **Validates: Requirements 1.1, 1.3**
    ///
    /// For any entity added to Document, the Scene SHALL contain that entity
    /// after the EntityAdded event is processed.
    #[test]
    fn prop_entity_added_consistency(entity in arb_line()) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        let entity_id = entity.id();
        document.write().unwrap().add_entity(entity);
        
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.on_document_event(&DocumentEvent::EntityAdded(entity_id));
        
        let scene_guard = scene.read().unwrap();
        let found = scene_guard.geometry().entities.iter().any(|e| e.id() == entity_id);
        prop_assert!(found);
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**
    /// **Validates: Requirements 1.1, 1.3**
    ///
    /// For any entity removed from Document, the Scene SHALL NOT contain that entity
    /// after the EntityRemoved event is processed.
    #[test]
    fn prop_entity_removed_consistency(entity in arb_line()) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        let entity_id = entity.id();
        
        // Add entity to both
        document.write().unwrap().add_entity(entity.clone());
        scene.write().unwrap().geometry_mut().entities.push(entity);
        
        // Remove from document
        document.write().unwrap().remove_entity(entity_id);
        
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        listener.on_document_event(&DocumentEvent::EntityRemoved(entity_id));
        
        let scene_guard = scene.read().unwrap();
        let found = scene_guard.geometry().entities.iter().any(|e| e.id() == entity_id);
        prop_assert!(!found);
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**
    /// **Validates: Requirements 1.1, 1.3**
    ///
    /// For any sequence of add/remove operations, the Scene SHALL remain consistent
    /// with the Document.
    #[test]
    fn prop_sequence_consistency(
        entities in prop::collection::vec(arb_line(), 5..15),
        remove_indices in prop::collection::vec(0usize..5, 1..3)
    ) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        let mut listener = SceneListener::new(scene.clone(), document.clone());
        
        // Add all entities
        let mut entity_ids = Vec::new();
        for entity in &entities {
            let id = entity.id();
            entity_ids.push(id);
            document.write().unwrap().add_entity(entity.clone());
            listener.on_document_event(&DocumentEvent::EntityAdded(id));
        }
        
        // Remove some entities
        for &idx in &remove_indices {
            let idx = idx % entity_ids.len();
            let id = entity_ids[idx];
            document.write().unwrap().remove_entity(id);
            listener.on_document_event(&DocumentEvent::EntityRemoved(id));
        }
        
        // Verify consistency
        let doc_guard = document.read().unwrap();
        let scene_guard = scene.read().unwrap();
        
        prop_assert_eq!(scene_guard.geometry().entities.len(), doc_guard.entity_count());
    }

    /// **Feature: architecture-refactoring, Property 17: Selection Highlight Toggle**
    /// **Validates: Requirements 8.1, 8.2**
    ///
    /// For any entity, when selected the highlight state SHALL be true,
    /// and when deselected it SHALL be false.
    #[test]
    fn prop_highlight_toggle(entity in arb_line()) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        let entity_id = entity.id();
        
        let mut listener = SceneListener::new(scene, document);
        
        // Initially not highlighted
        prop_assert!(!listener.is_highlighted(&entity_id));
        
        // Set highlight
        listener.set_highlight(entity_id, true);
        prop_assert!(listener.is_highlighted(&entity_id));
        
        // Clear highlight
        listener.set_highlight(entity_id, false);
        prop_assert!(!listener.is_highlighted(&entity_id));
    }

    /// **Feature: architecture-refactoring, Property 17: Selection Highlight Toggle**
    /// **Validates: Requirements 8.1, 8.2**
    ///
    /// For any set of highlighted entities, clear_highlights SHALL remove all highlights.
    #[test]
    fn prop_clear_highlights(entities in prop::collection::vec(arb_line(), 1..10)) {
        let scene = Arc::new(RwLock::new(Scene::new()));
        let document = Arc::new(RwLock::new(Document::new()));
        
        let mut listener = SceneListener::new(scene, document);
        
        // Highlight all entities
        for entity in &entities {
            listener.set_highlight(entity.id(), true);
        }
        
        // Clear all highlights
        listener.clear_highlights();
        
        // Verify all cleared
        for entity in &entities {
            prop_assert!(!listener.is_highlighted(&entity.id()));
        }
        prop_assert!(listener.highlighted_ids().is_empty());
    }
}
