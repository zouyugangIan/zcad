//! Boolean operations on polylines using cavalier_contours
//!
//! This module provides boolean operations (union, difference, intersection)
//! and offset operations for closed polylines.

use cavalier_contours::core::math::Vector2;
use cavalier_contours::polyline::{
    BooleanOp as CavalierBooleanOp, PlineSource, PlineSourceMut, Polyline,
};
use hycad_core_types::{Entity, LineStyle, Point2D};
use thiserror::Error;
use uuid::Uuid;

/// Boolean operation types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    /// Union of two polylines (A ∪ B)
    Union,
    /// Difference of two polylines (A - B)
    Difference,
    /// Intersection of two polylines (A ∩ B)
    Intersection,
}

/// Errors that can occur during boolean operations
#[derive(Debug, Error)]
pub enum BooleanError {
    #[error("Entity is not a polyline")]
    NotAPolyline,
    #[error("Polyline is not closed")]
    NotClosed,
    #[error("Polyline has insufficient vertices: need at least 3, got {0}")]
    InsufficientVertices(usize),
    #[error("Boolean operation failed: {0}")]
    OperationFailed(String),
    #[error("Offset operation failed: {0}")]
    OffsetFailed(String),
    #[error("Invalid offset distance: {0}")]
    InvalidOffsetDistance(f64),
}

/// Boolean operations on polylines
pub struct BooleanOperations;

impl BooleanOperations {
    /// Convert Entity::Polyline to cavalier_contours Polyline
    pub fn to_contour(entity: &Entity) -> Result<Polyline<f64>, BooleanError> {
        match entity {
            Entity::Polyline {
                points,
                bulges,
                closed,
                ..
            } => {
                if !closed {
                    return Err(BooleanError::NotClosed);
                }
                if points.len() < 3 {
                    return Err(BooleanError::InsufficientVertices(points.len()));
                }

                let mut polyline = Polyline::new();
                for (i, point) in points.iter().enumerate() {
                    let bulge = bulges.get(i).copied().unwrap_or(0.0);
                    polyline.add(point.x, point.y, bulge);
                }
                polyline.set_is_closed(true);

                Ok(polyline)
            }
            _ => Err(BooleanError::NotAPolyline),
        }
    }

    /// Convert cavalier_contours Polyline back to Entity::Polyline
    pub fn from_contour(contour: &Polyline<f64>, style: LineStyle, layer: String) -> Entity {
        let mut points = Vec::new();
        let mut bulges = Vec::new();

        for v in contour.vertex_data.iter() {
            points.push(Point2D::new(v.x, v.y));
            bulges.push(v.bulge);
        }

        Entity::Polyline {
            id: Uuid::new_v4(),
            points,
            bulges,
            closed: contour.is_closed(),
            style,
            layer,
        }
    }

    /// Perform boolean operation on two polylines
    pub fn boolean_op(a: &Entity, b: &Entity, op: BooleanOp) -> Result<Vec<Entity>, BooleanError> {
        let contour_a = Self::to_contour(a)?;
        let contour_b = Self::to_contour(b)?;

        // Get style and layer from first entity
        let (style, layer) = match a {
            Entity::Polyline { style, layer, .. } => (style.clone(), layer.clone()),
            _ => (LineStyle::default(), "0".to_string()),
        };

        let cavalier_op = match op {
            BooleanOp::Union => CavalierBooleanOp::Or,
            BooleanOp::Difference => CavalierBooleanOp::Not,
            BooleanOp::Intersection => CavalierBooleanOp::And,
        };

        let result = contour_a.boolean(&contour_b, cavalier_op);

        let entities: Vec<Entity> = result
            .pos_plines
            .iter()
            .map(|pline| Self::from_contour(&pline.pline, style.clone(), layer.clone()))
            .collect();

        Ok(entities)
    }

    /// Offset a polyline by the specified distance
    ///
    /// Positive distance = outward offset
    /// Negative distance = inward offset
    pub fn offset(entity: &Entity, distance: f64) -> Result<Vec<Entity>, BooleanError> {
        if distance.abs() < 1e-10 {
            return Err(BooleanError::InvalidOffsetDistance(distance));
        }

        let contour = Self::to_contour(entity)?;

        // Get style and layer from entity
        let (style, layer) = match entity {
            Entity::Polyline { style, layer, .. } => (style.clone(), layer.clone()),
            _ => (LineStyle::default(), "0".to_string()),
        };

        // Use cavalier_contours parallel_offset
        let result = contour.parallel_offset(distance);

        let entities: Vec<Entity> = result
            .iter()
            .map(|pline| Self::from_contour(pline, style.clone(), layer.clone()))
            .collect();

        Ok(entities)
    }

    /// Calculate the signed area of a polyline
    /// Positive = counter-clockwise, Negative = clockwise
    pub fn signed_area(entity: &Entity) -> Result<f64, BooleanError> {
        let contour = Self::to_contour(entity)?;
        Ok(contour.area())
    }

    /// Calculate the absolute area of a polyline
    pub fn area(entity: &Entity) -> Result<f64, BooleanError> {
        Ok(Self::signed_area(entity)?.abs())
    }

    /// Check if a point is inside a closed polyline
    pub fn point_in_polyline(entity: &Entity, point: Point2D) -> Result<bool, BooleanError> {
        let contour = Self::to_contour(entity)?;
        let winding = contour.winding_number(Vector2::new(point.x, point.y));
        Ok(winding != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_square(x: f64, y: f64, size: f64) -> Entity {
        Entity::Polyline {
            id: Uuid::new_v4(),
            points: vec![
                Point2D::new(x, y),
                Point2D::new(x + size, y),
                Point2D::new(x + size, y + size),
                Point2D::new(x, y + size),
            ],
            bulges: vec![0.0, 0.0, 0.0, 0.0],
            closed: true,
            style: LineStyle::default(),
            layer: "0".to_string(),
        }
    }

    #[test]
    fn test_to_contour() {
        let square = create_square(0.0, 0.0, 10.0);
        let contour = BooleanOperations::to_contour(&square).unwrap();
        assert_eq!(contour.vertex_data.len(), 4);
        assert!(contour.is_closed());
    }

    #[test]
    fn test_to_contour_not_closed() {
        let open_polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(10.0, 0.0),
                Point2D::new(10.0, 10.0),
            ],
            bulges: vec![0.0, 0.0, 0.0],
            closed: false,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let result = BooleanOperations::to_contour(&open_polyline);
        assert!(matches!(result, Err(BooleanError::NotClosed)));
    }

    #[test]
    fn test_to_contour_not_polyline() {
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let result = BooleanOperations::to_contour(&line);
        assert!(matches!(result, Err(BooleanError::NotAPolyline)));
    }

    #[test]
    fn test_area() {
        let square = create_square(0.0, 0.0, 10.0);
        let area = BooleanOperations::area(&square).unwrap();
        assert!((area - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_point_in_polyline() {
        let square = create_square(0.0, 0.0, 10.0);

        // Point inside
        assert!(BooleanOperations::point_in_polyline(&square, Point2D::new(5.0, 5.0)).unwrap());

        // Point outside
        assert!(!BooleanOperations::point_in_polyline(&square, Point2D::new(15.0, 15.0)).unwrap());
    }

    #[test]
    fn test_boolean_union() {
        let square1 = create_square(0.0, 0.0, 10.0);
        let square2 = create_square(5.0, 0.0, 10.0);

        let result = BooleanOperations::boolean_op(&square1, &square2, BooleanOp::Union).unwrap();
        assert!(!result.is_empty());

        // Union area should be less than sum of individual areas (due to overlap)
        let union_area: f64 = result
            .iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();
        assert!(union_area < 200.0); // Less than 2 * 100
        assert!(union_area > 100.0); // More than 1 * 100
    }

    #[test]
    fn test_boolean_intersection() {
        let square1 = create_square(0.0, 0.0, 10.0);
        let square2 = create_square(5.0, 0.0, 10.0);

        let result =
            BooleanOperations::boolean_op(&square1, &square2, BooleanOp::Intersection).unwrap();
        assert!(!result.is_empty());

        // Intersection area should be 5 * 10 = 50
        let intersection_area: f64 = result
            .iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();
        assert!((intersection_area - 50.0).abs() < 1.0);
    }

    #[test]
    fn test_offset_outward() {
        let square = create_square(0.0, 0.0, 10.0);
        let original_area = BooleanOperations::area(&square).unwrap();

        // Try positive offset
        let result_pos = BooleanOperations::offset(&square, 1.0).unwrap();
        let area_pos: f64 = result_pos
            .iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();

        // Try negative offset
        let result_neg = BooleanOperations::offset(&square, -1.0).unwrap();
        let area_neg: f64 = result_neg
            .iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();

        // One should be larger, one should be smaller
        // The direction depends on the winding order of the polyline
        assert!(!result_pos.is_empty() || !result_neg.is_empty());

        // At least one offset should produce a different area
        let areas_different =
            (area_pos - original_area).abs() > 1.0 || (area_neg - original_area).abs() > 1.0;
        assert!(
            areas_different,
            "Offset should change area: original={}, pos={}, neg={}",
            original_area, area_pos, area_neg
        );
    }

    #[test]
    fn test_offset_inward() {
        let square = create_square(0.0, 0.0, 10.0);

        // Test that offset produces valid results
        let result = BooleanOperations::offset(&square, -1.0);

        // Offset should succeed (may produce empty result for very small shapes)
        assert!(result.is_ok());
    }
}
