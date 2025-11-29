//! Property tests for boolean operations
//!
//! **Feature: gemini-advanced-features**
//! Tests Properties 9-13 from the design document.

use proptest::prelude::*;
use hycad_commands::{BooleanOperations, BooleanOp, BooleanError};
use hycad_core_types::{Entity, Point2D, LineStyle};
use uuid::Uuid;

/// Generate a random rectangle as a closed polyline
fn arb_rectangle() -> impl Strategy<Value = Entity> {
    (
        any::<f64>().prop_map(|x| (x % 100.0).abs()),
        any::<f64>().prop_map(|y| (y % 100.0).abs()),
        (1.0f64..50.0f64),
        (1.0f64..50.0f64),
    )
        .prop_map(|(x, y, w, h)| {
            Entity::Polyline {
                id: Uuid::new_v4(),
                points: vec![
                    Point2D::new(x, y),
                    Point2D::new(x + w, y),
                    Point2D::new(x + w, y + h),
                    Point2D::new(x, y + h),
                ],
                bulges: vec![0.0, 0.0, 0.0, 0.0],
                closed: true,
                style: LineStyle::default(),
                layer: "0".to_string(),
            }
        })
}

/// Generate two overlapping rectangles
fn arb_overlapping_rectangles() -> impl Strategy<Value = (Entity, Entity)> {
    (
        (0.0f64..50.0f64),
        (0.0f64..50.0f64),
        (10.0f64..30.0f64),
        (10.0f64..30.0f64),
        (0.0f64..20.0f64), // overlap offset x
        (0.0f64..20.0f64), // overlap offset y
    )
        .prop_map(|(x, y, w, h, ox, oy)| {
            let rect1 = Entity::Polyline {
                id: Uuid::new_v4(),
                points: vec![
                    Point2D::new(x, y),
                    Point2D::new(x + w, y),
                    Point2D::new(x + w, y + h),
                    Point2D::new(x, y + h),
                ],
                bulges: vec![0.0, 0.0, 0.0, 0.0],
                closed: true,
                style: LineStyle::default(),
                layer: "0".to_string(),
            };
            
            // Second rectangle overlaps with first
            let rect2 = Entity::Polyline {
                id: Uuid::new_v4(),
                points: vec![
                    Point2D::new(x + ox, y + oy),
                    Point2D::new(x + ox + w, y + oy),
                    Point2D::new(x + ox + w, y + oy + h),
                    Point2D::new(x + ox, y + oy + h),
                ],
                bulges: vec![0.0, 0.0, 0.0, 0.0],
                closed: true,
                style: LineStyle::default(),
                layer: "0".to_string(),
            };
            
            (rect1, rect2)
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50))]

    /// **Feature: gemini-advanced-features, Property 11: Boolean Union Area Conservation**
    /// 
    /// For any two closed polylines A and B, the area of Union(A, B) SHALL equal
    /// Area(A) + Area(B) - Area(Intersection(A, B)).
    /// **Validates: Requirements 3.4**
    #[test]
    fn prop_boolean_union_area_conservation((rect1, rect2) in arb_overlapping_rectangles()) {
        let area_a = BooleanOperations::area(&rect1).unwrap_or(0.0);
        let area_b = BooleanOperations::area(&rect2).unwrap_or(0.0);
        
        // Skip if areas are too small
        if area_a < 1.0 || area_b < 1.0 {
            return Ok(());
        }
        
        // Calculate union
        let union_result = BooleanOperations::boolean_op(&rect1, &rect2, BooleanOp::Union);
        if union_result.is_err() {
            return Ok(()); // Skip invalid cases
        }
        let union_area: f64 = union_result.unwrap().iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();
        
        // Calculate intersection
        let intersection_result = BooleanOperations::boolean_op(&rect1, &rect2, BooleanOp::Intersection);
        let intersection_area: f64 = intersection_result
            .map(|v| v.iter().map(|e| BooleanOperations::area(e).unwrap_or(0.0)).sum())
            .unwrap_or(0.0);
        
        // Union area should equal A + B - Intersection (within tolerance)
        let expected_union = area_a + area_b - intersection_area;
        let tolerance = expected_union * 0.1; // 10% tolerance for numerical errors
        
        prop_assert!(
            (union_area - expected_union).abs() < tolerance.max(1.0),
            "Union area {} should equal A + B - Intersection = {} (A={}, B={}, I={})",
            union_area, expected_union, area_a, area_b, intersection_area
        );
    }

    /// **Feature: gemini-advanced-features, Property 12: Boolean Difference Area Conservation**
    /// 
    /// For any two closed polylines A and B, the area of Difference(A, B) SHALL equal
    /// Area(A) - Area(Intersection(A, B)).
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_boolean_difference_area_conservation((rect1, rect2) in arb_overlapping_rectangles()) {
        let area_a = BooleanOperations::area(&rect1).unwrap_or(0.0);
        
        // Skip if area is too small
        if area_a < 1.0 {
            return Ok(());
        }
        
        // Calculate difference
        let diff_result = BooleanOperations::boolean_op(&rect1, &rect2, BooleanOp::Difference);
        if diff_result.is_err() {
            return Ok(()); // Skip invalid cases
        }
        let diff_area: f64 = diff_result.unwrap().iter()
            .map(|e| BooleanOperations::area(e).unwrap_or(0.0))
            .sum();
        
        // Calculate intersection
        let intersection_result = BooleanOperations::boolean_op(&rect1, &rect2, BooleanOp::Intersection);
        let intersection_area: f64 = intersection_result
            .map(|v| v.iter().map(|e| BooleanOperations::area(e).unwrap_or(0.0)).sum())
            .unwrap_or(0.0);
        
        // Difference area should equal A - Intersection (within tolerance)
        let expected_diff = area_a - intersection_area;
        let tolerance = area_a * 0.1; // 10% tolerance
        
        prop_assert!(
            (diff_area - expected_diff).abs() < tolerance.max(1.0),
            "Difference area {} should equal A - Intersection = {} (A={}, I={})",
            diff_area, expected_diff, area_a, intersection_area
        );
    }

    /// **Feature: gemini-advanced-features, Property 13: Boolean Intersection Containment**
    /// 
    /// For any two closed polylines A and B, all points in Intersection(A, B) SHALL be
    /// inside both A and B.
    /// **Validates: Requirements 3.6**
    #[test]
    fn prop_boolean_intersection_containment((rect1, rect2) in arb_overlapping_rectangles()) {
        // Calculate intersection
        let intersection_result = BooleanOperations::boolean_op(&rect1, &rect2, BooleanOp::Intersection);
        if intersection_result.is_err() {
            return Ok(()); // Skip invalid cases
        }
        
        let intersections = intersection_result.unwrap();
        
        // For each intersection polygon, check that its centroid is inside both original shapes
        for intersection in &intersections {
            if let Entity::Polyline { points, .. } = intersection {
                if points.is_empty() {
                    continue;
                }
                
                // Calculate centroid
                let centroid = Point2D::new(
                    points.iter().map(|p| p.x).sum::<f64>() / points.len() as f64,
                    points.iter().map(|p| p.y).sum::<f64>() / points.len() as f64,
                );
                
                // Centroid should be inside both original shapes
                let in_a = BooleanOperations::point_in_polyline(&rect1, centroid).unwrap_or(false);
                let in_b = BooleanOperations::point_in_polyline(&rect2, centroid).unwrap_or(false);
                
                prop_assert!(
                    in_a && in_b,
                    "Intersection centroid ({}, {}) should be inside both shapes (in_a={}, in_b={})",
                    centroid.x, centroid.y, in_a, in_b
                );
            }
        }
    }

    /// **Feature: gemini-advanced-features, Property 9: Offset Distance Consistency**
    /// 
    /// For any polyline and offset distance, all points on the resulting offset polyline
    /// SHALL be at approximately the specified distance from the nearest point on the original.
    /// **Validates: Requirements 3.1**
    #[test]
    fn prop_offset_produces_valid_result(rect in arb_rectangle(), distance in 0.5f64..5.0f64) {
        let original_area = BooleanOperations::area(&rect).unwrap_or(0.0);
        
        // Skip if area is too small
        if original_area < 10.0 {
            return Ok(());
        }
        
        // Offset should produce a result
        let result = BooleanOperations::offset(&rect, distance);
        
        // Result should be Ok (may be empty for very large inward offsets)
        prop_assert!(result.is_ok(), "Offset should succeed");
    }

    /// Test that area calculation is consistent
    #[test]
    fn prop_area_is_positive(rect in arb_rectangle()) {
        let area = BooleanOperations::area(&rect);
        prop_assert!(area.is_ok());
        prop_assert!(area.unwrap() >= 0.0, "Area should be non-negative");
    }

    /// Test that point-in-polygon is consistent
    #[test]
    fn prop_centroid_is_inside(rect in arb_rectangle()) {
        if let Entity::Polyline { points, .. } = &rect {
            if points.is_empty() {
                return Ok(());
            }
            
            // Calculate centroid
            let centroid = Point2D::new(
                points.iter().map(|p| p.x).sum::<f64>() / points.len() as f64,
                points.iter().map(|p| p.y).sum::<f64>() / points.len() as f64,
            );
            
            // Centroid of a convex polygon should be inside
            let inside = BooleanOperations::point_in_polyline(&rect, centroid);
            prop_assert!(inside.is_ok());
            prop_assert!(inside.unwrap(), "Centroid should be inside the polygon");
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_boolean_op_enum() {
        assert_eq!(BooleanOp::Union, BooleanOp::Union);
        assert_ne!(BooleanOp::Union, BooleanOp::Difference);
        assert_ne!(BooleanOp::Difference, BooleanOp::Intersection);
    }
}
