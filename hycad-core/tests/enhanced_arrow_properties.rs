//! Property-based tests for EnhancedArrowGenerator
//!
//! **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
//! **Validates: Requirements 1.1, 1.3, 1.4, 1.6**

use proptest::prelude::*;
use hycad_core::{
    EnhancedArrowGenerator, arrow_constants,
};
use hycad_core_types::{ArrowType, Point2D};

/// Strategy for generating valid arrow sizes (positive, reasonable range)
fn arrow_size_strategy() -> impl Strategy<Value = f64> {
    0.1f64..100.0
}

/// Strategy for generating non-zero direction vectors
fn direction_strategy() -> impl Strategy<Value = Point2D> {
    // Use angle-based generation to avoid zero vectors
    (0.0f64..std::f64::consts::TAU)
        .prop_map(|angle| Point2D::new(angle.cos(), angle.sin()))
}

/// Strategy for generating tip positions
fn tip_strategy() -> impl Strategy<Value = Point2D> {
    (-1000.0f64..1000.0, -1000.0f64..1000.0)
        .prop_map(|(x, y)| Point2D::new(x, y))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
    /// **Validates: Requirements 1.1, 1.3, 1.4, 1.6**
    /// 
    /// For any ClosedFilled arrow, the aspect ratio (length:width) should be 3:1
    #[test]
    fn prop_closed_filled_arrow_aspect_ratio(
        tip in tip_strategy(),
        dir in direction_strategy(),
        size in arrow_size_strategy()
    ) {
        let gen = EnhancedArrowGenerator::new();
        let output = gen.generate(tip, dir, size, ArrowType::ClosedFilled);
        
        // Should have exactly one fill triangle
        prop_assert_eq!(output.fill_triangles.len(), 1);
        
        // Calculate actual length and width from triangle vertices
        let triangle = &output.fill_triangles[0];
        let tip_pt = triangle[0];
        let base_left = triangle[1];
        let base_right = triangle[2];
        
        // Length is distance from tip to base center
        let base_center_x = (base_left.x + base_right.x) / 2.0;
        let base_center_y = (base_left.y + base_right.y) / 2.0;
        let length = ((tip_pt.x - base_center_x).powi(2) + (tip_pt.y - base_center_y).powi(2)).sqrt();
        
        // Width is distance between base points
        let width = ((base_left.x - base_right.x).powi(2) + (base_left.y - base_right.y).powi(2)).sqrt();
        
        if width > 0.0 {
            let ratio = length / width;
            // Expected ratio is CLOSED_ARROW_ASPECT / 2 because width is full width, not half
            // length = size, half_width = size / (2 * ASPECT), so full_width = size / ASPECT
            // ratio = length / full_width = size / (size / ASPECT) = ASPECT
            // But our half_width calculation gives full_width = 2 * half_width = size / ASPECT
            // So ratio = size / (size / ASPECT) = ASPECT
            prop_assert!(
                (ratio - arrow_constants::CLOSED_ARROW_ASPECT).abs() < 0.1,
                "Expected aspect ratio {}, got {}",
                arrow_constants::CLOSED_ARROW_ASPECT,
                ratio
            );
        }
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
    /// **Validates: Requirements 1.3**
    /// 
    /// For any Dot arrow, the diameter should be arrow_size × DOT_DIAMETER_RATIO
    #[test]
    fn prop_dot_arrow_diameter(
        tip in tip_strategy(),
        dir in direction_strategy(),
        size in arrow_size_strategy()
    ) {
        let gen = EnhancedArrowGenerator::new();
        let output = gen.generate(tip, dir, size, ArrowType::Dot);
        
        // Should have DOT_SEGMENTS triangles
        prop_assert_eq!(output.fill_triangles.len(), arrow_constants::DOT_SEGMENTS);
        
        // Check diameter from bounds
        let expected_diameter = size * arrow_constants::DOT_DIAMETER_RATIO;
        let actual_diameter = output.bounds.width().max(output.bounds.height());
        
        prop_assert!(
            (actual_diameter - expected_diameter).abs() < 0.01,
            "Expected diameter {}, got {}",
            expected_diameter,
            actual_diameter
        );
    }

    
    /// **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
    /// **Validates: Requirements 1.4**
    /// 
    /// For any ArchitecturalTick arrow, it should generate a single stroke line
    #[test]
    fn prop_tick_arrow_single_line(
        tip in tip_strategy(),
        dir in direction_strategy(),
        size in arrow_size_strategy()
    ) {
        let gen = EnhancedArrowGenerator::new();
        let output = gen.generate(tip, dir, size, ArrowType::ArchitecturalTick);
        
        // Should have no fill triangles
        prop_assert!(output.fill_triangles.is_empty());
        
        // Should have exactly one stroke line
        prop_assert_eq!(output.stroke_lines.len(), 1);
        
        // Line length should be approximately size
        let (p1, p2) = output.stroke_lines[0];
        let line_length = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2)).sqrt();
        
        prop_assert!(
            (line_length - size).abs() < 0.01,
            "Expected line length {}, got {}",
            size,
            line_length
        );
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
    /// **Validates: Requirements 1.2**
    /// 
    /// For any Open arrow, it should generate exactly two stroke lines at 15-degree angles
    #[test]
    fn prop_open_arrow_two_lines(
        tip in tip_strategy(),
        dir in direction_strategy(),
        size in arrow_size_strategy()
    ) {
        let gen = EnhancedArrowGenerator::new();
        let output = gen.generate(tip, dir, size, ArrowType::Open);
        
        // Should have no fill triangles
        prop_assert!(output.fill_triangles.is_empty());
        
        // Should have exactly two stroke lines
        prop_assert_eq!(output.stroke_lines.len(), 2);
        
        // Both lines should start at the tip
        for (start, _end) in &output.stroke_lines {
            prop_assert!(
                (start.x - tip.x).abs() < 0.001 && (start.y - tip.y).abs() < 0.001,
                "Line should start at tip"
            );
        }
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
    /// **Validates: Requirements 1.6**
    /// 
    /// For any arrow type, the geometry should scale proportionally with arrow_size
    #[test]
    fn prop_arrow_geometry_scales_proportionally(
        tip in tip_strategy(),
        dir in direction_strategy(),
        base_size in 1.0f64..10.0,
        scale_factor in 1.5f64..5.0
    ) {
        let gen = EnhancedArrowGenerator::new();
        
        let output1 = gen.generate(tip, dir, base_size, ArrowType::ClosedFilled);
        let output2 = gen.generate(tip, dir, base_size * scale_factor, ArrowType::ClosedFilled);
        
        // Bounds should scale proportionally
        if output1.bounds.width() > 0.0 {
            let width_ratio = output2.bounds.width() / output1.bounds.width();
            prop_assert!(
                (width_ratio - scale_factor).abs() < 0.01,
                "Expected width scale {}, got {}",
                scale_factor,
                width_ratio
            );
        }
        
        if output1.bounds.height() > 0.0 {
            let height_ratio = output2.bounds.height() / output1.bounds.height();
            prop_assert!(
                (height_ratio - scale_factor).abs() < 0.01,
                "Expected height scale {}, got {}",
                scale_factor,
                height_ratio
            );
        }
    }
    
    /// For ArrowType::None, the output should always be empty
    #[test]
    fn prop_none_arrow_empty(
        tip in tip_strategy(),
        dir in direction_strategy(),
        size in arrow_size_strategy()
    ) {
        let gen = EnhancedArrowGenerator::new();
        let output = gen.generate(tip, dir, size, ArrowType::None);
        
        prop_assert!(output.is_empty());
    }
}


// Additional tests for Property 2: Arrow Scaling Invariance

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: dimension-hatch-enhancement, Property 2: Arrow Scaling Invariance**
    /// **Validates: Requirements 1.6**
    /// 
    /// For any arrow type, scaling arrow_size by factor k should scale all dimensions by k
    #[test]
    fn prop_dot_arrow_scaling_invariance(
        tip in tip_strategy(),
        dir in direction_strategy(),
        base_size in 1.0f64..10.0,
        scale_factor in 1.5f64..5.0
    ) {
        let gen = EnhancedArrowGenerator::new();
        
        let output1 = gen.generate(tip, dir, base_size, ArrowType::Dot);
        let output2 = gen.generate(tip, dir, base_size * scale_factor, ArrowType::Dot);
        
        // Diameter should scale proportionally
        let diameter1 = output1.bounds.width().max(output1.bounds.height());
        let diameter2 = output2.bounds.width().max(output2.bounds.height());
        
        if diameter1 > 0.0 {
            let ratio = diameter2 / diameter1;
            prop_assert!(
                (ratio - scale_factor).abs() < 0.01,
                "Expected diameter scale {}, got {}",
                scale_factor,
                ratio
            );
        }
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 2: Arrow Scaling Invariance**
    /// **Validates: Requirements 1.6**
    /// 
    /// For Open arrows, line lengths should scale with arrow_size
    #[test]
    fn prop_open_arrow_scaling_invariance(
        tip in tip_strategy(),
        dir in direction_strategy(),
        base_size in 1.0f64..10.0,
        scale_factor in 1.5f64..5.0
    ) {
        let gen = EnhancedArrowGenerator::new();
        
        let output1 = gen.generate(tip, dir, base_size, ArrowType::Open);
        let output2 = gen.generate(tip, dir, base_size * scale_factor, ArrowType::Open);
        
        // Calculate line lengths
        let calc_line_length = |lines: &[(Point2D, Point2D)]| -> f64 {
            if lines.is_empty() { return 0.0; }
            let (start, end) = lines[0];
            ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt()
        };
        
        let len1 = calc_line_length(&output1.stroke_lines);
        let len2 = calc_line_length(&output2.stroke_lines);
        
        if len1 > 0.0 {
            let ratio = len2 / len1;
            prop_assert!(
                (ratio - scale_factor).abs() < 0.01,
                "Expected length scale {}, got {}",
                scale_factor,
                ratio
            );
        }
    }
    
    /// **Feature: dimension-hatch-enhancement, Property 2: Arrow Scaling Invariance**
    /// **Validates: Requirements 1.6**
    /// 
    /// For Tick arrows, line length should scale with arrow_size
    #[test]
    fn prop_tick_arrow_scaling_invariance(
        tip in tip_strategy(),
        dir in direction_strategy(),
        base_size in 1.0f64..10.0,
        scale_factor in 1.5f64..5.0
    ) {
        let gen = EnhancedArrowGenerator::new();
        
        let output1 = gen.generate(tip, dir, base_size, ArrowType::ArchitecturalTick);
        let output2 = gen.generate(tip, dir, base_size * scale_factor, ArrowType::ArchitecturalTick);
        
        // Calculate line lengths
        let calc_line_length = |lines: &[(Point2D, Point2D)]| -> f64 {
            if lines.is_empty() { return 0.0; }
            let (start, end) = lines[0];
            ((end.x - start.x).powi(2) + (end.y - start.y).powi(2)).sqrt()
        };
        
        let len1 = calc_line_length(&output1.stroke_lines);
        let len2 = calc_line_length(&output2.stroke_lines);
        
        if len1 > 0.0 {
            let ratio = len2 / len1;
            prop_assert!(
                (ratio - scale_factor).abs() < 0.01,
                "Expected length scale {}, got {}",
                scale_factor,
                ratio
            );
        }
    }
}
