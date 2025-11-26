//! Optimized packed instance data structures
//! 
//! This module provides memory-optimized instance data structures
//! with 16-byte alignment for efficient GPU access.

use bytemuck::{Pod, Zeroable};
use crate::gpu_tessellation::{pack_rgba8, unpack_rgba8};

/// Packed line instance with optimized memory layout
/// Total size: 32 bytes (16-byte aligned)
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackedLineInstance {
    /// Start point (8 bytes)
    pub start: [f32; 2],
    /// End point (8 bytes)
    pub end: [f32; 2],
    /// Packed RGBA8 color (4 bytes)
    pub color: u32,
    /// Line width (4 bytes)
    pub width: f32,
    /// Layer ID (2 bytes)
    pub layer_id: u16,
    /// Flags (2 bytes)
    pub flags: u16,
    /// Padding to 32 bytes (4 bytes)
    pub _padding: f32,
}

impl PackedLineInstance {
    pub fn new(
        start: [f32; 2],
        end: [f32; 2],
        color: [f32; 4],
        width: f32,
        layer_id: u16,
    ) -> Self {
        Self {
            start,
            end,
            color: pack_rgba8(color),
            width,
            layer_id,
            flags: 0,
            _padding: 0.0,
        }
    }

    pub fn with_flags(mut self, flags: u16) -> Self {
        self.flags = flags;
        self
    }

    pub fn unpack_color(&self) -> [f32; 4] {
        let (r, g, b, a) = unpack_rgba8(self.color);
        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }
}

/// Packed circle instance with optimized memory layout
/// Total size: 32 bytes (16-byte aligned)
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PackedCircleInstance {
    /// Center point (8 bytes)
    pub center: [f32; 2],
    /// Radius (4 bytes)
    pub radius: f32,
    /// Packed RGBA8 color (4 bytes)
    pub color: u32,
    /// Line width (4 bytes)
    pub width: f32,
    /// Layer ID (2 bytes)
    pub layer_id: u16,
    /// Flags (2 bytes)
    pub flags: u16,
    /// Padding to 32 bytes (8 bytes)
    pub _padding: [f32; 2],
}

impl PackedCircleInstance {
    pub fn new(
        center: [f32; 2],
        radius: f32,
        color: [f32; 4],
        width: f32,
        layer_id: u16,
    ) -> Self {
        Self {
            center,
            radius,
            color: pack_rgba8(color),
            width,
            layer_id,
            flags: 0,
            _padding: [0.0, 0.0],
        }
    }
}

/// Layer buffer range for contiguous storage
#[derive(Clone, Copy, Debug, Default)]
pub struct LayerBufferRange {
    /// Start offset in buffer (in instances)
    pub start: u32,
    /// Number of instances
    pub count: u32,
    /// Layer ID
    pub layer_id: u16,
    /// Visibility flag
    pub visible: bool,
}

impl LayerBufferRange {
    pub fn new(start: u32, count: u32, layer_id: u16) -> Self {
        Self {
            start,
            count,
            layer_id,
            visible: true,
        }
    }

    pub fn end(&self) -> u32 {
        self.start + self.count
    }
}

/// Sort instances by layer for contiguous storage
pub fn sort_by_layer<T: Clone>(
    instances: &mut [T],
    get_layer_id: impl Fn(&T) -> u16,
) -> Vec<LayerBufferRange> {
    if instances.is_empty() {
        return Vec::new();
    }

    // Sort by layer ID
    instances.sort_by_key(|inst| get_layer_id(inst));

    // Build layer ranges
    let mut ranges = Vec::new();
    let mut current_layer = get_layer_id(&instances[0]);
    let mut current_start = 0u32;

    for (i, inst) in instances.iter().enumerate() {
        let layer = get_layer_id(inst);
        if layer != current_layer {
            ranges.push(LayerBufferRange::new(
                current_start,
                i as u32 - current_start,
                current_layer,
            ));
            current_layer = layer;
            current_start = i as u32;
        }
    }

    // Add final range
    ranges.push(LayerBufferRange::new(
        current_start,
        instances.len() as u32 - current_start,
        current_layer,
    ));

    ranges
}

/// Check if instances are contiguous by layer
pub fn is_layer_contiguous<T>(instances: &[T], get_layer_id: impl Fn(&T) -> u16) -> bool {
    if instances.len() <= 1 {
        return true;
    }

    let mut seen_layers = std::collections::HashSet::new();
    let mut current_layer = get_layer_id(&instances[0]);
    seen_layers.insert(current_layer);

    for inst in instances.iter().skip(1) {
        let layer = get_layer_id(inst);
        if layer != current_layer {
            // If we've seen this layer before, it's not contiguous
            if seen_layers.contains(&layer) {
                return false;
            }
            seen_layers.insert(layer);
            current_layer = layer;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packed_line_size() {
        assert_eq!(std::mem::size_of::<PackedLineInstance>(), 32);
        assert_eq!(std::mem::align_of::<PackedLineInstance>(), 16);
    }

    #[test]
    fn test_packed_circle_size() {
        assert_eq!(std::mem::size_of::<PackedCircleInstance>(), 32);
        assert_eq!(std::mem::align_of::<PackedCircleInstance>(), 16);
    }

    #[test]
    fn test_color_roundtrip() {
        let color = [0.5, 0.25, 0.75, 1.0];
        let inst = PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], color, 1.0, 0);
        let unpacked = inst.unpack_color();
        
        // Allow for quantization error
        assert!((unpacked[0] - color[0]).abs() < 0.01);
        assert!((unpacked[1] - color[1]).abs() < 0.01);
        assert!((unpacked[2] - color[2]).abs() < 0.01);
        assert!((unpacked[3] - color[3]).abs() < 0.01);
    }

    #[test]
    fn test_layer_sorting() {
        let mut instances = vec![
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 2),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 1),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
        ];

        let ranges = sort_by_layer(&mut instances, |i| i.layer_id);
        
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0].layer_id, 0);
        assert_eq!(ranges[0].count, 2);
        assert_eq!(ranges[1].layer_id, 1);
        assert_eq!(ranges[1].count, 1);
        assert_eq!(ranges[2].layer_id, 2);
        assert_eq!(ranges[2].count, 1);
    }

    #[test]
    fn test_layer_contiguity() {
        let contiguous = vec![
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 1),
        ];
        assert!(is_layer_contiguous(&contiguous, |i| i.layer_id));

        let non_contiguous = vec![
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 1),
            PackedLineInstance::new([0.0, 0.0], [1.0, 1.0], [1.0; 4], 1.0, 0),
        ];
        assert!(!is_layer_contiguous(&non_contiguous, |i| i.layer_id));
    }
}
