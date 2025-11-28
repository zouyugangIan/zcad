//! Property-based tests for packed instance data structures
//! 
//! **Feature: webgpu-advanced-optimization, Properties 9-11**
//! **Validates: Requirements 5.1, 5.2, 5.3**

use proptest::prelude::*;
use hycad_core::{PackedLineInstance, PackedCircleInstance, sort_by_layer, is_layer_contiguous};
use hycad_core::{pack_rgba8, unpack_rgba8};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 9: Memory Alignment Invariant**
    /// *For any* instance data structure, the size should be a multiple of 16 bytes
    /// to ensure optimal GPU memory access patterns.
    /// **Validates: Requirements 5.1**
    #[test]
    fn prop_packed_line_instance_alignment(
        start_x in -1000.0f32..1000.0,
        start_y in -1000.0f32..1000.0,
        end_x in -1000.0f32..1000.0,
        end_y in -1000.0f32..1000.0,
        r in 0.0f32..1.0,
        g in 0.0f32..1.0,
        b in 0.0f32..1.0,
        width in 0.5f32..10.0,
        layer_id in 0u16..1000,
    ) {
        let instance = PackedLineInstance::new(
            [start_x, start_y],
            [end_x, end_y],
            [r, g, b, 1.0],
            width,
            layer_id,
        );
        
        // Size should be 32 bytes (multiple of 16)
        let size = std::mem::size_of_val(&instance);
        prop_assert_eq!(size, 32, "PackedLineInstance size should be 32 bytes");
        prop_assert!(size % 16 == 0, "Size should be multiple of 16");
        
        // Alignment should be 16 bytes
        let align = std::mem::align_of_val(&instance);
        prop_assert!(align >= 16, "Alignment should be at least 16 bytes");
    }

    /// **Feature: webgpu-advanced-optimization, Property 10: Color Packing Round-Trip**
    /// *For any* RGBA color (r, g, b, a) where each component is in [0, 255],
    /// packing to u32 and unpacking should return the original color values.
    /// **Validates: Requirements 5.2**
    #[test]
    fn prop_color_pack_unpack_roundtrip(
        r in 0u8..=255u8,
        g in 0u8..=255u8,
        b in 0u8..=255u8,
        a in 0u8..=255u8,
    ) {
        let color = [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ];
        
        let packed = pack_rgba8(color);
        let (r2, g2, b2, a2) = unpack_rgba8(packed);
        
        // Allow for rounding error (±1)
        prop_assert!((r as i16 - r2 as i16).abs() <= 1, "Red mismatch: {} vs {}", r, r2);
        prop_assert!((g as i16 - g2 as i16).abs() <= 1, "Green mismatch: {} vs {}", g, g2);
        prop_assert!((b as i16 - b2 as i16).abs() <= 1, "Blue mismatch: {} vs {}", b, b2);
        prop_assert!((a as i16 - a2 as i16).abs() <= 1, "Alpha mismatch: {} vs {}", a, a2);
    }

    /// **Feature: webgpu-advanced-optimization, Property 11: Layer Buffer Contiguity**
    /// *For any* layer, all instances belonging to that layer should be stored
    /// contiguously in the instance buffer, enabling efficient range-based rendering.
    /// **Validates: Requirements 5.3**
    #[test]
    fn prop_layer_sorting_produces_contiguous_layout(
        layer_ids in prop::collection::vec(0u16..10, 1..100),
    ) {
        // Create instances with random layer IDs
        let mut instances: Vec<PackedLineInstance> = layer_ids
            .iter()
            .map(|&layer_id| {
                PackedLineInstance::new(
                    [0.0, 0.0],
                    [1.0, 1.0],
                    [1.0, 1.0, 1.0, 1.0],
                    1.0,
                    layer_id,
                )
            })
            .collect();
        
        // Sort by layer
        let ranges = sort_by_layer(&mut instances, |i| i.layer_id);
        
        // Verify contiguity
        prop_assert!(
            is_layer_contiguous(&instances, |i| i.layer_id),
            "Instances should be contiguous by layer after sorting"
        );
        
        // Verify ranges cover all instances
        let total_count: u32 = ranges.iter().map(|r| r.count).sum();
        prop_assert_eq!(
            total_count as usize,
            instances.len(),
            "Ranges should cover all instances"
        );
        
        // Verify each range has correct layer ID
        for range in &ranges {
            for i in range.start..range.end() {
                prop_assert_eq!(
                    instances[i as usize].layer_id,
                    range.layer_id,
                    "Instance at {} should have layer_id {}",
                    i, range.layer_id
                );
            }
        }
    }

    /// Circle instance should also be properly aligned
    #[test]
    fn prop_packed_circle_instance_alignment(
        cx in -1000.0f32..1000.0,
        cy in -1000.0f32..1000.0,
        radius in 1.0f32..500.0,
        r in 0.0f32..1.0,
        g in 0.0f32..1.0,
        b in 0.0f32..1.0,
        width in 0.5f32..10.0,
        layer_id in 0u16..1000,
    ) {
        let instance = PackedCircleInstance::new(
            [cx, cy],
            radius,
            [r, g, b, 1.0],
            width,
            layer_id,
        );
        
        // Size should be 32 bytes (multiple of 16)
        let size = std::mem::size_of_val(&instance);
        prop_assert_eq!(size, 32, "PackedCircleInstance size should be 32 bytes");
        prop_assert!(size % 16 == 0, "Size should be multiple of 16");
    }
}

#[test]
fn test_packed_instance_sizes() {
    assert_eq!(std::mem::size_of::<PackedLineInstance>(), 32);
    assert_eq!(std::mem::size_of::<PackedCircleInstance>(), 32);
    assert_eq!(std::mem::align_of::<PackedLineInstance>(), 16);
    assert_eq!(std::mem::align_of::<PackedCircleInstance>(), 16);
}

#[test]
fn test_color_packing_basic() {
    let color = [1.0, 0.5, 0.25, 1.0];
    let packed = pack_rgba8(color);
    let (r, g, b, a) = unpack_rgba8(packed);
    
    assert_eq!(r, 255);
    assert!((g as i16 - 127).abs() <= 1);
    assert!((b as i16 - 63).abs() <= 1);
    assert_eq!(a, 255);
}
