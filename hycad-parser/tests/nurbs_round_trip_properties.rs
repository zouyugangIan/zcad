//! Property-based tests for NURBS round-trip serialization
//!
//! These tests verify that NURBS spline data can be exported to DXF
//! and parsed back without loss of information.

use hycad_core_types::{Entity, GeometryData, Layer, LineStyle, Point2D};
use hycad_parser::{DxfExporter, DxfParser, FileParser};
use proptest::prelude::*;
use uuid::Uuid;

/// Strategy for generating valid control points
fn control_points_strategy(min: usize, max: usize) -> impl Strategy<Value = Vec<Point2D>> {
    prop::collection::vec(
        (-1000.0f64..1000.0f64, -1000.0f64..1000.0f64)
            .prop_map(|(x, y)| Point2D::new(x, y)),
        min..=max,
    )
}

/// Strategy for generating valid weights (positive values)
fn weights_strategy(count: usize) -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(0.1f64..10.0f64, count..=count)
}

/// Generate a valid clamped knot vector for given control point count and degree
fn generate_clamped_knots(n: usize, degree: usize) -> Vec<f64> {
    let m = n + degree + 1;
    let mut knots = Vec::with_capacity(m);
    
    for i in 0..m {
        if i <= degree {
            knots.push(0.0);
        } else if i >= m - degree - 1 {
            knots.push(1.0);
        } else {
            knots.push((i - degree) as f64 / (m - 2 * degree - 1) as f64);
        }
    }
    
    knots
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50))]

    /// **Feature: gemini-advanced-features, Property 1: NURBS Round-Trip Consistency**
    ///
    /// For any valid NURBS curve parameters (control points, knots, weights, degree),
    /// serializing to DXF format and parsing back SHALL produce identical parameters
    /// within floating-point tolerance.
    ///
    /// **Validates: Requirements 1.1, 1.7**
    #[test]
    fn prop_nurbs_round_trip_non_rational(
        control_points in control_points_strategy(4, 10),
    ) {
        let n = control_points.len();
        let degree = ((n - 1).min(3)) as i32;
        let knots = generate_clamped_knots(n, degree as usize);
        
        // Create a non-rational spline (empty weights)
        let original_entity = Entity::Spline {
            id: Uuid::new_v4(),
            control_points: control_points.clone(),
            degree,
            closed: false,
            knots: knots.clone(),
            weights: vec![],
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.add_layer(Layer::new("0".to_string()));
        geometry.add_entity(original_entity);
        
        // Export to DXF bytes
        let exporter = DxfExporter::new();
        let bytes = exporter.export_bytes(&geometry).expect("Export should succeed");
        
        // Parse back
        let parser = DxfParser::new();
        let parsed = parser.parse_bytes(&bytes).expect("Parse should succeed");
        
        // Verify we got one entity back
        prop_assert_eq!(parsed.entities.len(), 1, "Should have exactly one entity");
        
        // Verify the spline data
        if let Entity::Spline {
            control_points: parsed_points,
            degree: parsed_degree,
            knots: parsed_knots,
            weights: parsed_weights,
            ..
        } = &parsed.entities[0] {
            // Check degree
            prop_assert_eq!(*parsed_degree, degree, "Degree should match");
            
            // Check control points count
            prop_assert_eq!(parsed_points.len(), control_points.len(), 
                "Control point count should match");
            
            // Check control points values
            for (i, (orig, parsed)) in control_points.iter().zip(parsed_points.iter()).enumerate() {
                prop_assert!((orig.x - parsed.x).abs() < 1e-6,
                    "Control point {} x mismatch: {} vs {}", i, orig.x, parsed.x);
                prop_assert!((orig.y - parsed.y).abs() < 1e-6,
                    "Control point {} y mismatch: {} vs {}", i, orig.y, parsed.y);
            }
            
            // Check knots
            prop_assert_eq!(parsed_knots.len(), knots.len(), "Knot count should match");
            for (i, (orig, parsed)) in knots.iter().zip(parsed_knots.iter()).enumerate() {
                prop_assert!((orig - parsed).abs() < 1e-6,
                    "Knot {} mismatch: {} vs {}", i, orig, parsed);
            }
            
            // Non-rational spline should have empty weights
            prop_assert!(parsed_weights.is_empty(), 
                "Non-rational spline should have empty weights");
        } else {
            prop_assert!(false, "Parsed entity should be a Spline");
        }
    }

    /// **Feature: gemini-advanced-features, Property 1: NURBS Round-Trip Consistency (Rational)**
    ///
    /// For any valid rational NURBS curve (with weights), serializing to DXF format
    /// and parsing back SHALL preserve all parameters including weights.
    ///
    /// **Validates: Requirements 1.1, 1.6, 1.7**
    #[test]
    fn prop_nurbs_round_trip_rational(
        control_points in control_points_strategy(4, 8),
    ) {
        let n = control_points.len();
        let degree = ((n - 1).min(3)) as i32;
        let knots = generate_clamped_knots(n, degree as usize);
        
        // Generate weights for rational B-spline
        let weights: Vec<f64> = (0..n).map(|i| 1.0 + (i as f64 * 0.1)).collect();
        
        // Create a rational spline (NURBS)
        let original_entity = Entity::Spline {
            id: Uuid::new_v4(),
            control_points: control_points.clone(),
            degree,
            closed: false,
            knots: knots.clone(),
            weights: weights.clone(),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.add_layer(Layer::new("0".to_string()));
        geometry.add_entity(original_entity);
        
        // Export to DXF bytes
        let exporter = DxfExporter::new();
        let bytes = exporter.export_bytes(&geometry).expect("Export should succeed");
        
        // Parse back
        let parser = DxfParser::new();
        let parsed = parser.parse_bytes(&bytes).expect("Parse should succeed");
        
        // Verify we got one entity back
        prop_assert_eq!(parsed.entities.len(), 1, "Should have exactly one entity");
        
        // Verify the spline data
        if let Entity::Spline {
            control_points: parsed_points,
            degree: parsed_degree,
            knots: parsed_knots,
            weights: parsed_weights,
            ..
        } = &parsed.entities[0] {
            // Check degree
            prop_assert_eq!(*parsed_degree, degree, "Degree should match");
            
            // Check control points
            prop_assert_eq!(parsed_points.len(), control_points.len(), 
                "Control point count should match");
            
            for (i, (orig, parsed)) in control_points.iter().zip(parsed_points.iter()).enumerate() {
                prop_assert!((orig.x - parsed.x).abs() < 1e-6,
                    "Control point {} x mismatch", i);
                prop_assert!((orig.y - parsed.y).abs() < 1e-6,
                    "Control point {} y mismatch", i);
            }
            
            // Check knots
            prop_assert_eq!(parsed_knots.len(), knots.len(), "Knot count should match");
            
            // Check weights for rational B-spline
            prop_assert_eq!(parsed_weights.len(), weights.len(), 
                "Weight count should match: expected {}, got {}", weights.len(), parsed_weights.len());
            
            for (i, (orig, parsed)) in weights.iter().zip(parsed_weights.iter()).enumerate() {
                prop_assert!((orig - parsed).abs() < 1e-6,
                    "Weight {} mismatch: {} vs {}", i, orig, parsed);
            }
        } else {
            prop_assert!(false, "Parsed entity should be a Spline");
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    /// Test round-trip for a simple quadratic spline
    #[test]
    fn test_simple_spline_round_trip() {
        let control_points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
        ];
        let degree = 2;
        let knots = generate_clamped_knots(3, 2);
        
        let original = Entity::Spline {
            id: Uuid::new_v4(),
            control_points: control_points.clone(),
            degree,
            closed: false,
            knots: knots.clone(),
            weights: vec![],
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        let mut geometry = GeometryData::new();
        geometry.add_layer(Layer::new("0".to_string()));
        geometry.add_entity(original);
        
        let exporter = DxfExporter::new();
        let bytes = exporter.export_bytes(&geometry).unwrap();
        
        let parser = DxfParser::new();
        let parsed = parser.parse_bytes(&bytes).unwrap();
        
        assert_eq!(parsed.entities.len(), 1);
        
        if let Entity::Spline { control_points: cp, degree: d, .. } = &parsed.entities[0] {
            assert_eq!(*d, degree);
            assert_eq!(cp.len(), control_points.len());
        } else {
            panic!("Expected Spline entity");
        }
    }

    /// Test round-trip for a rational B-spline circle
    #[test]
    fn test_rational_circle_round_trip() {
        let r = 1.0;
        let w = std::f64::consts::FRAC_1_SQRT_2;
        
        let control_points = vec![
            Point2D::new(r, 0.0),
            Point2D::new(r, r),
            Point2D::new(0.0, r),
            Point2D::new(-r, r),
            Point2D::new(-r, 0.0),
            Point2D::new(-r, -r),
            Point2D::new(0.0, -r),
            Point2D::new(r, -r),
            Point2D::new(r, 0.0),
        ];
        
        let weights = vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0];
        let knots = vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0];
        
        let original = Entity::Spline {
            id: Uuid::new_v4(),
            control_points: control_points.clone(),
            degree: 2,
            closed: false,
            knots: knots.clone(),
            weights: weights.clone(),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        let mut geometry = GeometryData::new();
        geometry.add_layer(Layer::new("0".to_string()));
        geometry.add_entity(original);
        
        let exporter = DxfExporter::new();
        let bytes = exporter.export_bytes(&geometry).unwrap();
        
        let parser = DxfParser::new();
        let parsed = parser.parse_bytes(&bytes).unwrap();
        
        assert_eq!(parsed.entities.len(), 1);
        
        if let Entity::Spline { 
            control_points: cp, 
            weights: w, 
            knots: k,
            .. 
        } = &parsed.entities[0] {
            assert_eq!(cp.len(), control_points.len());
            assert_eq!(w.len(), weights.len());
            assert_eq!(k.len(), knots.len());
            
            // Verify weights are preserved
            for (i, (orig, parsed)) in weights.iter().zip(w.iter()).enumerate() {
                assert!((orig - parsed).abs() < 1e-6, 
                    "Weight {} mismatch: {} vs {}", i, orig, parsed);
            }
        } else {
            panic!("Expected Spline entity");
        }
    }
}
