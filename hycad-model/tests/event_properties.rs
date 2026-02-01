//! Property-based tests for Document event emission
//!
//! **Feature: architecture-refactoring, Property 12: Document Event Propagation**
//! For any Document modification, the registered listeners SHALL receive the corresponding event.

use std::sync::{Arc, Mutex};

use proptest::prelude::*;
use uuid::Uuid;

use hycad_core_types::{Color, Entity, Layer, LineStyle, LineType, Lineweight, Point2D};
use hycad_model::{Document, DocumentEvent, DocumentListener};

/// A test listener that records all received events
struct TestListener {
    events: Arc<Mutex<Vec<DocumentEvent>>>,
}

impl TestListener {
    fn new() -> (Self, Arc<Mutex<Vec<DocumentEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                events: Arc::clone(&events),
            },
            events,
        )
    }
}

impl DocumentListener for TestListener {
    fn on_document_event(&mut self, event: &DocumentEvent) {
        self.events.lock().unwrap().push(event.clone());
    }
}

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random LineStyle
fn arb_line_style() -> impl Strategy<Value = LineStyle> {
    Just(LineStyle {
        color: Color::Index(7),
        width: 0.25,
        line_type: LineType::Solid,
        lineweight: Lineweight::ByLayer,
        linetype_name: None,
    })
}

/// Generate a random Line entity
fn arb_line() -> impl Strategy<Value = Entity> {
    (arb_point2d(), arb_point2d(), arb_line_style()).prop_map(|(start, end, style)| Entity::Line {
        id: Uuid::new_v4(),
        start,
        end,
        style,
        layer: "0".to_string(),
    })
}

/// Generate a random entity
fn arb_entity() -> impl Strategy<Value = Entity> {
    arb_line()
}

/// Generate a random layer name
fn arb_layer_name() -> impl Strategy<Value = String> {
    "[a-zA-Z][a-zA-Z0-9_]{0,10}".prop_map(|s| s)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For any entity added to a Document, the listener SHALL receive an EntityAdded event.
    #[test]
    fn prop_document_emits_entity_added_event(entity in arb_entity()) {
        let mut doc = Document::new();
        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        let id = entity.id();
        doc.add_entity(entity);

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), 1);
        prop_assert_eq!(received[0].clone(), DocumentEvent::EntityAdded(id));
    }

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For any entity removed from a Document, the listener SHALL receive an EntityRemoved event.
    #[test]
    fn prop_document_emits_entity_removed_event(entity in arb_entity()) {
        let mut doc = Document::new();
        let id = entity.id();
        doc.add_entity(entity);

        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        doc.remove_entity(id);

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), 1);
        prop_assert_eq!(received[0].clone(), DocumentEvent::EntityRemoved(id));
    }

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For any entity modified in a Document, the listener SHALL receive an EntityModified event.
    #[test]
    fn prop_document_emits_entity_modified_event(entity in arb_line(), new_end in arb_point2d()) {
        let mut doc = Document::new();
        let id = entity.id();
        doc.add_entity(entity);

        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        let _ = doc.modify_entity(id, |e| {
            if let Entity::Line { end, .. } = e {
                *end = new_end;
            }
        });

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), 1);
        prop_assert_eq!(received[0].clone(), DocumentEvent::EntityModified(id));
    }

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For any layer added to a Document, the listener SHALL receive a LayerAdded event.
    #[test]
    fn prop_document_emits_layer_added_event(layer_name in arb_layer_name()) {
        let mut doc = Document::new();
        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        let layer = Layer::new(layer_name.clone());
        doc.add_layer(layer);

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), 1);
        prop_assert_eq!(received[0].clone(), DocumentEvent::LayerAdded(layer_name));
    }

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For any layer removed from a Document, the listener SHALL receive a LayerRemoved event.
    #[test]
    fn prop_document_emits_layer_removed_event(layer_name in arb_layer_name()) {
        let mut doc = Document::new();
        let layer = Layer::new(layer_name.clone());
        doc.add_layer(layer);

        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        doc.remove_layer(&layer_name);

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), 1);
        prop_assert_eq!(received[0].clone(), DocumentEvent::LayerRemoved(layer_name));
    }

    /// **Feature: architecture-refactoring, Property 12: Document Event Propagation**
    /// **Validates: Requirements 4.5, 5.1, 5.2**
    ///
    /// For multiple entity operations, the listener SHALL receive all corresponding events in order.
    #[test]
    fn prop_document_emits_events_in_order(entities in prop::collection::vec(arb_entity(), 1..10)) {
        let mut doc = Document::new();
        let (listener, events) = TestListener::new();
        doc.add_listener(Box::new(listener));

        let mut expected_ids = Vec::new();
        for entity in entities {
            let id = entity.id();
            expected_ids.push(id);
            doc.add_entity(entity);
        }

        let received = events.lock().unwrap();
        prop_assert_eq!(received.len(), expected_ids.len());
        for (i, id) in expected_ids.iter().enumerate() {
            prop_assert_eq!(received[i].clone(), DocumentEvent::EntityAdded(*id));
        }
    }
}
