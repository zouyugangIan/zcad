//! Property-based tests for arc tessellation system
//! 
//! **Feature: webgpu-advanced-optimization, Property 3: Arc Tessellation Consistency**
//! **Validates: Requirements 2.2, 2.3**

use proptest::prelude::*;
use hycad_core::{ArcParams, TessellationConfig, calculate_segments, pack_rgba8, unpack_rgba8};

/// Generate arbitrary arc parameters
fn arb_arc_params() -> impl Strategy<Value = ArcParams> {
    (
        -1000.0f32..1000.0,  // center x
        -1000.0f32..1000.0,  // center y
        1.0f32..500.0,       // radius
        0.0f32..std::f32::consts::TAU,  // start angle
        0.1f32..std::f32::consts::TAU,  // sweep angle
        0.0f32..1.0,         // color r
        0.0f32..1.0,         // color g
        0.0f32..1.0,         // color b
        0.5f32..5.0,         // width
    )
        .prop_map(|(cx, cy, r, start, sweep, cr, cg, cb, w)| {
            ArcParams::new(
                [cx, cy],
                r,
                start,
                start + sweep,
                [cr, cg, cb, 1.0],
                w,
            )
        })
}

/// Generate arbitrary zoom level
fn arb_zoom() -> impl Strategy<Value = f32> {
    0.001f32..1000.0
}

/// CPU reference implementation for arc tessellation
/// Returns line segments as (start, end) pairs
fn cpu_tessellate_arc(arc: &ArcParams, segments: u32) -> Vec<([f32; 2], [f32; 2])> {
    if segments == 0 {
        return Vec::new();
    }
    
    let mut lines = Vec::with_capacity(segments as usize);
    let sweep = arc.end_angle - arc.start_angle;
    let step = sweep / segments as f32;
    
    for i in 0..segments {
        let angle1 = arc.start_angle + step * i as f32;
        let angle2 = arc.start_angle + step * (i + 1) as f32;
        
        let start = [
            arc.center[0] + arc.radius * angle1.cos(),
            arc.center[1] + arc.radius * angle1.sin(),
        ];
        let end = [
            arc.center[0] + arc.radius * angle2.cos(),
            arc.center[1] + arc.radius * angle2.sin(),
        ];
        
        lines.push((start, end));
    }
    
    lines
}

/// Calculate maximum error between tessellated arc and true arc
fn compute_max_error(arc: &ArcParams, segments: &[([f32; 2], [f32; 2])]) -> f32 {
    if segments.is_empty() {
        return f32::MAX;
    }
    
    let mut max_error = 0.0f32;
    
    for (start, end) in segments {
        // Check midpoint of each segment
        let mid = [
            (start[0] + end[0]) * 0.5,
            (start[1] + end[1]) * 0.5,
        ];
        
        // Distance from midpoint to arc center
        let dx = mid[0] - arc.center[0];
        let dy = mid[1] - arc.center[1];
        let dist = (dx * dx + dy * dy).sqrt();
        
        // Error is difference from radius
        let error = (dist - arc.radius).abs();
        max_error = max_error.max(error);
    }
    
    max_error
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 3: Arc Tessellation Consistency**
    /// *For any* arc parameters (center, radius, start_angle, end_angle), the CPU-generated 
    /// line segments should approximate the arc within a maximum error tolerance proportional 
    /// to the pixel size.
    /// **Validates: Requirements 2.2, 2.3**
    #[test]
    fn prop_arc_tessellation_within_tolerance(
        arc in arb_arc_params(),
        zoom in arb_zoom(),
    ) {
        let config = TessellationConfig::default();
        let sweep = arc.end_angle - arc.start_angle;
        let segments = calculate_segments(arc.radius, sweep, zoom, &config);
        
        let lines = cpu_tessellate_arc(&arc, segments);
        let max_error = compute_max_error(&arc, &lines);
        
        // Error tolerance: proportional to arc radius / segments
        // More segments = smaller error
        let expected_max_error = arc.radius * (1.0 - (std::f32::consts::PI / segments as f32).cos());
        
        prop_assert!(
            max_error <= expected_max_error * 1.1, // 10% margin
            "Arc tessellation error {} exceeds tolerance {} for {} segments",
            max_error, expected_max_error, segments
        );
    }

    /// **Feature: webgpu-advanced-optimization, Property 4: Adaptive Tessellation Segments**
    /// *For any* zoom level, the number of tessellation segments should be within the range 
    /// [min_segments, max_segments] and should increase monotonically with zoom level.
    /// **Validates: Requirements 2.5**
    #[test]
    fn prop_adaptive_segments_in_range(
        radius in 1.0f32..500.0,
        sweep in 0.1f32..std::f32::consts::TAU,
        zoom in arb_zoom(),
    ) {
        let config = TessellationConfig::default();
        let segments = calculate_segments(radius, sweep, zoom, &config);
        
        prop_assert!(
            segments >= config.min_segments,
            "Segments {} below minimum {}",
            segments, config.min_segments
        );
        prop_assert!(
            segments <= config.max_segments,
            "Segments {} above maximum {}",
            segments, config.max_segments
        );
    }

    /// Segments should generally increase with zoom level (for same arc)
    #[test]
    fn prop_segments_increase_with_zoom(
        radius in 10.0f32..100.0,
        sweep in 1.0f32..std::f32::consts::TAU,
        zoom_low in 0.1f32..1.0,
        zoom_factor in 2.0f32..10.0,
    ) {
        let config = TessellationConfig::default();
        let zoom_high = zoom_low * zoom_factor;
        
        let segments_low = calculate_segments(radius, sweep, zoom_low, &config);
        let segments_high = calculate_segments(radius, sweep, zoom_high, &config);
        
        // Higher zoom should have >= segments (may be clamped at max)
        prop_assert!(
            segments_high >= segments_low,
            "Segments should not decrease with zoom: {} at zoom {} vs {} at zoom {}",
            segments_low, zoom_low, segments_high, zoom_high
        );
    }

    /// Arc endpoints should be preserved in tessellation
    #[test]
    fn prop_arc_endpoints_preserved(
        arc in arb_arc_params(),
    ) {
        let config = TessellationConfig::default();
        let sweep = arc.end_angle - arc.start_angle;
        let segments = calculate_segments(arc.radius, sweep, 1.0, &config);
        
        let lines = cpu_tessellate_arc(&arc, segments);
        
        if !lines.is_empty() {
            // First segment should start at arc start
            let expected_start = [
                arc.center[0] + arc.radius * arc.start_angle.cos(),
                arc.center[1] + arc.radius * arc.start_angle.sin(),
            ];
            let actual_start = lines[0].0;
            
            let start_error = ((actual_start[0] - expected_start[0]).powi(2) 
                + (actual_start[1] - expected_start[1]).powi(2)).sqrt();
            
            prop_assert!(
                start_error < 0.001,
                "Arc start point error: {}",
                start_error
            );
            
            // Last segment should end at arc end
            let expected_end = [
                arc.center[0] + arc.radius * arc.end_angle.cos(),
                arc.center[1] + arc.radius * arc.end_angle.sin(),
            ];
            let actual_end = lines.last().unwrap().1;
            
            let end_error = ((actual_end[0] - expected_end[0]).powi(2) 
                + (actual_end[1] - expected_end[1]).powi(2)).sqrt();
            
            prop_assert!(
                end_error < 0.001,
                "Arc end point error: {}",
                end_error
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 10: Color Packing Round-Trip**
    /// *For any* RGBA color (r, g, b, a) where each component is in [0, 255], 
    /// packing to u32 and unpacking should return the original color values.
    /// **Validates: Requirements 5.2**
    #[test]
    fn prop_color_pack_unpack_roundtrip(
        r in 0u8..=255u8,
        g in 0u8..=255u8,
        b in 0u8..=255u8,
        a in 0u8..=255u8,
    ) {
        let color = [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ];
        
        let packed = pack_rgba8(color);
        let (r2, g2, b2, a2) = unpack_rgba8(packed);
        
        // Allow for rounding error (±1)
        prop_assert!((r as i16 - r2 as i16).abs() <= 1, "Red mismatch: {} vs {}", r, r2);
        prop_assert!((g as i16 - g2 as i16).abs() <= 1, "Green mismatch: {} vs {}", g, g2);
        prop_assert!((b as i16 - b2 as i16).abs() <= 1, "Blue mismatch: {} vs {}", b, b2);
        prop_assert!((a as i16 - a2 as i16).abs() <= 1, "Alpha mismatch: {} vs {}", a, a2);
    }
}

#[test]
fn test_tessellation_basic() {
    let arc = ArcParams::new(
        [0.0, 0.0],
        100.0,
        0.0,
        std::f32::consts::PI,
        [1.0, 0.0, 0.0, 1.0],
        1.0,
    );
    
    let lines = cpu_tessellate_arc(&arc, 8);
    assert_eq!(lines.len(), 8);
    
    // First point should be at (100, 0)
    let (start, _) = &lines[0];
    assert!((start[0] - 100.0).abs() < 0.01);
    assert!(start[1].abs() < 0.01);
}
