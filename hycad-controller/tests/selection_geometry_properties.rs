//! Property-based tests for selection geometry operations
//!
//! **Feature: architecture-refactoring, Property 4: Point Selection Correctness**
//! **Feature: architecture-refactoring, Property 5: Box Selection Mode Correctness**

use proptest::prelude::*;
use uuid::Uuid;

use hycad_core_types::{Entity, LineStyle, Point2D};
use hycad_controller::{select_at_point, select_in_box, SelectionMode};
use hycad_model::Document;

/// Generate a random Point2D within a reasonable range
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-100.0..100.0, -100.0..100.0).prop_map(|(x, y)| Point2D::new(x, y))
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

/// Generate a random Circle entity
fn arb_circle() -> impl Strategy<Value = Entity> {
    (arb_point2d(), 1.0..50.0f64).prop_map(|(center, radius)| Entity::Circle {
        id: Uuid::new_v4(),
        center,
        radius,
        style: LineStyle::default(),
        layer: "0".to_string(),
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 4: Point Selection Correctness**
    /// **Validates: Requirements 2.2**
    ///
    /// For any point on a line entity, point selection SHALL return that entity.
    #[test]
    fn prop_point_selection_on_line(
        start in arb_point2d(),
        end in arb_point2d(),
        t in 0.1..0.9f64
    ) {
        // Skip degenerate lines
        let dx = end.x - start.x;
        let dy = end.y - start.y;
        let len = (dx * dx + dy * dy).sqrt();
        prop_assume!(len > 1.0);

        let mut doc = Document::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start,
            end,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let line_id = line.id();
        doc.add_entity(line);

        // Point on the line
        let point_on_line = Point2D::new(
            start.x + t * dx,
            start.y + t * dy,
        );

        let result = select_at_point(&doc, point_on_line, Some(1.0));
        prop_assert_eq!(result, Some(line_id));
    }

    /// **Feature: architecture-refactoring, Property 4: Point Selection Correctness**
    /// **Validates: Requirements 2.2**
    ///
    /// For any point on a circle entity, point selection SHALL return that entity.
    #[test]
    fn prop_point_selection_on_circle(
        center in arb_point2d(),
        radius in 5.0..50.0f64,
        angle in 0.0..std::f64::consts::TAU
    ) {
        let mut doc = Document::new();
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center,
            radius,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let circle_id = circle.id();
        doc.add_entity(circle);

        // Point on the circle
        let point_on_circle = Point2D::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        );

        let result = select_at_point(&doc, point_on_circle, Some(1.0));
        prop_assert_eq!(result, Some(circle_id));
    }

    /// **Feature: architecture-refactoring, Property 4: Point Selection Correctness**
    /// **Validates: Requirements 2.2**
    ///
    /// For any point far from all entities, point selection SHALL return None.
    #[test]
    fn prop_point_selection_far_from_entities(entity in arb_line()) {
        let mut doc = Document::new();
        let bbox = entity.bounding_box();
        doc.add_entity(entity);

        // Point far from the entity
        let far_point = Point2D::new(
            bbox.max.x + 1000.0,
            bbox.max.y + 1000.0,
        );

        let result = select_at_point(&doc, far_point, Some(1.0));
        prop_assert_eq!(result, None);
    }

    /// **Feature: architecture-refactoring, Property 5: Box Selection Mode Correctness**
    /// **Validates: Requirements 2.3, 2.5**
    ///
    /// For Window mode, only fully enclosed entities SHALL be selected.
    #[test]
    fn prop_box_selection_window_mode(
        entity_center in arb_point2d(),
        entity_size in 5.0..20.0f64,
        box_margin in 5.0..30.0f64
    ) {
        let mut doc = Document::new();
        
        // Create a small entity
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: entity_center,
            radius: entity_size / 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        // Selection box that fully encloses the entity
        let start = Point2D::new(
            entity_center.x - entity_size - box_margin,
            entity_center.y - entity_size - box_margin,
        );
        let end = Point2D::new(
            entity_center.x + entity_size + box_margin,
            entity_center.y + entity_size + box_margin,
        );

        let result = select_in_box(&doc, start, end, SelectionMode::Window);
        prop_assert!(result.contains(&entity_id));
    }

    /// **Feature: architecture-refactoring, Property 5: Box Selection Mode Correctness**
    /// **Validates: Requirements 2.3, 2.5**
    ///
    /// For Window mode, partially enclosed entities SHALL NOT be selected.
    #[test]
    fn prop_box_selection_window_excludes_partial(
        entity_center in arb_point2d(),
        entity_size in 10.0..30.0f64
    ) {
        let mut doc = Document::new();
        
        // Create an entity
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: entity_center,
            radius: entity_size / 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        // Selection box that only partially covers the entity
        let start = Point2D::new(
            entity_center.x - entity_size / 4.0,
            entity_center.y - entity_size / 4.0,
        );
        let end = Point2D::new(
            entity_center.x + entity_size / 4.0,
            entity_center.y + entity_size / 4.0,
        );

        let result = select_in_box(&doc, start, end, SelectionMode::Window);
        prop_assert!(!result.contains(&entity_id));
    }

    /// **Feature: architecture-refactoring, Property 5: Box Selection Mode Correctness**
    /// **Validates: Requirements 2.3, 2.5**
    ///
    /// For Crossing mode, touching entities SHALL be selected.
    #[test]
    fn prop_box_selection_crossing_includes_touching(
        entity_center in arb_point2d(),
        entity_size in 10.0..30.0f64
    ) {
        let mut doc = Document::new();
        
        // Create an entity
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: entity_center,
            radius: entity_size / 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        // Selection box that touches but doesn't fully enclose
        let start = Point2D::new(
            entity_center.x - entity_size / 4.0,
            entity_center.y - entity_size / 4.0,
        );
        let end = Point2D::new(
            entity_center.x + entity_size / 4.0,
            entity_center.y + entity_size / 4.0,
        );

        let result = select_in_box(&doc, start, end, SelectionMode::Crossing);
        prop_assert!(result.contains(&entity_id));
    }

    /// **Feature: architecture-refactoring, Property 5: Box Selection Mode Correctness**
    /// **Validates: Requirements 2.3, 2.5**
    ///
    /// For both modes, completely disjoint entities SHALL NOT be selected.
    #[test]
    fn prop_box_selection_excludes_disjoint(
        entity_center in arb_point2d(),
        entity_size in 5.0..20.0f64,
        mode in prop_oneof![Just(SelectionMode::Window), Just(SelectionMode::Crossing)]
    ) {
        let mut doc = Document::new();
        
        // Create an entity
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: entity_center,
            radius: entity_size / 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        // Selection box far from the entity
        let start = Point2D::new(
            entity_center.x + entity_size + 100.0,
            entity_center.y + entity_size + 100.0,
        );
        let end = Point2D::new(
            entity_center.x + entity_size + 200.0,
            entity_center.y + entity_size + 200.0,
        );

        let result = select_in_box(&doc, start, end, mode);
        prop_assert!(!result.contains(&entity_id));
    }
}
