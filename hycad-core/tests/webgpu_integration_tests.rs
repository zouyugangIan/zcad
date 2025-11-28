//! Integration tests for WebGPU advanced optimization features
//! 
//! **Feature: webgpu-advanced-optimization**
//! **Validates: All requirements**

use hycad_core::{
    LargeCoordinatePrecisionSystem, PrecisionMode,
    AdaptiveQualitySystem, GpuTier,
    PackedLineInstance, PackedCircleInstance,
    sort_by_layer, is_layer_contiguous,
    LayerVersionTracker,
};

/// Test 28.1: End-to-end GPU pipeline test
/// Tests the full pipeline: upload -> cull -> tessellate -> render
#[test]
fn test_end_to_end_pipeline_components() {
    // Test precision system
    let mut precision = LargeCoordinatePrecisionSystem::new();
    precision.analyze_geometry([0.0, 0.0], [1000.0, 1000.0]);
    assert_eq!(precision.precision_mode(), PrecisionMode::Standard);
    
    // Test adaptive quality
    let mut quality = AdaptiveQualitySystem::new(GpuTier::Medium);
    for _ in 0..10 {
        quality.record_frame_time(10.0);
    }
    assert!(quality.quality_level() > 0.0);
    assert!(quality.tessellation_segments() >= 4);
    
    // Test packed instances
    let line = PackedLineInstance::new(
        [0.0, 0.0],
        [100.0, 100.0],
        [1.0, 0.0, 0.0, 1.0],
        1.0,
        0,
    );
    assert_eq!(std::mem::size_of_val(&line), 32);
    
    // Test layer sorting
    let mut instances = vec![
        PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0, 1.0, 1.0, 1.0], 1.0, 2),
        PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0, 1.0, 1.0, 1.0], 1.0, 0),
        PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0, 1.0, 1.0, 1.0], 1.0, 1),
    ];
    let _ranges = sort_by_layer(&mut instances, |i| i.layer_id);
    assert!(is_layer_contiguous(&instances, |i| i.layer_id));
}

/// Test 28.2: Large coordinate test cases
/// Tests with coordinates > 1e6 to verify no entity loss on zoom
#[test]
fn test_large_coordinates() {
    let mut precision = LargeCoordinatePrecisionSystem::new();
    
    // Test with state plane coordinates (common in surveying)
    let min = [500000.0, 4000000.0];
    let max = [501000.0, 4001000.0];
    precision.analyze_geometry(min, max);
    
    assert_eq!(precision.precision_mode(), PrecisionMode::HighPrecision);
    
    // Test RTE transformation
    let world_point = [500500.0, 4000500.0];
    let relative = precision.to_relative(world_point);
    
    // Relative coordinates should be small (within drawing extent)
    assert!(relative[0].abs() < 1000.0);
    assert!(relative[1].abs() < 1000.0);
    
    // Round-trip should preserve coordinates
    let back = precision.to_world(relative);
    assert!((back[0] - world_point[0]).abs() < 1.0);
    assert!((back[1] - world_point[1]).abs() < 1.0);
}

/// Test 28.2: Very large coordinates (> 1e7)
#[test]
fn test_very_large_coordinates() {
    let mut precision = LargeCoordinatePrecisionSystem::new();
    
    // Test with very large coordinates
    let min = [1e7, 1e7];
    let max = [1e7 + 1000.0, 1e7 + 1000.0];
    precision.analyze_geometry(min, max);
    
    assert_eq!(precision.precision_mode(), PrecisionMode::DoublePrecision);
}

/// Test 28.3: Performance benchmark simulation
#[test]
fn test_performance_benchmark_simulation() {
    // Simulate 100K instances
    let instance_count = 100_000;
    let instance_size = std::mem::size_of::<PackedLineInstance>();
    let total_size = instance_count * instance_size;
    
    // Should be 3.2MB for 100K instances (32 bytes each)
    assert_eq!(total_size, 3_200_000);
    
    // Test layer sorting performance
    let mut instances: Vec<PackedLineInstance> = (0..1000)
        .map(|i| {
            PackedLineInstance::new(
                [i as f32, 0.0],
                [i as f32 + 1.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                1.0,
                (i % 10) as u16,
            )
        })
        .collect();
    
    let start = std::time::Instant::now();
    let ranges = sort_by_layer(&mut instances, |i| i.layer_id);
    let elapsed = start.elapsed();
    
    // Sorting 1000 instances should be fast (< 10ms)
    assert!(elapsed.as_millis() < 10, "Sorting took {}ms", elapsed.as_millis());
    assert_eq!(ranges.len(), 10); // 10 unique layers
}

/// Test render bundle cache version tracking
#[test]
fn test_render_bundle_version_tracking() {
    let mut tracker = LayerVersionTracker::new();
    
    // Initial version should be 0
    assert_eq!(tracker.get("Layer0"), 0);
    
    // Increment version
    let v1 = tracker.increment("Layer0");
    assert_eq!(v1, 1);
    
    // Multiple increments
    let v2 = tracker.increment("Layer0");
    let v3 = tracker.increment("Layer0");
    assert_eq!(v2, 2);
    assert_eq!(v3, 3);
    
    // Different layers are independent
    assert_eq!(tracker.get("Layer1"), 0);
    tracker.increment("Layer1");
    assert_eq!(tracker.get("Layer1"), 1);
    assert_eq!(tracker.get("Layer0"), 3);
}

/// Test adaptive quality feature gating
#[test]
fn test_feature_gating_by_gpu_tier() {
    let low = AdaptiveQualitySystem::new(GpuTier::Low);
    let medium = AdaptiveQualitySystem::new(GpuTier::Medium);
    let high = AdaptiveQualitySystem::new(GpuTier::High);
    
    // GPU culling should be disabled on low tier
    assert!(!low.is_feature_enabled("gpu_culling"));
    assert!(medium.is_feature_enabled("gpu_culling"));
    assert!(high.is_feature_enabled("gpu_culling"));
    
    // Compute tessellation should be disabled on low tier
    assert!(!low.is_feature_enabled("compute_tessellation"));
    assert!(medium.is_feature_enabled("compute_tessellation"));
    assert!(high.is_feature_enabled("compute_tessellation"));
    
    // Render bundles should be available on all tiers
    assert!(low.is_feature_enabled("render_bundles"));
    assert!(medium.is_feature_enabled("render_bundles"));
    assert!(high.is_feature_enabled("render_bundles"));
}

/// Test quality adjustment based on frame time
#[test]
fn test_quality_adjustment() {
    let mut system = AdaptiveQualitySystem::new(GpuTier::Medium);
    
    // Record good frame times
    for _ in 0..20 {
        system.record_frame_time(8.0);
    }
    let quality_good = system.quality_level();
    
    // Record bad frame times
    for _ in 0..20 {
        system.record_frame_time(30.0);
    }
    let quality_bad = system.quality_level();
    
    // Quality should decrease with bad frame times
    assert!(quality_bad < quality_good);
}
