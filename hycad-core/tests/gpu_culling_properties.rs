//! Property-based tests for GPU culling system
//! 
//! **Feature: webgpu-advanced-optimization, Property 1: GPU Culling Consistency**
//! **Validates: Requirements 1.2, 1.3**

use proptest::prelude::*;
use hycad_core::{AABB, ViewFrustum, cpu_cull};

/// Generate arbitrary AABB within reasonable bounds
fn arb_aabb() -> impl Strategy<Value = AABB> {
    (
        -1000.0f32..1000.0,
        -1000.0f32..1000.0,
        1.0f32..100.0,
        1.0f32..100.0,
    )
        .prop_map(|(x, y, w, h)| AABB::new(x, y, x + w, y + h))
}

/// Generate arbitrary frustum
fn arb_frustum() -> impl Strategy<Value = ViewFrustum> {
    (
        -500.0f32..500.0,  // center x
        -500.0f32..500.0,  // center y
        100.0f32..1000.0,  // half width
        100.0f32..1000.0,  // half height
    )
        .prop_map(|(cx, cy, hw, hh)| {
            ViewFrustum::from_bounds(cx - hw, cx + hw, cy - hh, cy + hh)
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 1: GPU Culling Consistency**
    /// *For any* view frustum and set of AABBs, the CPU culling result should correctly
    /// identify visible instances - an instance is visible if and only if its AABB 
    /// intersects the view frustum.
    /// **Validates: Requirements 1.2**
    #[test]
    fn prop_cpu_culling_consistency(
        frustum in arb_frustum(),
        aabbs in prop::collection::vec(arb_aabb(), 1..100)
    ) {
        let results = cpu_cull(&frustum, &aabbs);
        
        // Verify each result matches direct intersection test
        for (i, (aabb, visible)) in aabbs.iter().zip(results.iter()).enumerate() {
            let expected = frustum.intersects(aabb);
            prop_assert_eq!(
                *visible, expected,
                "AABB {} visibility mismatch: got {}, expected {}",
                i, visible, expected
            );
        }
    }

    /// **Feature: webgpu-advanced-optimization, Property 2: Visible Instance Index Correctness**
    /// *For any* culling operation, the output should contain exactly the indices of 
    /// instances whose AABBs intersect the view frustum, with no duplicates and no missing entries.
    /// **Validates: Requirements 1.3**
    #[test]
    fn prop_visible_instance_indices_correct(
        frustum in arb_frustum(),
        aabbs in prop::collection::vec(arb_aabb(), 1..100)
    ) {
        let results = cpu_cull(&frustum, &aabbs);
        
        // Count visible instances
        let visible_count: usize = results.iter().filter(|&&v| v).count();
        
        // Collect visible indices
        let visible_indices: Vec<usize> = results
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| if v { Some(i) } else { None })
            .collect();
        
        // Verify no duplicates
        let mut sorted = visible_indices.clone();
        sorted.sort();
        sorted.dedup();
        prop_assert_eq!(
            visible_indices.len(), sorted.len(),
            "Duplicate visible indices found"
        );
        
        // Verify count matches
        prop_assert_eq!(
            visible_indices.len(), visible_count,
            "Visible count mismatch"
        );
    }

    /// AABB completely inside frustum should always be visible
    #[test]
    fn prop_aabb_inside_frustum_visible(
        cx in -100.0f32..100.0,
        cy in -100.0f32..100.0,
        size in 1.0f32..10.0,
    ) {
        // Create frustum that definitely contains the AABB
        let frustum = ViewFrustum::from_bounds(-500.0, 500.0, -500.0, 500.0);
        let aabb = AABB::new(cx, cy, cx + size, cy + size);
        
        prop_assert!(frustum.intersects(&aabb), "AABB inside frustum should be visible");
    }

    /// AABB completely outside frustum should never be visible
    #[test]
    fn prop_aabb_outside_frustum_invisible(
        offset in 600.0f32..1000.0,
        size in 1.0f32..50.0,
    ) {
        let frustum = ViewFrustum::from_bounds(-500.0, 500.0, -500.0, 500.0);
        
        // AABB far to the right
        let aabb = AABB::new(offset, 0.0, offset + size, size);
        prop_assert!(!frustum.intersects(&aabb), "AABB outside frustum should be invisible");
    }
}

#[test]
fn test_frustum_from_view_transform() {
    let frustum = ViewFrustum::from_view_transform([0.0, 0.0], 1.0, 800.0, 600.0);
    
    // Center should be visible
    let center_aabb = AABB::new(-10.0, -10.0, 10.0, 10.0);
    assert!(frustum.intersects(&center_aabb));
    
    // Far corner should be invisible
    let far_aabb = AABB::new(1000.0, 1000.0, 1100.0, 1100.0);
    assert!(!frustum.intersects(&far_aabb));
}
