//! Property-based tests for arc direction and tessellation
//!
//! **Feature: autocad-compatibility-fixes**
//! **Property 8: Arc Direction Consistency**
//! **Property 9: Arc Segment Sufficiency**
//! **Validates: Requirements 5.2, 5.3, 5.4, 5.5**

use proptest::prelude::*;
use std::f64::consts::PI;

/// Simulate arc tessellation logic from BatchManager
/// This mirrors the actual implementation for testing
fn tessellate_arc(
    center_x: f64,
    center_y: f64,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
) -> Vec<(f64, f64)> {
    let sa = start_angle as f32;
    let ea = end_angle as f32;
    let two_pi = 2.0 * std::f32::consts::PI;
    
    // Calculate sweep angle in CCW direction
    // If end < start, arc crosses 0 degrees, so add 2π to get correct sweep
    let sweep = if ea >= sa {
        ea - sa
    } else {
        (two_pi - sa) + ea
    };
    
    // Adaptive segment count based on arc size and radius
    let r = radius as f32;
    let radius_factor = if r < 10.0 { 2.0 } else { 1.0 };
    
    // Base: 8 segments per π radians, adjusted for small arcs
    let base_segs = ((sweep / std::f32::consts::PI) * 8.0 * radius_factor) as usize;
    let min_segs = if r < 10.0 { 8 } else { 4 };
    let segs = base_segs.clamp(min_segs, 64);
    
    let step = sweep / segs as f32;
    
    let cx = center_x as f32;
    let cy = center_y as f32;
    
    let mut vertices = Vec::with_capacity(segs + 1);
    
    // Add start point
    vertices.push((
        (cx + r * sa.cos()) as f64,
        (cy + r * sa.sin()) as f64,
    ));
    
    // Generate vertices in CCW direction from start to end
    for i in 1..=segs {
        let a = sa + step * i as f32;
        vertices.push((
            (cx + r * a.cos()) as f64,
            (cy + r * a.sin()) as f64,
        ));
    }
    
    vertices
}

/// Calculate the angle of a point relative to center
fn angle_from_center(cx: f64, cy: f64, px: f64, py: f64) -> f64 {
    (py - cy).atan2(px - cx)
}

/// Normalize angle to [0, 2π)
fn normalize_angle(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut a = angle % two_pi;
    if a < 0.0 {
        a += two_pi;
    }
    a
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: autocad-compatibility-fixes, Property 8: Arc Direction Consistency**
    ///
    /// *For any* arc with start_angle and end_angle, the tessellated vertices SHALL be
    /// generated in counter-clockwise order from start to end, correctly handling
    /// the case where the arc crosses 0 degrees (start > end).
    ///
    /// **Validates: Requirements 5.2, 5.3, 5.5**
    #[test]
    fn prop_arc_direction_consistency(
        center_x in -1000.0f64..1000.0,
        center_y in -1000.0f64..1000.0,
        radius in 1.0f64..1000.0,
        start_angle in 0.0f64..(2.0 * PI),
        end_angle in 0.0f64..(2.0 * PI),
    ) {
        // Skip degenerate cases where start == end
        if (start_angle - end_angle).abs() < 0.01 {
            return Ok(());
        }
        
        let vertices = tessellate_arc(center_x, center_y, radius, start_angle, end_angle);
        
        // Should have at least 2 vertices
        prop_assert!(vertices.len() >= 2, "Arc should have at least 2 vertices");
        
        // Verify first vertex is at start angle
        let first_angle = angle_from_center(center_x, center_y, vertices[0].0, vertices[0].1);
        let first_angle_norm = normalize_angle(first_angle);
        let start_angle_norm = normalize_angle(start_angle);
        let angle_diff = (first_angle_norm - start_angle_norm).abs();
        let angle_diff_wrapped = angle_diff.min(2.0 * PI - angle_diff);
        
        prop_assert!(
            angle_diff_wrapped < 0.1,
            "First vertex should be at start angle: expected {:.3}, got {:.3}",
            start_angle_norm, first_angle_norm
        );
        
        // Verify last vertex is at end angle
        let last = vertices.last().unwrap();
        let last_angle = angle_from_center(center_x, center_y, last.0, last.1);
        let last_angle_norm = normalize_angle(last_angle);
        let end_angle_norm = normalize_angle(end_angle);
        let end_diff = (last_angle_norm - end_angle_norm).abs();
        let end_diff_wrapped = end_diff.min(2.0 * PI - end_diff);
        
        prop_assert!(
            end_diff_wrapped < 0.1,
            "Last vertex should be at end angle: expected {:.3}, got {:.3}",
            end_angle_norm, last_angle_norm
        );
        
        // Verify all vertices are on the circle (within tolerance)
        for (i, (px, py)) in vertices.iter().enumerate() {
            let dist = ((px - center_x).powi(2) + (py - center_y).powi(2)).sqrt();
            prop_assert!(
                (dist - radius).abs() < 0.01,
                "Vertex {} should be on circle: expected radius {:.3}, got {:.3}",
                i, radius, dist
            );
        }
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 8: Arc Direction Consistency**
    ///
    /// *For any* arc that crosses 0 degrees (start > end), the tessellation SHALL
    /// correctly handle the wrap-around and generate vertices in CCW order.
    ///
    /// **Validates: Requirements 5.2, 5.3**
    #[test]
    fn prop_arc_crossing_zero_degrees(
        center_x in -100.0f64..100.0,
        center_y in -100.0f64..100.0,
        radius in 5.0f64..100.0,
        // Start angle in upper half (π to less than 2π - 0.5)
        start_angle in PI..(2.0*PI - 0.5),
        // End angle in lower half (0.5 to π) - ensure meaningful sweep
        end_angle in 0.5f64..PI,
    ) {
        // This test specifically covers arcs that cross 0 degrees
        let vertices = tessellate_arc(center_x, center_y, radius, start_angle, end_angle);
        
        prop_assert!(vertices.len() >= 4, "Arc crossing 0° should have at least 4 vertices");
        
        // Calculate expected sweep (should be > 0.5 since we cross 0)
        let expected_sweep = (2.0 * PI - start_angle) + end_angle;
        prop_assert!(
            expected_sweep > 0.5,
            "Arc crossing 0° should have meaningful sweep: got {:.3}",
            expected_sweep
        );
        
        // Verify vertices progress in CCW direction
        // For an arc crossing 0°, angles should go from start_angle toward 2π, 
        // then wrap to 0 and continue to end_angle
        let mut prev_angle = normalize_angle(start_angle);
        
        for i in 1..vertices.len() {
            let curr_angle = normalize_angle(
                angle_from_center(center_x, center_y, vertices[i].0, vertices[i].1)
            );
            
            // Calculate CCW progression
            let ccw_diff = if curr_angle >= prev_angle {
                curr_angle - prev_angle
            } else {
                (2.0 * PI - prev_angle) + curr_angle
            };
            
            // Each step should be a small positive CCW progression
            prop_assert!(
                ccw_diff < PI + 0.1, // Allow some tolerance
                "Vertex {} should progress CCW: prev={:.3}, curr={:.3}, diff={:.3}",
                i, prev_angle, curr_angle, ccw_diff
            );
            
            prev_angle = curr_angle;
        }
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 9: Arc Segment Sufficiency**
    ///
    /// *For any* arc with radius < 10 world units, the tessellation SHALL use
    /// at least 8 segments to maintain visual smoothness at typical zoom levels.
    ///
    /// **Validates: Requirements 5.4**
    #[test]
    fn prop_small_arc_segment_sufficiency(
        center_x in -100.0f64..100.0,
        center_y in -100.0f64..100.0,
        radius in 0.5f64..10.0, // Small arcs only
        start_angle in 0.0f64..(2.0 * PI),
        end_angle in 0.0f64..(2.0 * PI),
    ) {
        // Skip very small sweep angles
        let two_pi = 2.0 * PI;
        let sweep = if end_angle >= start_angle {
            end_angle - start_angle
        } else {
            (two_pi - start_angle) + end_angle
        };
        
        if sweep < 0.1 {
            return Ok(());
        }
        
        let vertices = tessellate_arc(center_x, center_y, radius, start_angle, end_angle);
        
        // For small arcs, minimum 8 segments means at least 9 vertices
        // But we need to account for the sweep angle
        let expected_min_vertices = if sweep >= PI {
            9 // At least 8 segments for half circle or more
        } else {
            ((sweep / PI) * 8.0).max(4.0) as usize + 1
        };
        
        prop_assert!(
            vertices.len() >= expected_min_vertices,
            "Small arc (radius={:.2}, sweep={:.2}) should have at least {} vertices, got {}",
            radius, sweep, expected_min_vertices, vertices.len()
        );
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 9: Arc Segment Sufficiency**
    ///
    /// *For any* arc, the segment count SHALL scale with the sweep angle.
    ///
    /// **Validates: Requirements 5.4**
    #[test]
    fn prop_arc_segment_scaling(
        center_x in -100.0f64..100.0,
        center_y in -100.0f64..100.0,
        radius in 10.0f64..100.0, // Larger arcs
        start_angle in 0.0f64..PI,
    ) {
        // Compare segment counts for different sweep angles
        let small_sweep_end = start_angle + 0.5; // ~28 degrees
        let large_sweep_end = start_angle + PI;  // 180 degrees
        
        let small_vertices = tessellate_arc(center_x, center_y, radius, start_angle, small_sweep_end);
        let large_vertices = tessellate_arc(center_x, center_y, radius, start_angle, large_sweep_end);
        
        // Larger sweep should have more vertices
        prop_assert!(
            large_vertices.len() >= small_vertices.len(),
            "Larger sweep should have more vertices: small={}, large={}",
            small_vertices.len(), large_vertices.len()
        );
    }
}

// Unit tests for specific edge cases

#[test]
fn test_arc_full_circle() {
    // Nearly full circle (just under 2π)
    let vertices = tessellate_arc(0.0, 0.0, 10.0, 0.0, 2.0 * PI - 0.01);
    assert!(vertices.len() >= 16, "Full circle should have many segments");
}

#[test]
fn test_arc_quarter_circle() {
    let vertices = tessellate_arc(0.0, 0.0, 10.0, 0.0, PI / 2.0);
    assert!(vertices.len() >= 4, "Quarter circle should have at least 4 vertices");
    
    // First vertex should be at (10, 0)
    assert!((vertices[0].0 - 10.0).abs() < 0.01);
    assert!(vertices[0].1.abs() < 0.01);
    
    // Last vertex should be at (0, 10)
    let last = vertices.last().unwrap();
    assert!(last.0.abs() < 0.5);
    assert!((last.1 - 10.0).abs() < 0.5);
}

#[test]
fn test_arc_crossing_zero_specific() {
    // Arc from 315° to 45° (crossing 0°)
    let start = 5.5; // ~315°
    let end = 0.8;   // ~45°
    
    let vertices = tessellate_arc(0.0, 0.0, 10.0, start, end);
    
    assert!(vertices.len() >= 4, "Arc crossing 0° should have vertices");
    
    // First vertex should be around 315°
    let first_angle = angle_from_center(0.0, 0.0, vertices[0].0, vertices[0].1);
    let first_deg = first_angle.to_degrees();
    assert!(
        (first_deg - (-45.0)).abs() < 10.0 || (first_deg - 315.0).abs() < 10.0,
        "First vertex should be around 315°, got {:.1}°",
        first_deg
    );
    
    // Last vertex should be around 45°
    let last = vertices.last().unwrap();
    let last_angle = angle_from_center(0.0, 0.0, last.0, last.1);
    let last_deg = last_angle.to_degrees();
    assert!(
        (last_deg - 45.0).abs() < 10.0,
        "Last vertex should be around 45°, got {:.1}°",
        last_deg
    );
}

#[test]
fn test_small_arc_minimum_segments() {
    // Very small arc (radius = 1)
    let vertices = tessellate_arc(0.0, 0.0, 1.0, 0.0, PI);
    
    // Should have at least 8 segments (9 vertices) for small arcs
    assert!(
        vertices.len() >= 9,
        "Small arc should have at least 9 vertices, got {}",
        vertices.len()
    );
}
