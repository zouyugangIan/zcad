//! Property-based tests for persistent buffer manager
//! 
//! **Feature: webgpu-advanced-optimization, Property 5: Dirty Region Coverage**
//! **Validates: Requirements 3.2, 3.3**

use proptest::prelude::*;
use hycad_core::{DirtyRegion, is_covered_by};

/// Generate arbitrary dirty region within buffer bounds
#[cfg(test)]
fn arb_dirty_region(max_offset: u64, max_size: u64) -> impl Strategy<Value = DirtyRegion> {
    (0..max_offset, 1..max_size).prop_map(|(offset, size)| DirtyRegion::new(offset, size))
}

// Use the function in a test to avoid dead_code warning
#[test]
fn test_arb_dirty_region_generates_valid_regions() {
    use proptest::test_runner::TestRunner;
    use proptest::strategy::ValueTree;
    let mut runner = TestRunner::default();
    let strategy = arb_dirty_region(1000, 100);
    for _ in 0..10 {
        let region = strategy.new_tree(&mut runner).unwrap().current();
        assert!(region.size > 0);
    }
}

/// Generate a write operation (offset, size)
fn arb_write(buffer_size: u64) -> impl Strategy<Value = (u64, u64)> {
    (0..buffer_size).prop_flat_map(move |offset| {
        let max_size = (buffer_size - offset).max(1);
        (Just(offset), 1..=max_size)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: webgpu-advanced-optimization, Property 5: Dirty Region Coverage**
    /// *For any* sequence of buffer modifications, the union of dirty regions should 
    /// completely cover all modified bytes, ensuring no data is lost during flush.
    /// **Validates: Requirements 3.2, 3.3**
    #[test]
    fn prop_dirty_regions_cover_all_writes(
        writes in prop::collection::vec(arb_write(1000), 1..50)
    ) {
        let mut dirty_regions = Vec::new();
        
        // Simulate marking dirty regions for each write
        for (offset, size) in &writes {
            dirty_regions.push(DirtyRegion::new(*offset, *size));
        }
        
        // Verify each write is covered by dirty regions
        for (offset, size) in &writes {
            prop_assert!(
                is_covered_by(&dirty_regions, *offset, *size),
                "Write at offset {} size {} not covered by dirty regions",
                offset, size
            );
        }
    }

    /// **Feature: webgpu-advanced-optimization, Property 6: Adjacent Dirty Region Merging**
    /// *For any* two dirty regions where (region1.offset + region1.size >= region2.offset), 
    /// the merge operation should produce a single region covering both, reducing transfer count.
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_adjacent_regions_merge_correctly(
        offset1 in 0u64..500,
        size1 in 1u64..100,
        gap in 0u64..10,  // Small gap or overlap
    ) {
        let r1 = DirtyRegion::new(offset1, size1);
        let offset2 = offset1 + size1 - gap.min(size1 - 1);  // Ensure overlap or adjacency
        let size2 = 50u64;
        let r2 = DirtyRegion::new(offset2, size2);
        
        if r1.overlaps_or_adjacent(&r2) {
            let merged = r1.merge(&r2);
            
            // Merged region should cover both original regions
            prop_assert!(
                merged.offset <= r1.offset,
                "Merged offset {} should be <= r1 offset {}",
                merged.offset, r1.offset
            );
            prop_assert!(
                merged.end() >= r1.end(),
                "Merged end {} should be >= r1 end {}",
                merged.end(), r1.end()
            );
            prop_assert!(
                merged.offset <= r2.offset,
                "Merged offset {} should be <= r2 offset {}",
                merged.offset, r2.offset
            );
            prop_assert!(
                merged.end() >= r2.end(),
                "Merged end {} should be >= r2 end {}",
                merged.end(), r2.end()
            );
        }
    }

    /// Non-overlapping regions should not be merged
    #[test]
    fn prop_non_overlapping_regions_not_adjacent(
        offset1 in 0u64..100,
        size1 in 1u64..50,
        gap in 2u64..100,  // Guaranteed gap
    ) {
        let r1 = DirtyRegion::new(offset1, size1);
        let r2 = DirtyRegion::new(offset1 + size1 + gap, 50);
        
        prop_assert!(
            !r1.overlaps_or_adjacent(&r2),
            "Regions with gap {} should not be adjacent",
            gap
        );
    }

    /// Dirty region end calculation is correct
    #[test]
    fn prop_dirty_region_end_correct(
        offset in 0u64..1000,
        size in 1u64..1000,
    ) {
        let region = DirtyRegion::new(offset, size);
        prop_assert_eq!(region.end(), offset + size);
    }

    /// Coverage check handles empty regions correctly
    #[test]
    fn prop_coverage_empty_regions(
        offset in 0u64..1000,
        size in 1u64..100,
    ) {
        let empty_regions: Vec<DirtyRegion> = Vec::new();
        prop_assert!(
            !is_covered_by(&empty_regions, offset, size),
            "Empty regions should not cover anything"
        );
    }

    /// Single region covers itself
    #[test]
    fn prop_single_region_covers_itself(
        offset in 0u64..1000,
        size in 1u64..100,
    ) {
        let regions = vec![DirtyRegion::new(offset, size)];
        prop_assert!(
            is_covered_by(&regions, offset, size),
            "Region should cover itself"
        );
    }

    /// Partial coverage detection
    #[test]
    fn prop_partial_coverage_detected(
        offset in 10u64..100,
        size in 20u64..50,
    ) {
        // Create region that only covers part of the range
        let regions = vec![DirtyRegion::new(offset, size / 2)];
        
        // Full range should not be covered
        prop_assert!(
            !is_covered_by(&regions, offset, size),
            "Partial region should not cover full range"
        );
        
        // Partial range should be covered
        prop_assert!(
            is_covered_by(&regions, offset, size / 2),
            "Partial region should cover its own range"
        );
    }
}

#[test]
fn test_dirty_region_basic() {
    let r1 = DirtyRegion::new(0, 10);
    let r2 = DirtyRegion::new(10, 10);
    
    assert!(r1.overlaps_or_adjacent(&r2));
    
    let merged = r1.merge(&r2);
    assert_eq!(merged.offset, 0);
    assert_eq!(merged.size, 20);
}

#[test]
fn test_coverage_multiple_regions() {
    let regions = vec![
        DirtyRegion::new(0, 10),
        DirtyRegion::new(10, 10),
        DirtyRegion::new(20, 10),
    ];
    
    assert!(is_covered_by(&regions, 0, 30));
    assert!(is_covered_by(&regions, 5, 20));
    assert!(!is_covered_by(&regions, 0, 35));
}
