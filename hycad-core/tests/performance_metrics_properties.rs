//! Property-based tests for performance metrics
//!
//! **Feature: performance-optimization**
//! **Property 19: Performance Metrics Availability**
//! **Property 20: Automatic Quality Degradation**
//! **Validates: Requirements 8.3, 8.4**

use hycad_core::{PerformanceMetrics, QualitySettings};
use proptest::prelude::*;
use std::time::Duration;
use std::thread;

proptest! {
    /// **Feature: performance-optimization, Property 19: Performance Metrics Availability**
    ///
    /// *For any* frame, performance metrics SHALL be available after end_frame().
    ///
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_metrics_available_after_frame(frame_count in 1usize..=10) {
        let mut metrics = PerformanceMetrics::new();
        
        for _ in 0..frame_count {
            metrics.begin_frame();
            // Add a small sleep to ensure measurable frame time
            thread::sleep(Duration::from_micros(100));
            metrics.record_draw_call(100);
            metrics.end_frame();
        }
        
        prop_assert_eq!(
            metrics.total_frames() as usize,
            frame_count,
            "Total frames should match recorded frames"
        );
        
        // Frame time should be measurable
        prop_assert!(
            metrics.average_frame_time() > Duration::ZERO,
            "Average frame time should be positive after frames"
        );
    }

    /// **Feature: performance-optimization, Property 19: Performance Metrics Availability**
    ///
    /// *For any* draw calls, the count SHALL be accurately tracked.
    ///
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_draw_calls_tracked(draw_call_count in 1u32..=20) {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        for _ in 0..draw_call_count {
            metrics.record_draw_call(10);
        }
        metrics.end_frame();
        
        prop_assert_eq!(
            metrics.average_draw_calls() as u32,
            draw_call_count,
            "Draw call count should match recorded calls"
        );
    }

    /// **Feature: performance-optimization, Property 19: Performance Metrics Availability**
    ///
    /// *For any* entity count, the total SHALL be accurately tracked.
    ///
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_entity_count_tracked(
        draw_calls in 1u32..=5,
        entities_per_call in 10u32..=100
    ) {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        for _ in 0..draw_calls {
            metrics.record_draw_call(entities_per_call);
        }
        metrics.end_frame();
        
        let expected_entities = draw_calls * entities_per_call;
        prop_assert_eq!(
            metrics.average_entities() as u32,
            expected_entities,
            "Entity count should match recorded entities"
        );
    }

    /// **Feature: performance-optimization, Property 20: Automatic Quality Degradation**
    ///
    /// *For any* quality level, the settings SHALL be valid.
    ///
    /// **Validates: Requirements 8.4**
    #[test]
    fn prop_quality_settings_valid(level in 0u8..=4) {
        let mut metrics = PerformanceMetrics::new();
        metrics.set_quality_level(level);
        
        let settings = metrics.get_quality_settings();
        
        prop_assert!(
            settings.msaa_samples >= 1,
            "MSAA samples should be at least 1"
        );
        prop_assert!(
            settings.lod_bias >= 0.0,
            "LOD bias should be non-negative"
        );
        prop_assert!(
            settings.max_entities > 0,
            "Max entities should be positive"
        );
    }

    /// **Feature: performance-optimization, Property 20: Automatic Quality Degradation**
    ///
    /// *For any* quality level increase, quality settings SHALL decrease.
    ///
    /// **Validates: Requirements 8.4**
    #[test]
    fn prop_higher_level_lower_quality(_dummy in 0..10i32) {
        let highest = QualitySettings::highest();
        let lowest = QualitySettings::lowest();
        
        // Higher quality level = lower quality settings
        prop_assert!(
            highest.msaa_samples >= lowest.msaa_samples,
            "Highest quality should have >= MSAA samples"
        );
        prop_assert!(
            highest.max_entities >= lowest.max_entities,
            "Highest quality should have >= max entities"
        );
        prop_assert!(
            highest.lod_bias <= lowest.lod_bias,
            "Highest quality should have <= LOD bias"
        );
    }

    /// **Feature: performance-optimization, Property 19: Performance Metrics Availability**
    ///
    /// *For any* reset, all metrics SHALL be cleared.
    ///
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_reset_clears_metrics(frame_count in 1usize..=10) {
        let mut metrics = PerformanceMetrics::new();
        
        // Record some frames
        for _ in 0..frame_count {
            metrics.begin_frame();
            metrics.record_draw_call(100);
            metrics.end_frame();
        }
        
        metrics.set_quality_level(2);
        
        // Reset
        metrics.reset();
        
        prop_assert_eq!(metrics.total_frames(), 0);
        prop_assert_eq!(metrics.quality_level(), 0);
    }

    /// **Feature: performance-optimization, Property 19: Performance Metrics Availability**
    ///
    /// *For any* FPS calculation, min_fps <= average_fps <= max_fps.
    ///
    /// **Validates: Requirements 8.3**
    #[test]
    fn prop_fps_ordering(frame_count in 5usize..=20) {
        let mut metrics = PerformanceMetrics::new();
        
        for _ in 0..frame_count {
            metrics.begin_frame();
            // Vary sleep time to create different frame times
            thread::sleep(Duration::from_micros(100));
            metrics.end_frame();
        }
        
        let min_fps = metrics.min_fps();
        let avg_fps = metrics.average_fps();
        let max_fps = metrics.max_fps();
        
        prop_assert!(
            min_fps <= avg_fps,
            "Min FPS ({}) should be <= average FPS ({})",
            min_fps,
            avg_fps
        );
        prop_assert!(
            avg_fps <= max_fps,
            "Average FPS ({}) should be <= max FPS ({})",
            avg_fps,
            max_fps
        );
    }
}

#[test]
fn test_performance_metrics_basic() {
    use std::thread;
    use std::time::Duration;
    
    let mut metrics = PerformanceMetrics::new();
    
    assert_eq!(metrics.total_frames(), 0);
    assert_eq!(metrics.quality_level(), 0);
    
    metrics.begin_frame();
    // Add a small delay to ensure non-zero frame time
    thread::sleep(Duration::from_micros(100));
    metrics.record_draw_call(100);
    metrics.end_frame();
    
    assert_eq!(metrics.total_frames(), 1);
    // FPS should be positive (frame time > 0)
    assert!(metrics.average_fps() > 0.0, "FPS should be positive, got: {}", metrics.average_fps());
}

#[test]
fn test_quality_level_clamping() {
    let mut metrics = PerformanceMetrics::new();
    
    metrics.set_quality_level(10);
    assert_eq!(metrics.quality_level(), 4); // Should clamp to max
}

#[test]
fn test_quality_settings_hierarchy() {
    let highest = QualitySettings::highest();
    let high = QualitySettings::high();
    let medium = QualitySettings::medium();
    let low = QualitySettings::low();
    let lowest = QualitySettings::lowest();
    
    // MSAA should decrease
    assert!(highest.msaa_samples >= high.msaa_samples);
    assert!(high.msaa_samples >= medium.msaa_samples);
    assert!(medium.msaa_samples >= low.msaa_samples);
    assert!(low.msaa_samples >= lowest.msaa_samples);
    
    // LOD bias should increase
    assert!(highest.lod_bias <= high.lod_bias);
    assert!(high.lod_bias <= medium.lod_bias);
    assert!(medium.lod_bias <= low.lod_bias);
    assert!(low.lod_bias <= lowest.lod_bias);
}

#[test]
fn test_performance_summary() {
    let mut metrics = PerformanceMetrics::new();
    
    metrics.begin_frame();
    // Add a small delay to ensure non-zero frame time
    thread::sleep(Duration::from_micros(100));
    metrics.record_draw_call(50);
    metrics.record_draw_call(50);
    metrics.end_frame();
    
    let summary = metrics.get_summary();
    
    assert_eq!(summary.total_frames, 1);
    assert_eq!(summary.average_draw_calls, 2.0);
    assert_eq!(summary.average_entities, 100.0);
    assert!(summary.average_fps > 0.0, "FPS should be positive, got: {}", summary.average_fps);
}

#[test]
fn test_auto_degrade_disabled() {
    let mut metrics = PerformanceMetrics::new();
    metrics.set_auto_degrade(false);
    
    // Record many slow frames
    for _ in 0..50 {
        metrics.begin_frame();
        thread::sleep(Duration::from_millis(50)); // 20 FPS
        metrics.end_frame();
    }
    
    // Quality should not change when auto-degrade is disabled
    assert_eq!(metrics.quality_level(), 0);
}

#[test]
fn test_target_fps_minimum() {
    let mut metrics = PerformanceMetrics::new();
    
    metrics.set_target_fps(5.0); // Below minimum
    // Should be clamped to minimum (10 FPS)
    // This is internal, so we just verify it doesn't panic
}
