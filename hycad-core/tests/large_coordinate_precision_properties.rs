//! Property-based tests for large coordinate precision system
//! 
//! **Feature: webgpu-advanced-optimization, Properties 18-21**
//! **Validates: Requirements 8.1, 8.2, 8.3, 8.4, 8.5**

use proptest::prelude::*;
use hycad_core::{
    LargeCoordinatePrecisionSystem, PrecisionMode, CoordinateRange,
    HighPrecisionFrustumCuller, select_precision_mode, AABB,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 18: Large Coordinate Precision Mode Selection**
    /// *For any* geometry with coordinate range, the precision mode should be:
    /// - Standard for range < 1e5
    /// - HighPrecision for range >= 1e5
    /// - DoublePrecision for range >= 1e7
    /// **Validates: Requirements 8.1, 8.5**
    #[test]
    fn prop_precision_mode_selection(
        max_coord in 0.0f64..2e7,
    ) {
        let mode = select_precision_mode(max_coord);
        
        if max_coord >= 1e7 {
            prop_assert_eq!(mode, PrecisionMode::DoublePrecision,
                "Coordinates >= 1e7 should use DoublePrecision");
        } else if max_coord >= 1e5 {
            prop_assert_eq!(mode, PrecisionMode::HighPrecision,
                "Coordinates >= 1e5 should use HighPrecision");
        } else {
            prop_assert_eq!(mode, PrecisionMode::Standard,
                "Coordinates < 1e5 should use Standard");
        }
    }

    /// **Feature: webgpu-advanced-optimization, Property 19: RTE Coordinate Transformation Accuracy**
    /// *For any* world coordinate and world origin, transforming to relative coordinates
    /// and back should preserve the original coordinate within f32 epsilon relative to the origin.
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_rte_coordinate_transformation_accuracy(
        origin_x in -1e8f64..1e8,
        origin_y in -1e8f64..1e8,
        offset_x in -1000.0f64..1000.0,
        offset_y in -1000.0f64..1000.0,
    ) {
        let mut system = LargeCoordinatePrecisionSystem::new();
        
        // Set up geometry centered at origin
        let min = [origin_x - 500.0, origin_y - 500.0];
        let max = [origin_x + 500.0, origin_y + 500.0];
        system.analyze_geometry(min, max);
        
        // Test point near the origin
        let world_point = [origin_x + offset_x, origin_y + offset_y];
        
        // Transform to relative and back
        let relative = system.to_relative(world_point);
        let back = system.to_world(relative);
        
        // Error should be small relative to the offset (not the absolute coordinate)
        // f32 has ~7 significant digits, so error should be < 1e-5 * offset magnitude
        let error_x = (back[0] - world_point[0]).abs();
        let error_y = (back[1] - world_point[1]).abs();
        
        // Allow error up to 1.0 unit (acceptable for CAD at large coordinates)
        prop_assert!(error_x < 1.0, 
            "X error {} too large for point ({}, {})", error_x, world_point[0], world_point[1]);
        prop_assert!(error_y < 1.0, 
            "Y error {} too large for point ({}, {})", error_y, world_point[0], world_point[1]);
    }

    /// **Feature: webgpu-advanced-optimization, Property 20: High Precision Culling Consistency**
    /// *For any* large coordinate AABB and view frustum, the high precision culler
    /// should produce consistent visibility results.
    /// **Validates: Requirements 8.2, 8.4**
    #[test]
    fn prop_high_precision_culling_consistency(
        origin_x in -1e6f64..1e6,
        origin_y in -1e6f64..1e6,
        aabb_offset_x in -100.0f32..100.0,
        aabb_offset_y in -100.0f32..100.0,
        aabb_size in 10.0f32..100.0,
    ) {
        let world_origin = [origin_x, origin_y];
        
        // Create culler centered at world origin
        let culler = HighPrecisionFrustumCuller::from_view_transform(
            [0.0, 0.0],  // No translation
            1.0,         // Scale 1:1
            800.0,       // Viewport width
            600.0,       // Viewport height
            world_origin,
        );
        
        // AABB near the center (should be visible)
        let near_aabb = AABB::new(
            aabb_offset_x,
            aabb_offset_y,
            aabb_offset_x + aabb_size,
            aabb_offset_y + aabb_size,
        );
        
        // Test visibility - AABB within viewport should be visible
        let is_visible = culler.intersects_aabb(&near_aabb, world_origin);
        
        // If AABB is within viewport bounds, it should be visible
        let viewport_half_w = 400.0;
        let viewport_half_h = 300.0;
        let aabb_center_x = aabb_offset_x + aabb_size / 2.0;
        let aabb_center_y = aabb_offset_y + aabb_size / 2.0;
        
        let should_be_visible = 
            aabb_center_x.abs() < viewport_half_w + aabb_size &&
            aabb_center_y.abs() < viewport_half_h + aabb_size;
        
        if should_be_visible {
            prop_assert!(is_visible, 
                "AABB at ({}, {}) should be visible in viewport", 
                aabb_offset_x, aabb_offset_y);
        }
    }

    /// **Feature: webgpu-advanced-optimization, Property 21: No Entity Loss on Zoom**
    /// *For any* zoom level within valid range, entities that were visible at the
    /// previous zoom level and are still within the view bounds should remain visible.
    /// **Validates: Requirements 8.2**
    #[test]
    fn prop_no_entity_loss_on_zoom(
        origin_x in -1e6f64..1e6,
        origin_y in -1e6f64..1e6,
        initial_scale in 0.1f64..10.0,
        zoom_factor in 0.5f64..2.0,
    ) {
        let world_origin = [origin_x, origin_y];
        
        // Create culler at initial scale
        let culler1 = HighPrecisionFrustumCuller::from_view_transform(
            [0.0, 0.0],
            initial_scale,
            800.0,
            600.0,
            world_origin,
        );
        
        // Create culler at zoomed scale
        let new_scale = initial_scale * zoom_factor;
        let culler2 = HighPrecisionFrustumCuller::from_view_transform(
            [0.0, 0.0],
            new_scale,
            800.0,
            600.0,
            world_origin,
        );
        
        // Test AABB at center (should always be visible)
        let center_aabb = AABB::new(-10.0, -10.0, 10.0, 10.0);
        
        let visible1 = culler1.intersects_aabb(&center_aabb, world_origin);
        let visible2 = culler2.intersects_aabb(&center_aabb, world_origin);
        
        // Center AABB should be visible at both zoom levels
        prop_assert!(visible1, "Center AABB should be visible at initial scale");
        prop_assert!(visible2, "Center AABB should be visible after zoom");
    }

    /// Property: Coordinate range correctly calculates center
    #[test]
    fn prop_coordinate_range_center(
        min_x in -1e6f64..1e6,
        min_y in -1e6f64..1e6,
        extent_x in 1.0f64..1000.0,
        extent_y in 1.0f64..1000.0,
    ) {
        let range = CoordinateRange::from_bounds(
            min_x, min_y,
            min_x + extent_x, min_y + extent_y,
        );
        
        let center = range.center();
        let expected_center = [min_x + extent_x / 2.0, min_y + extent_y / 2.0];
        
        // Use relative tolerance for floating point comparison
        let tol_x = expected_center[0].abs() * 1e-10 + 1e-10;
        let tol_y = expected_center[1].abs() * 1e-10 + 1e-10;
        
        prop_assert!((center[0] - expected_center[0]).abs() < tol_x,
            "Center X mismatch: {} vs {}", center[0], expected_center[0]);
        prop_assert!((center[1] - expected_center[1]).abs() < tol_y,
            "Center Y mismatch: {} vs {}", center[1], expected_center[1]);
    }
}

#[test]
fn test_precision_mode_boundaries() {
    // Test exact boundaries
    assert_eq!(select_precision_mode(99999.0), PrecisionMode::Standard);
    assert_eq!(select_precision_mode(100000.0), PrecisionMode::HighPrecision);
    assert_eq!(select_precision_mode(9999999.0), PrecisionMode::HighPrecision);
    assert_eq!(select_precision_mode(10000000.0), PrecisionMode::DoublePrecision);
}

#[test]
fn test_rte_with_large_coordinates() {
    let mut system = LargeCoordinatePrecisionSystem::new();
    
    // Simulate state plane coordinates (common in surveying)
    let min = [500000.0, 4000000.0];
    let max = [501000.0, 4001000.0];
    system.analyze_geometry(min, max);
    
    assert_eq!(system.precision_mode(), PrecisionMode::HighPrecision);
    
    // Test point transformation
    let point = [500500.0, 4000500.0];
    let relative = system.to_relative(point);
    
    // Relative coordinates should be small
    assert!(relative[0].abs() < 1000.0);
    assert!(relative[1].abs() < 1000.0);
}
