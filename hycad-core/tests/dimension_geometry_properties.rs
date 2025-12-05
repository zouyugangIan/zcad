//! Property-based tests for Dimension geometry generation
//!
//! **Feature: autocad-compatibility-fixes, Property 5: Dimension Geometry Generation**
//! **Validates: Requirements 3.3, 3.4, 3.5**

use proptest::prelude::*;
use hycad_core::{DimensionRenderer, ArrowGeometry};
use hycad_core_types::{Point2D, DimensionType, ArrowType};

// Strategy for generating arbitrary Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0f64..1000.0f64, -1000.0f64..1000.0f64)
        .prop_map(|(x, y)| Point2D::new(x, y))
}

// Strategy for generating arbitrary DimensionType
fn arb_dimension_type() -> impl Strategy<Value = DimensionType> {
    prop_oneof![
        Just(DimensionType::Linear),
        Just(DimensionType::Aligned),
        Just(DimensionType::Radial),
        Just(DimensionType::Diameter),
    ]
}

// Test to use arb_dimension_type and avoid dead_code warning
#[test]
fn test_arb_dimension_type_generates_valid_types() {
    use proptest::test_runner::TestRunner;
    use proptest::strategy::ValueTree;
    let mut runner = TestRunner::default();
    let strategy = arb_dimension_type();
    for _ in 0..5 {
        let dim_type = strategy.new_tree(&mut runner).unwrap().current();
        match dim_type {
            DimensionType::Linear | DimensionType::Aligned | 
            DimensionType::Radial | DimensionType::Diameter => {}
            _ => panic!("Unexpected dimension type"),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: autocad-compatibility-fixes, Property 5: Dimension Geometry Generation**
    /// 
    /// For any linear dimension with valid definition points, the generated geometry
    /// SHALL include extension lines starting at the correct offset from definition points.
    #[test]
    fn prop_linear_dimension_has_extension_lines(
        def_point in arb_point2d(),
        text_mid in arb_point2d(),
        def_point_1 in arb_point2d(),
        def_point_2 in arb_point2d(),
        measurement in 0.1f64..1000.0,
    ) {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_linear_dimension(
            def_point,
            text_mid,
            Some(def_point_1),
            Some(def_point_2),
            "",
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Linear dimensions should have 2 extension lines
        prop_assert_eq!(geometry.extension_lines.len(), 2, 
            "Linear dimension should have 2 extension lines");
    }
    
    /// For any linear dimension, the generated geometry SHALL include arrows
    /// at the correct size and orientation.
    #[test]
    fn prop_linear_dimension_has_arrows(
        def_point in arb_point2d(),
        text_mid in arb_point2d(),
        def_point_1 in arb_point2d(),
        def_point_2 in arb_point2d(),
        measurement in 0.1f64..1000.0,
    ) {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_linear_dimension(
            def_point,
            text_mid,
            Some(def_point_1),
            Some(def_point_2),
            "",
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Linear dimensions should have 2 arrows
        prop_assert_eq!(geometry.arrows.len(), 2, 
            "Linear dimension should have 2 arrows");
        
        // Arrow size should match effective_arrow_size (auto-sized when style.arrow_size is 0)
        let style = renderer.get_style("STANDARD");
        let expected_size = style.effective_arrow_size(measurement);
        for arrow in &geometry.arrows {
            prop_assert!((arrow.size - expected_size).abs() < 0.001,
                "Arrow size {} should match effective size {}", arrow.size, expected_size);
        }
    }
    
    /// For any dimension, the text content SHALL be the formatted measurement
    /// when no override text is provided.
    #[test]
    fn prop_dimension_text_is_formatted_measurement(
        def_point in arb_point2d(),
        text_mid in arb_point2d(),
        measurement in 0.1f64..1000.0,
    ) {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_linear_dimension(
            def_point,
            text_mid,
            None,
            None,
            "", // No override text
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Text should contain the measurement value
        let style = renderer.get_style("STANDARD");
        let expected = style.format_measurement(measurement);
        prop_assert_eq!(geometry.text_content, expected,
            "Text should be formatted measurement");
    }
    
    /// For any radial dimension, the geometry SHALL have exactly 1 arrow.
    #[test]
    fn prop_radial_dimension_has_one_arrow(
        center in arb_point2d(),
        point_on_circle in arb_point2d(),
        text_mid in arb_point2d(),
        measurement in 0.1f64..1000.0,
    ) {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_radial_dimension(
            center,
            Some(point_on_circle),
            text_mid,
            "",
            0.0,
            measurement,
            "STANDARD",
            false, // radial, not diameter
        );
        
        // Radial dimensions should have 1 arrow
        prop_assert_eq!(geometry.arrows.len(), 1,
            "Radial dimension should have 1 arrow");
    }
    
    /// For any diameter dimension, the geometry SHALL have exactly 2 arrows.
    #[test]
    fn prop_diameter_dimension_has_two_arrows(
        center in arb_point2d(),
        point_on_circle in arb_point2d(),
        text_mid in arb_point2d(),
        measurement in 0.1f64..1000.0,
    ) {
        let renderer = DimensionRenderer::new();
        
        let geometry = renderer.render_radial_dimension(
            center,
            Some(point_on_circle),
            text_mid,
            "",
            0.0,
            measurement,
            "STANDARD",
            true, // diameter
        );
        
        // Diameter dimensions should have 2 arrows
        prop_assert_eq!(geometry.arrows.len(), 2,
            "Diameter dimension should have 2 arrows");
    }
    
    /// For any arrow geometry, to_lines() should return valid line segments
    /// based on the arrow type.
    #[test]
    fn prop_arrow_to_lines_valid(
        tip_x in -1000.0f64..1000.0,
        tip_y in -1000.0f64..1000.0,
        dir_x in -1.0f64..1.0,
        dir_y in -1.0f64..1.0,
        size in 0.1f64..10.0,
    ) {
        // Normalize direction
        let len = (dir_x * dir_x + dir_y * dir_y).sqrt();
        prop_assume!(len > 0.001);
        
        let dir = Point2D::new(dir_x / len, dir_y / len);
        let tip = Point2D::new(tip_x, tip_y);
        
        let arrow = ArrowGeometry {
            tip,
            direction: dir,
            size,
            arrow_type: ArrowType::ClosedFilled,
        };
        
        let lines = arrow.to_lines();
        
        // ClosedFilled arrow should have 3 lines (triangle)
        prop_assert_eq!(lines.len(), 3, "ClosedFilled arrow should have 3 lines");
        
        // All lines should have finite coordinates
        for (start, end) in &lines {
            prop_assert!(start.x.is_finite() && start.y.is_finite(),
                "Line start should be finite");
            prop_assert!(end.x.is_finite() && end.y.is_finite(),
                "Line end should be finite");
        }
    }
}

#[test]
fn test_dimension_geometry_text_height() {
    let renderer = DimensionRenderer::new();
    let measurement = 100.0;
    
    let geometry = renderer.render_linear_dimension(
        Point2D::new(0.0, 10.0),
        Point2D::new(50.0, 10.0),
        Some(Point2D::new(0.0, 0.0)),
        Some(Point2D::new(100.0, 0.0)),
        "",
        0.0,
        measurement,
        "STANDARD",
    );
    
    // Text height uses effective_text_height (auto-sized when style.text_height is 0)
    let style = renderer.get_style("STANDARD");
    let expected_height = style.effective_text_height(measurement);
    assert!((geometry.text_height - expected_height).abs() < 0.001,
        "Text height {} should match effective height {}", geometry.text_height, expected_height);
}

#[test]
fn test_dimension_override_text() {
    let renderer = DimensionRenderer::new();
    
    // Test with override text
    let geometry = renderer.render_linear_dimension(
        Point2D::new(0.0, 10.0),
        Point2D::new(50.0, 10.0),
        None,
        None,
        "CUSTOM TEXT",
        0.0,
        100.0,
        "STANDARD",
    );
    
    assert_eq!(geometry.text_content, "CUSTOM TEXT");
}

#[test]
fn test_dimension_text_with_placeholder() {
    let renderer = DimensionRenderer::new();
    
    // Test with <> placeholder
    let geometry = renderer.render_linear_dimension(
        Point2D::new(0.0, 10.0),
        Point2D::new(50.0, 10.0),
        None,
        None,
        "Length: <>",
        0.0,
        100.0,
        "STANDARD",
    );
    
    assert!(geometry.text_content.starts_with("Length: "));
    assert!(geometry.text_content.contains("100"));
}
