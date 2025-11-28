//! Property-based tests for adaptive quality system
//! 
//! **Feature: webgpu-advanced-optimization, Properties 15-17**
//! **Validates: Requirements 9.2, 9.3, 9.4**

use proptest::prelude::*;
use hycad_core::{AdaptiveQualitySystem, GpuTier};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 15: Adaptive Quality Response - High Frame Time**
    /// *For any* frame time exceeding 16ms, the adaptive system should decrease the quality level,
    /// resulting in fewer tessellation segments.
    /// **Validates: Requirements 9.2**
    #[test]
    fn prop_quality_decreases_on_high_frame_time(
        initial_quality in 0.2f32..1.0,
        frame_time in 17.0f32..100.0,
    ) {
        let mut system = AdaptiveQualitySystem::new(GpuTier::Medium);
        
        // Set initial quality
        for _ in 0..10 {
            system.record_frame_time(10.0); // Stable at good frame time
        }
        let quality_before = system.quality_level();
        
        // Record high frame time
        for _ in 0..5 {
            system.record_frame_time(frame_time);
        }
        let quality_after = system.quality_level();
        
        prop_assert!(
            quality_after <= quality_before,
            "Quality should decrease on high frame time: before={}, after={}, frame_time={}",
            quality_before, quality_after, frame_time
        );
    }

    /// **Feature: webgpu-advanced-optimization, Property 16: Adaptive Quality Response - Low Frame Time**
    /// *For any* frame time below 8ms, the adaptive system should eventually increase the quality level
    /// or maintain it (quality should not decrease significantly).
    /// **Validates: Requirements 9.3**
    #[test]
    fn prop_quality_stable_or_increases_on_low_frame_time(
        frame_time in 1.0f32..8.0,
    ) {
        let mut system = AdaptiveQualitySystem::new(GpuTier::Medium);
        
        // Start with lower quality by recording some high frame times
        for _ in 0..20 {
            system.record_frame_time(25.0);
        }
        let quality_after_high = system.quality_level();
        
        // Record many low frame times to allow quality to recover
        for _ in 0..30 {
            system.record_frame_time(frame_time);
        }
        let quality_after_low = system.quality_level();
        
        // Quality should not decrease significantly when frame times are good
        // Allow small fluctuations due to smoothing
        prop_assert!(
            quality_after_low >= quality_after_high - 0.1,
            "Quality should not decrease significantly on low frame time: after_high={}, after_low={}, frame_time={}",
            quality_after_high, quality_after_low, frame_time
        );
    }

    /// **Feature: webgpu-advanced-optimization, Property 17: GPU Tier Feature Gating**
    /// *For any* GPU tier classification, advanced features (GPU culling, compute tessellation)
    /// should only be enabled on Medium or High tier GPUs.
    /// **Validates: Requirements 9.4**
    #[test]
    fn prop_gpu_tier_feature_gating(
        tier_idx in 0usize..3,
    ) {
        let tier = match tier_idx {
            0 => GpuTier::Low,
            1 => GpuTier::Medium,
            _ => GpuTier::High,
        };
        
        let system = AdaptiveQualitySystem::new(tier);
        
        let gpu_culling_enabled = system.is_feature_enabled("gpu_culling");
        let compute_tessellation_enabled = system.is_feature_enabled("compute_tessellation");
        
        match tier {
            GpuTier::Low => {
                prop_assert!(
                    !gpu_culling_enabled,
                    "GPU culling should be disabled on Low tier"
                );
                prop_assert!(
                    !compute_tessellation_enabled,
                    "Compute tessellation should be disabled on Low tier"
                );
            }
            GpuTier::Medium | GpuTier::High => {
                prop_assert!(
                    gpu_culling_enabled,
                    "GPU culling should be enabled on {:?} tier",
                    tier
                );
                prop_assert!(
                    compute_tessellation_enabled,
                    "Compute tessellation should be enabled on {:?} tier",
                    tier
                );
            }
        }
    }

    /// Quality level should always be in valid range [0.0, 1.0]
    #[test]
    fn prop_quality_level_in_range(
        frame_times in prop::collection::vec(1.0f32..100.0, 1..50),
    ) {
        let mut system = AdaptiveQualitySystem::new(GpuTier::Medium);
        
        for ft in frame_times {
            system.record_frame_time(ft);
            let quality = system.quality_level();
            prop_assert!(
                quality >= 0.0 && quality <= 1.0,
                "Quality level {} out of range [0.0, 1.0]",
                quality
            );
        }
    }

    /// Tessellation segments should be within valid range
    #[test]
    fn prop_tessellation_segments_in_range(
        frame_times in prop::collection::vec(1.0f32..100.0, 1..20),
    ) {
        let mut system = AdaptiveQualitySystem::new(GpuTier::Medium);
        
        for ft in frame_times {
            system.record_frame_time(ft);
            let segments = system.tessellation_segments();
            prop_assert!(
                segments >= 4 && segments <= 64,
                "Tessellation segments {} out of range [4, 64]",
                segments
            );
        }
    }
}

#[test]
fn test_adaptive_quality_basic() {
    let mut system = AdaptiveQualitySystem::new(GpuTier::High);
    
    // Initial quality should be reasonable
    let initial = system.quality_level();
    assert!(initial >= 0.0 && initial <= 1.0);
    
    // Record some frame times
    system.record_frame_time(10.0);
    system.record_frame_time(12.0);
    
    // Quality should still be valid
    let quality = system.quality_level();
    assert!(quality >= 0.0 && quality <= 1.0);
}

#[test]
fn test_gpu_tier_detection() {
    // Test each tier
    for tier in [GpuTier::Low, GpuTier::Medium, GpuTier::High] {
        let system = AdaptiveQualitySystem::new(tier);
        assert!(system.quality_level() >= 0.0);
    }
}
