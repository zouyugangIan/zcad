//! Test utilities for headless testing
//!
//! Provides helper functions for creating test documents and selections.

use hycad_core_types::{Entity, EntityId, LineStyle, Point2D};
use hycad_model::Document;
use uuid::Uuid;

use crate::SelectionState;

/// Create a test document with predefined entities
pub fn create_test_document(entities: Vec<Entity>) -> Document {
    let mut doc = Document::new();
    for entity in entities {
        doc.add_entity(entity);
    }
    doc
}

/// Create a test selection with predefined IDs
pub fn create_test_selection(ids: Vec<EntityId>) -> SelectionState {
    let mut selection = SelectionState::new();
    for id in ids {
        selection.add(id);
    }
    selection
}

/// Create a test line entity
pub fn create_test_line(start: Point2D, end: Point2D) -> Entity {
    Entity::Line {
        id: Uuid::new_v4(),
        start,
        end,
        style: LineStyle::default(),
        layer: "0".to_string(),
    }
}

/// Create a test circle entity
pub fn create_test_circle(center: Point2D, radius: f64) -> Entity {
    Entity::Circle {
        id: Uuid::new_v4(),
        center,
        radius,
        style: LineStyle::default(),
        layer: "0".to_string(),
    }
}

/// Create a test arc entity
pub fn create_test_arc(center: Point2D, radius: f64, start_angle: f64, end_angle: f64) -> Entity {
    Entity::Arc {
        id: Uuid::new_v4(),
        center,
        radius,
        start_angle,
        end_angle,
        style: LineStyle::default(),
        layer: "0".to_string(),
    }
}

/// Create a test point entity
pub fn create_test_point(position: Point2D) -> Entity {
    Entity::Point {
        id: Uuid::new_v4(),
        position,
        style: LineStyle::default(),
        layer: "0".to_string(),
    }
}

/// Create a document with a grid of lines
pub fn create_grid_document(rows: usize, cols: usize, spacing: f64) -> Document {
    let mut entities = Vec::new();
    
    // Horizontal lines
    for row in 0..=rows {
        let y = row as f64 * spacing;
        entities.push(create_test_line(
            Point2D::new(0.0, y),
            Point2D::new(cols as f64 * spacing, y),
        ));
    }
    
    // Vertical lines
    for col in 0..=cols {
        let x = col as f64 * spacing;
        entities.push(create_test_line(
            Point2D::new(x, 0.0),
            Point2D::new(x, rows as f64 * spacing),
        ));
    }
    
    create_test_document(entities)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_test_document() {
        let entities = vec![
            create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0)),
            create_test_circle(Point2D::new(5.0, 5.0), 3.0),
        ];
        
        let doc = create_test_document(entities);
        
        assert_eq!(doc.entity_count(), 2);
    }

    #[test]
    fn test_create_test_selection() {
        let ids = vec![Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        
        let selection = create_test_selection(ids.clone());
        
        assert_eq!(selection.count(), 3);
        for id in &ids {
            assert!(selection.contains(id));
        }
    }

    #[test]
    fn test_create_grid_document() {
        let doc = create_grid_document(2, 3, 10.0);
        
        // 3 horizontal lines (rows 0, 1, 2) + 4 vertical lines (cols 0, 1, 2, 3)
        assert_eq!(doc.entity_count(), 7);
    }
}
