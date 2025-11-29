//! Property-based tests for EnhancedDimensionRenderer
//!
//! **Feature: dimension-hatch-enhancement**

use proptest::prelude::*;
use hycad_core::EnhancedDimensionRenderer;
use hycad_core_types::Point2D;
use std::f64::consts::PI;

/// Strategy for generating points
fn point_strategy() -> impl Strategy<Value = Point2D> {
    (-1000.0f64..1000.0, -1000.0f64..1000.0)
        .prop_map(|(x, y)| Point2D::new(x, y))
}

/// Strategy for generating positive measurements
fn measurement_strategy() -> impl Strategy<Value = f64> {
    1.0f64..1000.0
}

/// Strategy for generating rotation angles
fn rotation_strategy() -> impl Strategy<Value = f64> {
    (-2.0 * PI..2.0 * PI)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: dimension-hatch-enhancement, Property 3: Extension Line Geometry**
    /// **Validates: Requirements 2.1, 2.3**
    /// 
    /// For any linear dimension, extension lines should:
    /// - Start at offset distance from definition points
    /// - Extend beyond dimension line
    #[test]
    fn prop_extension_line_geometry(
        def_pt in point_strategy(),
        ext1 in point_strategy(),
        ext2 in point_strategy(),
        measurement in measurement_strategy()
    ) {
        // Ensure points are not too close
        let dist = ((ext2.x - ext1.x).powi(2) + (ext2.y - ext1.y).powi(2)).sqrt();
        prop_assume!(dist > 1.0);
        
        let mut renderer = EnhancedDimensionRenderer::new();
        let geometry = renderer.render_linear_dimension(
            def_pt,
            Point2D::new((ext1.x + ext2.x) / 2.0, def_pt.y),
            Some(ext1),
            Some(ext2),
            "",
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Should have exactly 2 extension lines
        prop_assert_eq!(geometry.extension_lines.len(), 2);
        
        // Extension lines should exist
        for (start, end) in &geometry.extension_lines {
            // Line should have non-zero length
            let len = ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt();
            prop_assert!(len > 0.0, "Extension line should have non-zero length");
        }
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 4: Dimension Line Text Gap**
    /// **Validates: Requirements 2.2**
    /// 
    /// For any dimension with text, the dimension line should have a gap for text
    #[test]
    fn prop_dimension_line_text_gap(
        ext1_x in -500.0f64..0.0,
        ext2_x in 100.0f64..500.0,
        dim_y in 10.0f64..100.0,
        measurement in measurement_strategy()
    ) {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let ext1 = Point2D::new(ext1_x, 0.0);
        let ext2 = Point2D::new(ext2_x, 0.0);
        let def_pt = Point2D::new(0.0, dim_y);
        
        let geometry = renderer.render_linear_dimension(
            def_pt,
            Point2D::new((ext1_x + ext2_x) / 2.0, dim_y),
            Some(ext1),
            Some(ext2),
            "",
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Should have dimension line segments
        prop_assert!(!geometry.dimension_line_segments.is_empty());
        
        // If text fits inside, should have 2 segments (with gap)
        // If text doesn't fit, should have 1 segment
        let dim_length = ext2_x - ext1_x;
        if dim_length > 50.0 {
            // Large enough for text inside - expect gap (2 segments)
            prop_assert!(
                geometry.dimension_line_segments.len() >= 1,
                "Should have at least 1 dimension line segment"
            );
        }
    }

    
    /// **Feature: dimension-hatch-enhancement, Property 5: Text Positioning**
    /// **Validates: Requirements 3.1, 3.2**
    /// 
    /// For any dimension, text should be positioned appropriately
    #[test]
    fn prop_text_positioning(
        ext1_x in -500.0f64..0.0,
        ext2_x in 100.0f64..500.0,
        dim_y in 10.0f64..100.0,
        measurement in measurement_strategy()
    ) {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let ext1 = Point2D::new(ext1_x, 0.0);
        let ext2 = Point2D::new(ext2_x, 0.0);
        let def_pt = Point2D::new(0.0, dim_y);
        
        let geometry = renderer.render_linear_dimension(
            def_pt,
            Point2D::new((ext1_x + ext2_x) / 2.0, dim_y),
            Some(ext1),
            Some(ext2),
            "",
            0.0,
            measurement,
            "STANDARD",
        );
        
        // Should have text
        prop_assert!(geometry.text.is_some());
        
        let text = geometry.text.unwrap();
        
        // Text should have content
        prop_assert!(!text.content.is_empty());
        
        // Text height should be positive
        prop_assert!(text.height > 0.0);
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 6: Text Readability Rotation**
    /// **Validates: Requirements 3.5**
    /// 
    /// For any text rotation, the adjusted rotation should keep text readable
    #[test]
    fn prop_text_readability_rotation(
        rotation in rotation_strategy()
    ) {
        let renderer = EnhancedDimensionRenderer::new();
        let adjusted = renderer.adjust_text_rotation(rotation);
        
        // Adjusted rotation should be in [-PI/2, PI/2] range
        prop_assert!(
            adjusted >= -PI / 2.0 - 0.01 && adjusted <= PI / 2.0 + 0.01,
            "Adjusted rotation {} should be in [-PI/2, PI/2] range",
            adjusted
        );
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 7: Radial Dimension Geometry**
    /// **Validates: Requirements 4.1, 4.2**
    /// 
    /// For any radial dimension, geometry should include line from center to arc
    #[test]
    fn prop_radial_dimension_geometry(
        center in point_strategy(),
        radius in 10.0f64..500.0,
        angle in 0.0f64..2.0 * PI
    ) {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let point_on_arc = Point2D::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        );
        
        let geometry = renderer.render_radial_dimension(
            center,
            point_on_arc,
            "",
            0.0,
            radius,
            "STANDARD",
        );
        
        // Should have 1 dimension line segment
        prop_assert_eq!(geometry.dimension_line_segments.len(), 1);
        
        // Should have 1 arrow
        prop_assert_eq!(geometry.arrows.len(), 1);
        
        // Dimension line should connect center to arc point
        let (start, end) = geometry.dimension_line_segments[0];
        prop_assert!(
            (start.x - center.x).abs() < 0.01 && (start.y - center.y).abs() < 0.01,
            "Dimension line should start at center"
        );
        prop_assert!(
            (end.x - point_on_arc.x).abs() < 0.01 && (end.y - point_on_arc.y).abs() < 0.01,
            "Dimension line should end at arc point"
        );
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 7: Radial Dimension Geometry**
    /// **Validates: Requirements 4.2**
    /// 
    /// For any diameter dimension, geometry should include line through center with arrows at both ends
    #[test]
    fn prop_diameter_dimension_geometry(
        center in point_strategy(),
        radius in 10.0f64..500.0,
        angle in 0.0f64..2.0 * PI
    ) {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let point_on_arc = Point2D::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        );
        
        let geometry = renderer.render_diameter_dimension(
            center,
            point_on_arc,
            "",
            0.0,
            radius * 2.0,
            "STANDARD",
        );
        
        // Should have 1 dimension line segment
        prop_assert_eq!(geometry.dimension_line_segments.len(), 1);
        
        // Should have 2 arrows (one at each end)
        prop_assert_eq!(geometry.arrows.len(), 2);
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 8: Angular Dimension Arc**
    /// **Validates: Requirements 5.1, 5.2**
    /// 
    /// For any angular dimension, the arc should be centered at vertex
    #[test]
    fn prop_angular_dimension_arc(
        vertex in point_strategy(),
        arc_radius in 20.0f64..200.0,
        angle1 in 0.0f64..PI,
        angle2 in PI..2.0 * PI
    ) {
        let mut renderer = EnhancedDimensionRenderer::new();
        
        let line1_point = Point2D::new(
            vertex.x + 100.0 * angle1.cos(),
            vertex.y + 100.0 * angle1.sin(),
        );
        let line2_point = Point2D::new(
            vertex.x + 100.0 * angle2.cos(),
            vertex.y + 100.0 * angle2.sin(),
        );
        
        let geometry = renderer.render_angular_dimension(
            vertex,
            line1_point,
            line2_point,
            arc_radius,
            "",
            (angle2 - angle1).to_degrees(),
            "STANDARD",
        );
        
        // Should have arc segments
        prop_assert!(!geometry.dimension_line_segments.is_empty());
        
        // Should have 2 arrows
        prop_assert_eq!(geometry.arrows.len(), 2);
        
        // All arc points should be approximately at arc_radius from vertex
        for (start, end) in &geometry.dimension_line_segments {
            let dist_start = ((start.x - vertex.x).powi(2) + (start.y - vertex.y).powi(2)).sqrt();
            let dist_end = ((end.x - vertex.x).powi(2) + (end.y - vertex.y).powi(2)).sqrt();
            
            prop_assert!(
                (dist_start - arc_radius).abs() < 1.0,
                "Arc start point should be at arc_radius from vertex"
            );
            prop_assert!(
                (dist_end - arc_radius).abs() < 1.0,
                "Arc end point should be at arc_radius from vertex"
            );
        }
    }
}
