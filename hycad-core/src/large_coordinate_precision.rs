//! Large coordinate precision system
//! 
//! This module handles precision issues when rendering large CAD drawings
//! with coordinates exceeding typical f32 precision limits.

use crate::gpu_culling::{AABB, ViewFrustum};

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

/// Large coordinate precision system
pub struct LargeCoordinatePrecisionSystem {
    /// World origin offset (for RTE - Relative To Eye)
    world_origin: [f64; 2],
    /// Precision mode
    precision_mode: PrecisionMode,
    /// Coordinate range of current geometry
    coordinate_range: CoordinateRange,
}

impl LargeCoordinatePrecisionSystem {
    /// Create a new precision system
    pub fn new() -> Self {
        Self {
            world_origin: [0.0, 0.0],
            precision_mode: PrecisionMode::Standard,
            coordinate_range: CoordinateRange::default(),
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
}
