//! Large coordinate precision system
//! 
//! This module handles precision issues when rendering large CAD drawings
//! with coordinates exceeding typical f32 precision limits.
//!
//! # Automatic Precision Mode Switching
//! 
//! The system monitors for precision issues during rendering and automatically
//! switches to higher precision modes when needed:
//! - Standard: coordinates < 1e5
//! - HighPrecision: coordinates >= 1e5 (uses RTE - Relative To Eye)
//! - DoublePrecision: coordinates >= 1e7 (uses f64 calculations)

use crate::gpu_culling::AABB;

/// Precision mode for coordinate handling
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecisionMode {
    /// Standard f32 precision (coordinates < 1e5)
    Standard,
    /// High precision with RTE (coordinates >= 1e5)
    HighPrecision,
    /// Double precision fallback (coordinates >= 1e7)
    DoublePrecision,
}

impl Default for PrecisionMode {
    fn default() -> Self {
        Self::Standard
    }
}

/// Precision issue types that can trigger automatic mode switching
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecisionIssue {
    /// Entity disappeared during zoom (likely culling precision issue)
    EntityLostOnZoom,
    /// Coordinate jitter detected (floating point precision loss)
    CoordinateJitter,
    /// Rendering artifacts detected
    RenderingArtifacts,
    /// Manual override requested
    ManualOverride,
}

/// Coordinate range of geometry
#[derive(Clone, Copy, Debug, Default)]
pub struct CoordinateRange {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl CoordinateRange {
    pub fn new(min: [f64; 2], max: [f64; 2]) -> Self {
        Self { min, max }
    }

    pub fn from_bounds(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min: [min_x, min_y],
            max: [max_x, max_y],
        }
    }

    pub fn center(&self) -> [f64; 2] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
        ]
    }

    pub fn extent(&self) -> [f64; 2] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
        ]
    }

    pub fn max_coordinate(&self) -> f64 {
        self.min[0].abs()
            .max(self.min[1].abs())
            .max(self.max[0].abs())
            .max(self.max[1].abs())
    }
}

/// Large coordinate precision system with automatic mode switching
pub struct LargeCoordinatePrecisionSystem {
    /// World origin offset (for RTE - Relative To Eye)
    world_origin: [f64; 2],
    /// Precision mode
    precision_mode: PrecisionMode,
    /// Coordinate range of current geometry
    coordinate_range: CoordinateRange,
    /// Whether automatic precision switching is enabled
    auto_switch_enabled: bool,
    /// Count of precision issues detected (for hysteresis)
    precision_issue_count: u32,
    /// Threshold for triggering automatic switch
    auto_switch_threshold: u32,
    /// Previous visible entity count (for detecting entity loss)
    prev_visible_count: Option<usize>,
    /// Manual precision mode override (if set, disables auto-switching)
    manual_override: Option<PrecisionMode>,
}

impl LargeCoordinatePrecisionSystem {
    /// Create a new precision system
    pub fn new() -> Self {
        Self {
            world_origin: [0.0, 0.0],
            precision_mode: PrecisionMode::Standard,
            coordinate_range: CoordinateRange::default(),
            auto_switch_enabled: true,
            precision_issue_count: 0,
            auto_switch_threshold: 3, // Switch after 3 consecutive issues
            prev_visible_count: None,
            manual_override: None,
        }
    }

    /// Enable or disable automatic precision mode switching
    pub fn set_auto_switch_enabled(&mut self, enabled: bool) {
        self.auto_switch_enabled = enabled;
        if !enabled {
            self.precision_issue_count = 0;
        }
    }

    /// Check if automatic precision switching is enabled
    pub fn is_auto_switch_enabled(&self) -> bool {
        self.auto_switch_enabled && self.manual_override.is_none()
    }

    /// Set manual precision mode override
    /// When set, automatic switching is disabled
    pub fn set_manual_override(&mut self, mode: Option<PrecisionMode>) {
        self.manual_override = mode;
        if let Some(m) = mode {
            self.precision_mode = m;
            self.update_world_origin_for_mode();
            log::info!("Precision mode manually set to {:?}", m);
        }
    }

    /// Get manual override if set
    pub fn manual_override(&self) -> Option<PrecisionMode> {
        self.manual_override
    }

    /// Update world origin based on current precision mode
    fn update_world_origin_for_mode(&mut self) {
        if self.precision_mode != PrecisionMode::Standard {
            self.world_origin = self.coordinate_range.center();
        } else {
            self.world_origin = [0.0, 0.0];
        }
    }

    /// Analyze geometry and determine precision mode
    pub fn analyze_geometry(&mut self, min: [f64; 2], max: [f64; 2]) {
        self.coordinate_range = CoordinateRange::new(min, max);
        
        let max_coord = self.coordinate_range.max_coordinate();
        
        // Determine precision mode based on coordinate magnitude
        self.precision_mode = if max_coord >= 1e7 {
            PrecisionMode::DoublePrecision
        } else if max_coord >= 1e5 {
            PrecisionMode::HighPrecision
        } else {
            PrecisionMode::Standard
        };

        // Set world origin to geometry center for RTE
        if self.precision_mode != PrecisionMode::Standard {
            self.world_origin = self.coordinate_range.center();
        } else {
            self.world_origin = [0.0, 0.0];
        }

        log::info!(
            "Precision analysis: max_coord={:.2e}, mode={:?}, origin=({:.2}, {:.2})",
            max_coord,
            self.precision_mode,
            self.world_origin[0],
            self.world_origin[1]
        );
    }

    /// Get world origin for RTE rendering
    pub fn world_origin(&self) -> [f64; 2] {
        self.world_origin
    }

    /// Get world origin as f32 (for shader uniforms)
    pub fn world_origin_f32(&self) -> [f32; 2] {
        [self.world_origin[0] as f32, self.world_origin[1] as f32]
    }

    /// Transform coordinates to relative coordinates
    pub fn to_relative(&self, point: [f64; 2]) -> [f32; 2] {
        [
            (point[0] - self.world_origin[0]) as f32,
            (point[1] - self.world_origin[1]) as f32,
        ]
    }

    /// Transform relative coordinates back to world coordinates
    pub fn to_world(&self, relative: [f32; 2]) -> [f64; 2] {
        [
            relative[0] as f64 + self.world_origin[0],
            relative[1] as f64 + self.world_origin[1],
        ]
    }

    /// Get current precision mode
    pub fn precision_mode(&self) -> PrecisionMode {
        self.precision_mode
    }

    /// Check if high precision culling is needed
    pub fn needs_high_precision_culling(&self) -> bool {
        self.precision_mode != PrecisionMode::Standard
    }

    /// Get coordinate range
    pub fn coordinate_range(&self) -> &CoordinateRange {
        &self.coordinate_range
    }

    /// Report a precision issue and potentially trigger automatic mode switch
    /// Returns true if the precision mode was changed
    pub fn report_precision_issue(&mut self, issue: PrecisionIssue) -> bool {
        if !self.is_auto_switch_enabled() {
            return false;
        }

        self.precision_issue_count += 1;
        log::warn!(
            "Precision issue detected: {:?} (count: {}/{})",
            issue,
            self.precision_issue_count,
            self.auto_switch_threshold
        );

        if self.precision_issue_count >= self.auto_switch_threshold {
            return self.switch_to_higher_precision(issue);
        }

        false
    }

    /// Switch to a higher precision mode
    /// Returns true if the mode was changed
    fn switch_to_higher_precision(&mut self, issue: PrecisionIssue) -> bool {
        let old_mode = self.precision_mode;
        
        let new_mode = match self.precision_mode {
            PrecisionMode::Standard => PrecisionMode::HighPrecision,
            PrecisionMode::HighPrecision => PrecisionMode::DoublePrecision,
            PrecisionMode::DoublePrecision => {
                // Already at highest precision
                log::warn!("Already at DoublePrecision mode, cannot switch higher");
                return false;
            }
        };

        self.precision_mode = new_mode;
        self.update_world_origin_for_mode();
        self.precision_issue_count = 0; // Reset counter after switch

        log::info!(
            "Automatic precision mode switch: {:?} -> {:?} (triggered by {:?})",
            old_mode,
            new_mode,
            issue
        );

        true
    }

    /// Monitor visible entity count for detecting entity loss on zoom
    /// Call this after each render with the current visible entity count
    /// Returns true if entity loss was detected and precision mode was changed
    pub fn monitor_visible_entities(&mut self, current_count: usize) -> bool {
        if !self.is_auto_switch_enabled() {
            self.prev_visible_count = Some(current_count);
            return false;
        }

        let result = if let Some(prev_count) = self.prev_visible_count {
            // Detect significant entity loss (more than 20% drop)
            if prev_count > 10 && current_count < prev_count * 8 / 10 {
                log::warn!(
                    "Entity loss detected: {} -> {} entities ({}% drop)",
                    prev_count,
                    current_count,
                    (prev_count - current_count) * 100 / prev_count
                );
                self.report_precision_issue(PrecisionIssue::EntityLostOnZoom)
            } else {
                // No issue detected, reset counter gradually
                if self.precision_issue_count > 0 {
                    self.precision_issue_count = self.precision_issue_count.saturating_sub(1);
                }
                false
            }
        } else {
            false
        };

        self.prev_visible_count = Some(current_count);
        result
    }

    /// Check for coordinate jitter by comparing two positions that should be the same
    /// Returns true if jitter was detected and precision mode was changed
    pub fn check_coordinate_jitter(&mut self, expected: [f64; 2], actual: [f32; 2]) -> bool {
        if !self.is_auto_switch_enabled() {
            return false;
        }

        // Convert actual back to f64 for comparison
        let actual_f64 = [actual[0] as f64, actual[1] as f64];
        
        // Calculate relative error
        let error_x = if expected[0].abs() > 1e-10 {
            ((expected[0] - actual_f64[0]) / expected[0]).abs()
        } else {
            (expected[0] - actual_f64[0]).abs()
        };
        
        let error_y = if expected[1].abs() > 1e-10 {
            ((expected[1] - actual_f64[1]) / expected[1]).abs()
        } else {
            (expected[1] - actual_f64[1]).abs()
        };

        // Threshold for jitter detection (0.01% relative error)
        let threshold = 1e-4;
        
        if error_x > threshold || error_y > threshold {
            log::warn!(
                "Coordinate jitter detected: expected ({:.6}, {:.6}), got ({:.6}, {:.6}), error ({:.2e}, {:.2e})",
                expected[0], expected[1],
                actual_f64[0], actual_f64[1],
                error_x, error_y
            );
            return self.report_precision_issue(PrecisionIssue::CoordinateJitter);
        }

        false
    }

    /// Reset precision issue counter (call when rendering is stable)
    pub fn reset_issue_counter(&mut self) {
        self.precision_issue_count = 0;
    }

    /// Get current precision issue count
    pub fn precision_issue_count(&self) -> u32 {
        self.precision_issue_count
    }

    /// Force switch to a specific precision mode (for testing or manual control)
    pub fn force_precision_mode(&mut self, mode: PrecisionMode) {
        self.precision_mode = mode;
        self.update_world_origin_for_mode();
        self.precision_issue_count = 0;
        log::info!("Precision mode forced to {:?}", mode);
    }
}

impl Default for LargeCoordinatePrecisionSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// High precision frustum culler using f64
pub struct HighPrecisionFrustumCuller {
    /// Frustum planes in double precision
    planes: [[f64; 4]; 4],
    /// World origin for RTE
    world_origin: [f64; 2],
}

impl HighPrecisionFrustumCuller {
    /// Create from view transform with double precision
    pub fn from_view_transform(
        translation: [f64; 2],
        scale: f64,
        viewport_width: f64,
        viewport_height: f64,
        world_origin: [f64; 2],
    ) -> Self {
        let half_width = (viewport_width / scale) * 0.5;
        let half_height = (viewport_height / scale) * 0.5;
        
        // Frustum bounds in world coordinates
        let left = -translation[0] - half_width + world_origin[0];
        let right = -translation[0] + half_width + world_origin[0];
        let bottom = -translation[1] - half_height + world_origin[1];
        let top = -translation[1] + half_height + world_origin[1];

        Self {
            planes: [
                [1.0, 0.0, -left, 0.0],   // Left plane
                [-1.0, 0.0, right, 0.0],  // Right plane
                [0.0, 1.0, -bottom, 0.0], // Bottom plane
                [0.0, -1.0, top, 0.0],    // Top plane
            ],
            world_origin,
        }
    }

    /// Test AABB intersection with high precision
    /// aabb_origin is the world origin used when creating the AABB
    pub fn intersects_aabb(&self, aabb: &AABB, aabb_origin: [f64; 2]) -> bool {
        // Convert AABB to world coordinates
        let min = [
            aabb.min[0] as f64 + aabb_origin[0],
            aabb.min[1] as f64 + aabb_origin[1],
        ];
        let max = [
            aabb.max[0] as f64 + aabb_origin[0],
            aabb.max[1] as f64 + aabb_origin[1],
        ];

        let center = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
        ];
        let extents = [
            (max[0] - min[0]) * 0.5,
            (max[1] - min[1]) * 0.5,
        ];

        for plane in &self.planes {
            let normal = [plane[0], plane[1]];
            let d = plane[2];

            let dist = normal[0] * center[0] + normal[1] * center[1] + d;
            let radius = extents[0] * normal[0].abs() + extents[1] * normal[1].abs();

            if dist < -radius {
                return false;
            }
        }
        true
    }

    /// Batch cull with high precision
    pub fn cull_batch(&self, aabbs: &[AABB], aabb_origin: [f64; 2]) -> Vec<bool> {
        aabbs
            .iter()
            .map(|aabb| self.intersects_aabb(aabb, aabb_origin))
            .collect()
    }

    /// Get the world origin used for RTE calculations
    pub fn world_origin(&self) -> [f64; 2] {
        self.world_origin
    }
}

/// Select precision mode based on coordinate range
pub fn select_precision_mode(max_coordinate: f64) -> PrecisionMode {
    if max_coordinate >= 1e7 {
        PrecisionMode::DoublePrecision
    } else if max_coordinate >= 1e5 {
        PrecisionMode::HighPrecision
    } else {
        PrecisionMode::Standard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_precision_mode_selection() {
        assert_eq!(select_precision_mode(1000.0), PrecisionMode::Standard);
        assert_eq!(select_precision_mode(1e5), PrecisionMode::HighPrecision);
        assert_eq!(select_precision_mode(1e7), PrecisionMode::DoublePrecision);
    }

    #[test]
    fn test_rte_transformation() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        system.analyze_geometry([1e6, 1e6], [1e6 + 100.0, 1e6 + 100.0]);
        
        let world_point = [1e6 + 50.0, 1e6 + 50.0];
        let relative = system.to_relative(world_point);
        let back = system.to_world(relative);
        
        // Should be close to original (within f32 precision)
        assert!((back[0] - world_point[0]).abs() < 1.0);
        assert!((back[1] - world_point[1]).abs() < 1.0);
    }

    #[test]
    fn test_high_precision_culling() {
        let culler = HighPrecisionFrustumCuller::from_view_transform(
            [0.0, 0.0],
            1.0,
            800.0,
            600.0,
            [1e6, 1e6],
        );

        // AABB at origin (relative to world_origin)
        let aabb = AABB::new(-10.0, -10.0, 10.0, 10.0);
        assert!(culler.intersects_aabb(&aabb, [1e6, 1e6]));

        // AABB far away
        let far_aabb = AABB::new(1000.0, 1000.0, 1100.0, 1100.0);
        assert!(!culler.intersects_aabb(&far_aabb, [1e6, 1e6]));
    }

    #[test]
    fn test_auto_precision_switch_on_entity_loss() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        system.analyze_geometry([0.0, 0.0], [1000.0, 1000.0]);
        
        assert_eq!(system.precision_mode(), PrecisionMode::Standard);
        
        // Simulate stable rendering
        system.monitor_visible_entities(100);
        system.monitor_visible_entities(100);
        
        // Simulate entity loss (more than 20% drop)
        // Need to trigger threshold (3 consecutive issues)
        system.monitor_visible_entities(70); // 30% drop
        assert_eq!(system.precision_issue_count(), 1);
        
        system.monitor_visible_entities(50); // More loss
        assert_eq!(system.precision_issue_count(), 2);
        
        // Third issue should trigger switch
        let switched = system.monitor_visible_entities(30);
        assert!(switched);
        assert_eq!(system.precision_mode(), PrecisionMode::HighPrecision);
    }

    #[test]
    fn test_auto_precision_switch_disabled() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        system.set_auto_switch_enabled(false);
        
        // Simulate entity loss
        system.monitor_visible_entities(100);
        system.monitor_visible_entities(10); // 90% drop
        system.monitor_visible_entities(5);
        system.monitor_visible_entities(1);
        
        // Should not switch because auto-switch is disabled
        assert_eq!(system.precision_mode(), PrecisionMode::Standard);
    }

    #[test]
    fn test_manual_override() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        
        // Set manual override
        system.set_manual_override(Some(PrecisionMode::DoublePrecision));
        assert_eq!(system.precision_mode(), PrecisionMode::DoublePrecision);
        assert!(!system.is_auto_switch_enabled());
        
        // Auto-switch should not work with manual override
        system.monitor_visible_entities(100);
        system.monitor_visible_entities(10);
        system.monitor_visible_entities(5);
        system.monitor_visible_entities(1);
        
        // Should stay at DoublePrecision
        assert_eq!(system.precision_mode(), PrecisionMode::DoublePrecision);
        
        // Clear manual override
        system.set_manual_override(None);
        assert!(system.is_auto_switch_enabled());
    }

    #[test]
    fn test_coordinate_jitter_detection() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        system.analyze_geometry([1e6, 1e6], [1e6 + 100.0, 1e6 + 100.0]);
        
        // No jitter - coordinates match well
        let expected = [1e6 + 50.0, 1e6 + 50.0];
        let actual = system.to_relative(expected);
        let back = system.to_world(actual);
        
        // This should not trigger jitter detection
        let jitter_detected = system.check_coordinate_jitter(expected, [back[0] as f32, back[1] as f32]);
        assert!(!jitter_detected);
    }

    #[test]
    fn test_precision_issue_counter_reset() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        
        // Report some issues
        system.report_precision_issue(PrecisionIssue::CoordinateJitter);
        system.report_precision_issue(PrecisionIssue::CoordinateJitter);
        assert_eq!(system.precision_issue_count(), 2);
        
        // Reset counter
        system.reset_issue_counter();
        assert_eq!(system.precision_issue_count(), 0);
    }

    #[test]
    fn test_force_precision_mode() {
        let mut system = LargeCoordinatePrecisionSystem::new();
        
        system.force_precision_mode(PrecisionMode::DoublePrecision);
        assert_eq!(system.precision_mode(), PrecisionMode::DoublePrecision);
        
        system.force_precision_mode(PrecisionMode::Standard);
        assert_eq!(system.precision_mode(), PrecisionMode::Standard);
    }
}
