//! Selection geometry operations
//!
//! Provides point selection and box selection functionality.

use hycad_core_types::{BoundingBox, Entity, EntityId, Point2D};
use hycad_model::Document;

use crate::selection::{SelectionMode, SelectionState};

/// Tolerance for point selection (in world units)
const POINT_SELECTION_TOLERANCE: f64 = 5.0;

/// Select entity at a given point
///
/// Returns the entity ID at the given coordinates, or None if no entity is found.
/// Uses a tolerance-based hit test.
pub fn select_at_point(doc: &Document, point: Point2D, tolerance: Option<f64>) -> Option<EntityId> {
    let tol = tolerance.unwrap_or(POINT_SELECTION_TOLERANCE);
    
    // Find the closest entity within tolerance
    let mut closest: Option<(EntityId, f64)> = None;
    
    for entity in doc.entities() {
        if let Some(dist) = distance_to_entity(point, entity) {
            if dist <= tol {
                match closest {
                    None => closest = Some((entity.id(), dist)),
                    Some((_, prev_dist)) if dist < prev_dist => {
                        closest = Some((entity.id(), dist));
                    }
                    _ => {}
                }
            }
        }
    }
    
    closest.map(|(id, _)| id)
}

/// Select entities within a box
///
/// Returns entity IDs based on the selection mode:
/// - Window mode: only fully enclosed entities
/// - Crossing mode: touching or enclosed entities
pub fn select_in_box(
    doc: &Document,
    start: Point2D,
    end: Point2D,
    mode: SelectionMode,
) -> Vec<EntityId> {
    let selection_box = BoundingBox::new(
        Point2D::new(start.x.min(end.x), start.y.min(end.y)),
        Point2D::new(start.x.max(end.x), start.y.max(end.y)),
    );
    
    let mut selected = Vec::new();
    
    for entity in doc.entities() {
        let entity_box = entity.bounding_box();
        
        let should_select = match mode {
            SelectionMode::Window => is_fully_enclosed(&entity_box, &selection_box),
            SelectionMode::Crossing => is_touching_or_enclosed(&entity_box, &selection_box),
        };
        
        if should_select {
            selected.push(entity.id());
        }
    }
    
    selected
}

/// Update selection state based on point selection
pub fn update_selection_at_point(
    selection: &mut SelectionState,
    doc: &Document,
    point: Point2D,
    modifier: SelectionModifier,
    tolerance: Option<f64>,
) {
    if let Some(id) = select_at_point(doc, point, tolerance) {
        match modifier {
            SelectionModifier::Replace => {
                selection.clear();
                selection.add(id);
            }
            SelectionModifier::Add => {
                selection.add(id);
            }
            SelectionModifier::Toggle => {
                selection.toggle(id);
            }
        }
    } else if matches!(modifier, SelectionModifier::Replace) {
        selection.clear();
    }
}

/// Update selection state based on box selection
pub fn update_selection_in_box(
    selection: &mut SelectionState,
    doc: &Document,
    start: Point2D,
    end: Point2D,
    modifier: SelectionModifier,
) {
    // Determine mode based on selection direction
    let mode = if end.x >= start.x {
        SelectionMode::Window
    } else {
        SelectionMode::Crossing
    };
    
    let ids = select_in_box(doc, start, end, mode);
    
    match modifier {
        SelectionModifier::Replace => {
            selection.clear();
            selection.add_all(ids);
        }
        SelectionModifier::Add => {
            selection.add_all(ids);
        }
        SelectionModifier::Toggle => {
            for id in ids {
                selection.toggle(id);
            }
        }
    }
}

/// Selection modifier for combining selections
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionModifier {
    /// Replace current selection
    Replace,
    /// Add to current selection (Shift)
    Add,
    /// Toggle selection state (Ctrl)
    Toggle,
}

/// Check if entity bounding box is fully enclosed by selection box
fn is_fully_enclosed(entity_box: &BoundingBox, selection_box: &BoundingBox) -> bool {
    entity_box.min.x >= selection_box.min.x
        && entity_box.max.x <= selection_box.max.x
        && entity_box.min.y >= selection_box.min.y
        && entity_box.max.y <= selection_box.max.y
}

/// Check if entity bounding box is touching or enclosed by selection box
fn is_touching_or_enclosed(entity_box: &BoundingBox, selection_box: &BoundingBox) -> bool {
    // Check for intersection (not disjoint)
    !(entity_box.max.x < selection_box.min.x
        || entity_box.min.x > selection_box.max.x
        || entity_box.max.y < selection_box.min.y
        || entity_box.min.y > selection_box.max.y)
}

/// Calculate distance from a point to an entity
fn distance_to_entity(point: Point2D, entity: &Entity) -> Option<f64> {
    match entity {
        Entity::Line { start, end, .. } => Some(distance_to_line_segment(point, *start, *end)),
        Entity::Circle { center, radius, .. } => {
            let dist_to_center = point.distance_to(center);
            Some((dist_to_center - radius).abs())
        }
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => {
            // Simplified: check distance to arc center adjusted by radius
            let dist_to_center = point.distance_to(center);
            let angle = (point.y - center.y).atan2(point.x - center.x);
            
            // Check if angle is within arc range
            let in_arc = is_angle_in_range(angle, *start_angle, *end_angle);
            
            if in_arc {
                Some((dist_to_center - radius).abs())
            } else {
                // Distance to nearest endpoint
                let start_pt = Point2D::new(
                    center.x + radius * start_angle.cos(),
                    center.y + radius * start_angle.sin(),
                );
                let end_pt = Point2D::new(
                    center.x + radius * end_angle.cos(),
                    center.y + radius * end_angle.sin(),
                );
                Some(point.distance_to(&start_pt).min(point.distance_to(&end_pt)))
            }
        }
        Entity::Point { position, .. } => Some(point.distance_to(position)),
        Entity::Text { position, .. } => Some(point.distance_to(position)),
        Entity::Polyline { points, closed, .. } => {
            if points.is_empty() {
                return None;
            }
            let mut min_dist = f64::MAX;
            for i in 0..points.len() {
                let j = if i + 1 < points.len() {
                    i + 1
                } else if *closed {
                    0
                } else {
                    continue;
                };
                let dist = distance_to_line_segment(point, points[i], points[j]);
                min_dist = min_dist.min(dist);
            }
            if min_dist < f64::MAX {
                Some(min_dist)
            } else {
                None
            }
        }
        // For other entity types, use bounding box center distance
        _ => {
            let bbox = entity.bounding_box();
            let center = Point2D::new(
                (bbox.min.x + bbox.max.x) / 2.0,
                (bbox.min.y + bbox.max.y) / 2.0,
            );
            Some(point.distance_to(&center))
        }
    }
}

/// Calculate distance from a point to a line segment
fn distance_to_line_segment(point: Point2D, start: Point2D, end: Point2D) -> f64 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len_sq = dx * dx + dy * dy;
    
    if len_sq < 1e-10 {
        // Degenerate line segment (point)
        return point.distance_to(&start);
    }
    
    // Project point onto line
    let t = ((point.x - start.x) * dx + (point.y - start.y) * dy) / len_sq;
    let t = t.clamp(0.0, 1.0);
    
    let closest = Point2D::new(start.x + t * dx, start.y + t * dy);
    point.distance_to(&closest)
}

/// Check if an angle is within a range (handling wraparound)
fn is_angle_in_range(angle: f64, start: f64, end: f64) -> bool {
    use std::f64::consts::TAU;
    
    // Normalize angles to [0, 2π)
    let normalize = |a: f64| ((a % TAU) + TAU) % TAU;
    let angle = normalize(angle);
    let start = normalize(start);
    let end = normalize(end);
    
    if start <= end {
        angle >= start && angle <= end
    } else {
        // Arc crosses 0
        angle >= start || angle <= end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::LineStyle;
    use uuid::Uuid;

    fn create_test_line(start: Point2D, end: Point2D) -> Entity {
        Entity::Line {
            id: Uuid::new_v4(),
            start,
            end,
            style: LineStyle::default(),
            layer: "0".to_string(),
        }
    }

    #[test]
    fn test_distance_to_line_segment() {
        let start = Point2D::new(0.0, 0.0);
        let end = Point2D::new(10.0, 0.0);
        
        // Point on line
        let dist = distance_to_line_segment(Point2D::new(5.0, 0.0), start, end);
        assert!(dist < 0.001);
        
        // Point above line
        let dist = distance_to_line_segment(Point2D::new(5.0, 3.0), start, end);
        assert!((dist - 3.0).abs() < 0.001);
        
        // Point beyond end
        let dist = distance_to_line_segment(Point2D::new(15.0, 0.0), start, end);
        assert!((dist - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_is_fully_enclosed() {
        let selection = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        
        // Fully enclosed
        let entity = BoundingBox::new(Point2D::new(2.0, 2.0), Point2D::new(8.0, 8.0));
        assert!(is_fully_enclosed(&entity, &selection));
        
        // Partially outside
        let entity = BoundingBox::new(Point2D::new(-2.0, 2.0), Point2D::new(8.0, 8.0));
        assert!(!is_fully_enclosed(&entity, &selection));
    }

    #[test]
    fn test_is_touching_or_enclosed() {
        let selection = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        
        // Fully enclosed
        let entity = BoundingBox::new(Point2D::new(2.0, 2.0), Point2D::new(8.0, 8.0));
        assert!(is_touching_or_enclosed(&entity, &selection));
        
        // Partially overlapping
        let entity = BoundingBox::new(Point2D::new(-2.0, 2.0), Point2D::new(8.0, 8.0));
        assert!(is_touching_or_enclosed(&entity, &selection));
        
        // Completely outside
        let entity = BoundingBox::new(Point2D::new(20.0, 20.0), Point2D::new(30.0, 30.0));
        assert!(!is_touching_or_enclosed(&entity, &selection));
    }

    #[test]
    fn test_select_at_point() {
        let mut doc = Document::new();
        let line = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
        let line_id = line.id();
        doc.add_entity(line);
        
        // Point on line
        let result = select_at_point(&doc, Point2D::new(5.0, 0.0), Some(1.0));
        assert_eq!(result, Some(line_id));
        
        // Point far from line
        let result = select_at_point(&doc, Point2D::new(5.0, 100.0), Some(1.0));
        assert_eq!(result, None);
    }
}
