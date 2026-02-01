//! Property-based tests for Document
//!
//! **Feature: architecture-refactoring, Property 1: Document-Scene Consistency**
//! For any Document and its associated Scene, after any sequence of Document
//! modifications, the Scene SHALL contain exactly the same entities as the Document.

use proptest::prelude::*;
use uuid::Uuid;

use hycad_core_types::{Color, Entity, LineStyle, LineType, Lineweight, Point2D};
use hycad_model::Document;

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

/// Generate a random Circle entity
fn arb_circle() -> impl Strategy<Value = Entity> {
    (arb_point2d(), 0.1..100.0f64, arb_line_style()).prop_map(|(center, radius, style)| {
        Entity::Circle {
            id: Uuid::new_v4(),
            center,
            radius,
            style,
            layer: "0".to_string(),
        }
    })
}

/// Generate a random Arc entity
fn arb_arc() -> impl Strategy<Value = Entity> {
    (
        arb_point2d(),
        0.1..100.0f64,
        0.0..std::f64::consts::TAU,
        0.0..std::f64::consts::TAU,
        arb_line_style(),
    )
        .prop_map(
            |(center, radius, start_angle, end_angle, style)| Entity::Arc {
                id: Uuid::new_v4(),
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer: "0".to_string(),
            },
        )
}

/// Generate a random entity (Line, Circle, or Arc)
fn arb_entity() -> impl Strategy<Value = Entity> {
    prop_oneof![arb_line(), arb_circle(), arb_arc(),]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any entity added to a Document, the Document SHALL contain that entity.
    #[test]
    fn prop_document_add_entity_contains(entity in arb_entity()) {
        let mut doc = Document::new();
        let id = entity.id();

        doc.add_entity(entity);

        prop_assert!(doc.contains_entity(&id));
        prop_assert_eq!(doc.entity_count(), 1);
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any entity removed from a Document, the Document SHALL NOT contain that entity.
    #[test]
    fn prop_document_remove_entity_not_contains(entity in arb_entity()) {
        let mut doc = Document::new();
        let id = entity.id();

        doc.add_entity(entity);
        let removed = doc.remove_entity(id);

        prop_assert!(removed.is_some());
        prop_assert!(!doc.contains_entity(&id));
        prop_assert_eq!(doc.entity_count(), 0);
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any sequence of entity additions, the Document SHALL contain all added entities.
    #[test]
    fn prop_document_multiple_entities(entities in prop::collection::vec(arb_entity(), 1..20)) {
        let mut doc = Document::new();
        let mut ids = Vec::new();

        for entity in entities {
            let id = entity.id();
            ids.push(id);
            doc.add_entity(entity);
        }

        prop_assert_eq!(doc.entity_count(), ids.len());
        for id in &ids {
            prop_assert!(doc.contains_entity(id));
        }
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any entity modification, the Document SHALL reflect the modification.
    #[test]
    fn prop_document_modify_entity(entity in arb_line(), new_end in arb_point2d()) {
        let mut doc = Document::new();
        let id = entity.id();
        doc.add_entity(entity);

        let result = doc.modify_entity(id, |e| {
            if let Entity::Line { end, .. } = e {
                *end = new_end;
            }
        });

        prop_assert!(result.is_ok());
        if let Some(Entity::Line { end, .. }) = doc.get_entity(id) {
            prop_assert_eq!(end.x, new_end.x);
            prop_assert_eq!(end.y, new_end.y);
        } else {
            prop_assert!(false, "Entity not found or wrong type");
        }
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any entity, the entity count SHALL increase by 1 after adding.
    #[test]
    fn prop_document_entity_count_increases(entity in arb_entity()) {
        let mut doc = Document::new();
        let initial_count = doc.entity_count();

        doc.add_entity(entity);

        prop_assert_eq!(doc.entity_count(), initial_count + 1);
    }

    /// **Feature: architecture-refactoring, Property 1: Document-Scene Consistency (partial - Document side)**
    /// **Validates: Requirements 1.1**
    ///
    /// For any entity, the entity count SHALL decrease by 1 after removing.
    #[test]
    fn prop_document_entity_count_decreases(entity in arb_entity()) {
        let mut doc = Document::new();
        let id = entity.id();
        doc.add_entity(entity);
        let count_after_add = doc.entity_count();

        doc.remove_entity(id);

        prop_assert_eq!(doc.entity_count(), count_after_add - 1);
    }
}
