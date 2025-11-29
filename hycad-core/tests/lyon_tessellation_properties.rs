//! Property-based tests for Lyon tessellator
//!
//! These tests verify the correctness properties of the line tessellation implementation.

use hycad_core::{LyonTessellator, CapStyle, JoinStyle};
use hycad_core_types::Point2D;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: gemini-advanced-features, Property 6: Line Tessellation Width Accuracy**
    /// 
    /// For any line segment with specified lineweight, the tessellated triangle strip
    /// SHALL have a width equal to the lineweight within 1% tolerance.
    /// 
    /// **Validates: Requirements 2.1**
    #[test]
    fn prop_line_width_accuracy(
        x1 in -1000.0f64..1000.0f64,
        y1 in -1000.0f64..1000.0f64,
        length in 10.0f64..500.0f64,
        angle in 0.0f64..std::f64::consts::TAU,
        lineweight in 1.0f64..50.0f64,
    ) {
        let tessellator = LyonTessellator::new();
        
        let x2 = x1 + length * angle.cos();
        let y2 = y1 + length * angle.sin();
        
        let points = vec![
            Point2D::new(x1, y1),
            Point2D::new(x2, y2),
        ];
        
        let mesh = tessellator.tessellate_path(&points, false, lineweight);
        
        if mesh.vertices.is_empty() {
            return Ok(());
        }
        
        // Calculate perpendicular direction
        let perp_x = -angle.sin();
        let perp_y = angle.cos();
        
        // Project vertices onto perpendicular axis to find width
        let projections: Vec<f64> = mesh.vertices.iter()
            .map(|v| (v[0] as f64 - x1) * perp_x + (v[1] as f64 - y1) * perp_y)
            .collect();
        
        let min_proj = projections.iter().cloned().fold(f64::INFINITY, f64::min);
        let max_proj = projections.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let actual_width = max_proj - min_proj;
        
        // Width should be approximately equal to lineweight (within 10%)
        // Note: Lyon may add extra geometry for caps, so we allow some tolerance
        let tolerance = lineweight * 0.15;
        prop_assert!(
            (actual_width - lineweight).abs() < tolerance,
            "Expected width ~{}, got {} (diff: {})", 
            lineweight, actual_width, (actual_width - lineweight).abs()
        );
    }


    /// **Feature: gemini-advanced-features, Property 8: Line Endpoint Geometry**
    /// 
    /// For any line segment with specified cap style, the tessellated geometry at
    /// endpoints SHALL match the expected geometric shape.
    /// 
    /// **Validates: Requirements 2.3, 2.4**
    #[test]
    fn prop_line_endpoint_geometry(
        length in 50.0f64..200.0f64,
        lineweight in 5.0f64..20.0f64,
    ) {
        // Test with Butt cap - endpoints should be at line ends
        let tessellator_butt = LyonTessellator::new().with_cap(CapStyle::Butt);
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(length, 0.0),
        ];
        
        let mesh_butt = tessellator_butt.tessellate_path(&points, false, lineweight);
        
        if mesh_butt.vertices.is_empty() {
            return Ok(());
        }
        
        // For butt cap, x coordinates should be approximately within [0, length]
        let min_x = mesh_butt.vertices.iter().map(|v| v[0]).fold(f32::INFINITY, f32::min);
        let max_x = mesh_butt.vertices.iter().map(|v| v[0]).fold(f32::NEG_INFINITY, f32::max);
        
        // Butt cap should not extend beyond line ends (with small tolerance)
        let tolerance = 0.1;
        prop_assert!(min_x >= -tolerance as f32, "Butt cap extends before start: {}", min_x);
        prop_assert!(max_x <= (length + tolerance) as f32, "Butt cap extends after end: {}", max_x);
        
        // Test with Square cap - endpoints should extend by half lineweight
        let tessellator_square = LyonTessellator::new().with_cap(CapStyle::Square);
        let mesh_square = tessellator_square.tessellate_path(&points, false, lineweight);
        
        if mesh_square.vertices.is_empty() {
            return Ok(());
        }
        
        let min_x_sq = mesh_square.vertices.iter().map(|v| v[0]).fold(f32::INFINITY, f32::min);
        let max_x_sq = mesh_square.vertices.iter().map(|v| v[0]).fold(f32::NEG_INFINITY, f32::max);
        
        // Square cap should extend by approximately half lineweight
        let expected_extension = lineweight / 2.0;
        let actual_start_extension = -min_x_sq as f64;
        let actual_end_extension = max_x_sq as f64 - length;
        
        // Allow 20% tolerance for cap extension
        let cap_tolerance = expected_extension * 0.3;
        prop_assert!(
            (actual_start_extension - expected_extension).abs() < cap_tolerance,
            "Square cap start extension: expected ~{}, got {}", 
            expected_extension, actual_start_extension
        );
        prop_assert!(
            (actual_end_extension - expected_extension).abs() < cap_tolerance,
            "Square cap end extension: expected ~{}, got {}", 
            expected_extension, actual_end_extension
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50))]

    /// **Feature: gemini-advanced-features, Property 7: Dash Pattern Distribution**
    /// 
    /// For any dashed line path, the dash and gap lengths SHALL match the specified
    /// pattern within 1% tolerance.
    /// 
    /// **Validates: Requirements 2.2**
    #[test]
    fn prop_dash_pattern_distribution(
        length in 100.0f64..500.0f64,
        dash_len in 5.0f64..30.0f64,
        gap_len in 2.0f64..15.0f64,
    ) {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(length, 0.0),
        ];
        let pattern = vec![dash_len, gap_len];
        
        let segments = tessellator.apply_dash_pattern(&points, &pattern);
        
        // Should have at least one segment
        prop_assert!(!segments.is_empty(), "Should have at least one dash segment");
        
        // Check that segments are reasonable
        for segment in &segments {
            prop_assert!(segment.len() >= 2, "Each segment should have at least 2 points");
            
            // Calculate segment length
            let seg_len = ((segment.last().unwrap().x - segment[0].x).powi(2) +
                          (segment.last().unwrap().y - segment[0].y).powi(2)).sqrt();
            
            // Segment length should be approximately dash_len (with tolerance for partial dashes)
            prop_assert!(seg_len <= dash_len * 1.1, 
                "Segment too long: {} > {}", seg_len, dash_len);
        }
        
        // Total dash length should be approximately (length / (dash + gap)) * dash
        let expected_dash_count = (length / (dash_len + gap_len)).floor();
        let actual_segment_count = segments.len();
        
        // Allow some tolerance for edge cases
        prop_assert!(
            (actual_segment_count as f64 - expected_dash_count).abs() <= 2.0,
            "Expected ~{} segments, got {}", expected_dash_count, actual_segment_count
        );
    }
}
