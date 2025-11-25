//! Performance metrics collection for rendering
//!
//! **Feature: performance-optimization**
//! **Requirements: 8.3, 8.4**

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Performance metrics for rendering operations
#[derive(Debug, Clone)]
pub struct PerformanceMetrics {
    /// Frame times for the last N frames
    frame_times: VecDeque<Duration>,
    /// Draw call counts for the last N frames
    draw_calls: VecDeque<u32>,
    /// Entity counts for the last N frames
    entity_counts: VecDeque<u32>,
    /// Maximum number of samples to keep
    max_samples: usize,
    /// Current frame start time
    frame_start: Option<Instant>,
    /// Current frame draw call count
    current_draw_calls: u32,
    /// Current frame entity count
    current_entity_count: u32,
    /// Total frames rendered
    total_frames: u64,
    /// Quality level (0 = highest, higher = lower quality)
    quality_level: u8,
    /// Whether auto-degradation is enabled
    auto_degrade_enabled: bool,
    /// Target frame rate for auto-degradation
    target_fps: f32,
}

impl PerformanceMetrics {
    /// Create new performance metrics tracker
    pub fn new() -> Self {
        Self {
            frame_times: VecDeque::with_capacity(120),
            draw_calls: VecDeque::with_capacity(120),
            entity_counts: VecDeque::with_capacity(120),
            max_samples: 120, // 2 seconds at 60fps
            frame_start: None,
            current_draw_calls: 0,
            current_entity_count: 0,
            total_frames: 0,
            quality_level: 0,
            auto_degrade_enabled: true,
            target_fps: 30.0,
        }
    }

    /// Start timing a new frame
    pub fn begin_frame(&mut self) {
        self.frame_start = Some(Instant::now());
        self.current_draw_calls = 0;
        self.current_entity_count = 0;
    }

    /// End timing the current frame
    pub fn end_frame(&mut self) {
        if let Some(start) = self.frame_start.take() {
            let frame_time = start.elapsed();
            
            // Add to history
            if self.frame_times.len() >= self.max_samples {
                self.frame_times.pop_front();
                self.draw_calls.pop_front();
                self.entity_counts.pop_front();
            }
            
            self.frame_times.push_back(frame_time);
            self.draw_calls.push_back(self.current_draw_calls);
            self.entity_counts.push_back(self.current_entity_count);
            self.total_frames += 1;
            
            // Check for auto-degradation
            if self.auto_degrade_enabled {
                self.check_auto_degrade();
            }
        }
    }

    /// Record a draw call
    pub fn record_draw_call(&mut self, entity_count: u32) {
        self.current_draw_calls += 1;
        self.current_entity_count += entity_count;
    }

    /// Get average frame time over recent frames
    pub fn average_frame_time(&self) -> Duration {
        if self.frame_times.is_empty() {
            return Duration::ZERO;
        }
        
        let total: Duration = self.frame_times.iter().sum();
        total / self.frame_times.len() as u32
    }

    /// Get average FPS over recent frames
    pub fn average_fps(&self) -> f32 {
        let avg_time = self.average_frame_time();
        if avg_time.is_zero() {
            return 0.0;
        }
        1.0 / avg_time.as_secs_f32()
    }

    /// Get minimum FPS (worst frame) over recent frames
    pub fn min_fps(&self) -> f32 {
        if self.frame_times.is_empty() {
            return 0.0;
        }
        
        let max_time = self.frame_times.iter().max().unwrap();
        if max_time.is_zero() {
            return 0.0;
        }
        1.0 / max_time.as_secs_f32()
    }

    /// Get maximum FPS (best frame) over recent frames
    pub fn max_fps(&self) -> f32 {
        if self.frame_times.is_empty() {
            return 0.0;
        }
        
        let min_time = self.frame_times.iter().min().unwrap();
        if min_time.is_zero() {
            return f32::INFINITY;
        }
        1.0 / min_time.as_secs_f32()
    }

    /// Get average draw calls per frame
    pub fn average_draw_calls(&self) -> f32 {
        if self.draw_calls.is_empty() {
            return 0.0;
        }
        
        let total: u32 = self.draw_calls.iter().sum();
        total as f32 / self.draw_calls.len() as f32
    }

    /// Get average entities per frame
    pub fn average_entities(&self) -> f32 {
        if self.entity_counts.is_empty() {
            return 0.0;
        }
        
        let total: u32 = self.entity_counts.iter().sum();
        total as f32 / self.entity_counts.len() as f32
    }

    /// Get total frames rendered
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Get current quality level
    pub fn quality_level(&self) -> u8 {
        self.quality_level
    }

    /// Set quality level manually
    pub fn set_quality_level(&mut self, level: u8) {
        self.quality_level = level.min(4); // Max 4 levels
    }

    /// Enable/disable auto-degradation
    pub fn set_auto_degrade(&mut self, enabled: bool) {
        self.auto_degrade_enabled = enabled;
    }

    /// Set target FPS for auto-degradation
    pub fn set_target_fps(&mut self, fps: f32) {
        self.target_fps = fps.max(10.0); // Minimum 10 FPS
    }

    /// Check if quality should be degraded
    fn check_auto_degrade(&mut self) {
        // Need at least 30 frames of data
        if self.frame_times.len() < 30 {
            return;
        }
        
        let avg_fps = self.average_fps();
        
        // Degrade if below target
        if avg_fps < self.target_fps && self.quality_level < 4 {
            self.quality_level += 1;
        }
        // Upgrade if significantly above target
        else if avg_fps > self.target_fps * 1.5 && self.quality_level > 0 {
            self.quality_level -= 1;
        }
    }

    /// Get quality settings based on current level
    pub fn get_quality_settings(&self) -> QualitySettings {
        match self.quality_level {
            0 => QualitySettings::highest(),
            1 => QualitySettings::high(),
            2 => QualitySettings::medium(),
            3 => QualitySettings::low(),
            _ => QualitySettings::lowest(),
        }
    }

    /// Get a summary of current performance
    pub fn get_summary(&self) -> PerformanceSummary {
        PerformanceSummary {
            average_fps: self.average_fps(),
            min_fps: self.min_fps(),
            max_fps: self.max_fps(),
            average_frame_time_ms: self.average_frame_time().as_secs_f32() * 1000.0,
            average_draw_calls: self.average_draw_calls(),
            average_entities: self.average_entities(),
            total_frames: self.total_frames,
            quality_level: self.quality_level,
        }
    }

    /// Reset all metrics
    pub fn reset(&mut self) {
        self.frame_times.clear();
        self.draw_calls.clear();
        self.entity_counts.clear();
        self.total_frames = 0;
        self.quality_level = 0;
    }
}

impl Default for PerformanceMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Quality settings based on performance level
#[derive(Debug, Clone, Copy)]
pub struct QualitySettings {
    /// MSAA sample count (1 = disabled)
    pub msaa_samples: u8,
    /// LOD bias (higher = lower detail)
    pub lod_bias: f32,
    /// Maximum entities to render
    pub max_entities: u32,
    /// Whether to enable anti-aliasing
    pub anti_aliasing: bool,
    /// Whether to enable smooth lines
    pub smooth_lines: bool,
}

impl QualitySettings {
    /// Highest quality settings
    pub fn highest() -> Self {
        Self {
            msaa_samples: 4,
            lod_bias: 0.0,
            max_entities: u32::MAX,
            anti_aliasing: true,
            smooth_lines: true,
        }
    }

    /// High quality settings
    pub fn high() -> Self {
        Self {
            msaa_samples: 2,
            lod_bias: 0.5,
            max_entities: 1_000_000,
            anti_aliasing: true,
            smooth_lines: true,
        }
    }

    /// Medium quality settings
    pub fn medium() -> Self {
        Self {
            msaa_samples: 1,
            lod_bias: 1.0,
            max_entities: 500_000,
            anti_aliasing: true,
            smooth_lines: false,
        }
    }

    /// Low quality settings
    pub fn low() -> Self {
        Self {
            msaa_samples: 1,
            lod_bias: 2.0,
            max_entities: 200_000,
            anti_aliasing: false,
            smooth_lines: false,
        }
    }

    /// Lowest quality settings
    pub fn lowest() -> Self {
        Self {
            msaa_samples: 1,
            lod_bias: 3.0,
            max_entities: 100_000,
            anti_aliasing: false,
            smooth_lines: false,
        }
    }
}

/// Summary of performance metrics
#[derive(Debug, Clone)]
pub struct PerformanceSummary {
    pub average_fps: f32,
    pub min_fps: f32,
    pub max_fps: f32,
    pub average_frame_time_ms: f32,
    pub average_draw_calls: f32,
    pub average_entities: f32,
    pub total_frames: u64,
    pub quality_level: u8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_metrics_creation() {
        let metrics = PerformanceMetrics::new();
        assert_eq!(metrics.total_frames(), 0);
        assert_eq!(metrics.quality_level(), 0);
    }

    #[test]
    fn test_frame_timing() {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        thread::sleep(Duration::from_millis(10));
        metrics.end_frame();
        
        assert_eq!(metrics.total_frames(), 1);
        assert!(metrics.average_frame_time() >= Duration::from_millis(10));
    }

    #[test]
    fn test_draw_call_recording() {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        metrics.record_draw_call(100);
        metrics.record_draw_call(50);
        metrics.end_frame();
        
        assert_eq!(metrics.average_draw_calls(), 2.0);
        assert_eq!(metrics.average_entities(), 150.0);
    }

    #[test]
    fn test_quality_settings() {
        let highest = QualitySettings::highest();
        let lowest = QualitySettings::lowest();
        
        assert!(highest.msaa_samples > lowest.msaa_samples);
        assert!(highest.max_entities > lowest.max_entities);
    }

    #[test]
    fn test_manual_quality_level() {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.set_quality_level(2);
        assert_eq!(metrics.quality_level(), 2);
        
        // Should clamp to max
        metrics.set_quality_level(10);
        assert_eq!(metrics.quality_level(), 4);
    }

    #[test]
    fn test_performance_summary() {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        // Add a small delay to ensure non-zero frame time
        thread::sleep(Duration::from_micros(100));
        metrics.record_draw_call(100);
        metrics.end_frame();
        
        let summary = metrics.get_summary();
        assert_eq!(summary.total_frames, 1);
        assert!(summary.average_fps > 0.0, "FPS should be positive, got: {}", summary.average_fps);
    }

    #[test]
    fn test_reset() {
        let mut metrics = PerformanceMetrics::new();
        
        metrics.begin_frame();
        metrics.end_frame();
        metrics.set_quality_level(2);
        
        metrics.reset();
        
        assert_eq!(metrics.total_frames(), 0);
        assert_eq!(metrics.quality_level(), 0);
    }
}
