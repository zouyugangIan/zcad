//! Adaptive quality system
//!
//! This module implements dynamic quality adjustment based on frame time
//! to maintain smooth performance across different hardware.

use std::collections::VecDeque;

/// GPU tier classification
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuTier {
    /// Integrated GPU, mobile
    Low,
    /// Mid-range discrete GPU
    Medium,
    /// High-end GPU
    High,
}

impl Default for GpuTier {
    fn default() -> Self {
        Self::Medium
    }
}

/// Adaptive quality system for dynamic performance adjustment
pub struct AdaptiveQualitySystem {
    /// Frame time history (ring buffer)
    frame_times: VecDeque<f32>,
    /// Maximum history size
    max_history: usize,
    /// Current quality level (0.0 - 1.0)
    quality_level: f32,
    /// Target frame time (16.67ms for 60fps)
    target_frame_time: f32,
    /// High frame time threshold (triggers quality decrease)
    high_threshold: f32,
    /// Low frame time threshold (allows quality increase)
    low_threshold: f32,
    /// GPU capabilities
    gpu_tier: GpuTier,
    /// Quality adjustment rate
    adjustment_rate: f32,
}

impl AdaptiveQualitySystem {
    /// Create a new adaptive quality system
    pub fn new(gpu_tier: GpuTier) -> Self {
        Self {
            frame_times: VecDeque::with_capacity(60),
            max_history: 60,
            quality_level: match gpu_tier {
                GpuTier::Low => 0.5,
                GpuTier::Medium => 0.75,
                GpuTier::High => 1.0,
            },
            target_frame_time: 16.67,
            high_threshold: 16.0,
            low_threshold: 8.0,
            gpu_tier,
            adjustment_rate: 0.05,
        }
    }

    /// Create with specific initial quality (for testing)
    pub fn new_with_quality(quality: f32) -> Self {
        let mut system = Self::new(GpuTier::Medium);
        system.quality_level = quality.clamp(0.0, 1.0);
        system
    }

    /// Record frame time
    pub fn record_frame_time(&mut self, frame_time_ms: f32) {
        if self.frame_times.len() >= self.max_history {
            self.frame_times.pop_front();
        }
        self.frame_times.push_back(frame_time_ms);

        // Adjust quality based on recent performance
        self.adjust_quality();
    }

    /// Adjust quality based on frame time history
    fn adjust_quality(&mut self) {
        if self.frame_times.len() < 5 {
            return; // Need enough samples
        }

        // Calculate average of recent frames
        let recent: Vec<_> = self.frame_times.iter().rev().take(10).collect();
        let avg: f32 = recent.iter().copied().sum::<f32>() / recent.len() as f32;

        // Calculate how far we are from target frame time
        let deviation = avg / self.target_frame_time;

        if avg > self.high_threshold || deviation > 1.2 {
            // Decrease quality - scale adjustment by how far over target we are
            let scale = (deviation - 1.0).clamp(0.0, 2.0);
            self.quality_level =
                (self.quality_level - self.adjustment_rate * (1.0 + scale)).max(0.1);
        } else if avg < self.low_threshold && self.quality_level < 1.0 {
            // Increase quality
            self.quality_level = (self.quality_level + self.adjustment_rate * 0.5).min(1.0);
        }
    }

    /// Get target frame time in milliseconds
    pub fn target_frame_time(&self) -> f32 {
        self.target_frame_time
    }

    /// Set target frame time (e.g., 16.67 for 60fps, 33.33 for 30fps)
    pub fn set_target_frame_time(&mut self, target_ms: f32) {
        self.target_frame_time = target_ms.max(1.0);
        // Adjust thresholds based on new target
        self.high_threshold = target_ms * 0.95;
        self.low_threshold = target_ms * 0.5;
    }

    /// Get current quality level
    pub fn quality_level(&self) -> f32 {
        self.quality_level
    }

    /// Get recommended tessellation segments based on quality
    pub fn tessellation_segments(&self) -> u32 {
        let base = match self.gpu_tier {
            GpuTier::Low => 16,
            GpuTier::Medium => 32,
            GpuTier::High => 64,
        };
        ((base as f32 * self.quality_level) as u32).max(4)
    }

    /// Check if feature should be enabled based on GPU tier
    pub fn is_feature_enabled(&self, feature: &str) -> bool {
        match feature {
            "gpu_culling" => self.gpu_tier != GpuTier::Low,
            "compute_tessellation" => self.gpu_tier != GpuTier::Low,
            "render_bundles" => true, // Available on all tiers
            "msaa" => self.gpu_tier != GpuTier::Low,
            "high_precision" => true, // Always available
            _ => true,
        }
    }

    /// Get GPU tier
    pub fn gpu_tier(&self) -> GpuTier {
        self.gpu_tier
    }

    /// Get average frame time
    pub fn average_frame_time(&self) -> f32 {
        if self.frame_times.is_empty() {
            return 0.0;
        }
        self.frame_times.iter().sum::<f32>() / self.frame_times.len() as f32
    }

    /// Get frame time variance
    pub fn frame_time_variance(&self) -> f32 {
        if self.frame_times.len() < 2 {
            return 0.0;
        }
        let avg = self.average_frame_time();
        let variance: f32 = self
            .frame_times
            .iter()
            .map(|t| (t - avg).powi(2))
            .sum::<f32>()
            / self.frame_times.len() as f32;
        variance.sqrt()
    }

    /// Reset quality to default for GPU tier
    pub fn reset(&mut self) {
        self.quality_level = match self.gpu_tier {
            GpuTier::Low => 0.5,
            GpuTier::Medium => 0.75,
            GpuTier::High => 1.0,
        };
        self.frame_times.clear();
    }

    /// Set quality level directly (for testing/debugging)
    pub fn set_quality_level(&mut self, level: f32) {
        self.quality_level = level.clamp(0.0, 1.0);
    }
}

/// Detect GPU tier from adapter info
pub fn detect_gpu_tier(adapter_info: &wgpu::AdapterInfo) -> GpuTier {
    let name = adapter_info.name.to_lowercase();
    let device_type = adapter_info.device_type;

    // Check device type first
    match device_type {
        wgpu::DeviceType::IntegratedGpu => {
            // Some integrated GPUs are quite capable
            if name.contains("iris") || name.contains("vega") {
                return GpuTier::Medium;
            }
            return GpuTier::Low;
        }
        wgpu::DeviceType::DiscreteGpu => {
            // Check for high-end GPUs
            if name.contains("rtx 30")
                || name.contains("rtx 40")
                || name.contains("rx 6")
                || name.contains("rx 7")
                || name.contains("arc a7")
            {
                return GpuTier::High;
            }
            // Mid-range discrete
            return GpuTier::Medium;
        }
        wgpu::DeviceType::VirtualGpu => GpuTier::Low,
        wgpu::DeviceType::Cpu => GpuTier::Low,
        _ => GpuTier::Medium,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quality_decrease_on_high_frame_time() {
        let mut system = AdaptiveQualitySystem::new_with_quality(0.8);
        let initial = system.quality_level();

        // Record high frame times
        for _ in 0..10 {
            system.record_frame_time(25.0); // Above 16ms threshold
        }

        assert!(system.quality_level() < initial);
    }

    #[test]
    fn test_quality_increase_on_low_frame_time() {
        let mut system = AdaptiveQualitySystem::new_with_quality(0.5);
        let initial = system.quality_level();

        // Record low frame times
        for _ in 0..10 {
            system.record_frame_time(5.0); // Below 8ms threshold
        }

        assert!(system.quality_level() > initial);
    }

    #[test]
    fn test_feature_gating() {
        let low_tier = AdaptiveQualitySystem::new(GpuTier::Low);
        let high_tier = AdaptiveQualitySystem::new(GpuTier::High);

        assert!(!low_tier.is_feature_enabled("gpu_culling"));
        assert!(high_tier.is_feature_enabled("gpu_culling"));

        assert!(!low_tier.is_feature_enabled("compute_tessellation"));
        assert!(high_tier.is_feature_enabled("compute_tessellation"));
    }

    #[test]
    fn test_tessellation_segments() {
        let low = AdaptiveQualitySystem::new(GpuTier::Low);
        let high = AdaptiveQualitySystem::new(GpuTier::High);

        assert!(low.tessellation_segments() < high.tessellation_segments());
    }
}
