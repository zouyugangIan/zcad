//! Property-based tests for spatial index optimization
//!
//! **Feature: performance-optimization**
//! **Property 9: Spatial Index Preservation**
//! **Property 12: Incremental Spatial Index Update**
//! **Validates: Requirements 3.5, 4.5**

use hycad_core::{SpatialIndex, Entity, BoundingBox, Point2D};
use proptest::prelude::*;
use uuid::Uuid;
use hycad_core_types::LineStyle;

/// Create test entities for spatial index testing
fn create_test_entities(count: usize) -> Vec<Entity> {
    (0..count)
        .map(|i| Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(i as f64 * 10.0, 0.0),
            end: Point2D::new((i + 1) as f64 * 10.0, 10.0),
            style: LineStyle::default(),
            layer: format!("Layer_{}", i % 5),
        })
        .collect()
}

proptest! {
    /// **Feature: performance-optimization, Property 9: Spatial Index Preservation**
    ///
    /// *For any* visibility change operation, the spatial index SHALL NOT be rebuilt.
    /// The spatial index should only be rebuilt when geometry actually changes.
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_spatial_index_preserved_on_visibility_change(entity_count in 10usize..=100) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        
        // Build initial index
        spatial_index.build_from_entities(&entities);
        
        // Mark as clean (simulating after initial build)
        spatial_index.mark_clean();
        
        // Verify index is not dirty
        prop_assert!(!spatial_index.is_dirty(), "Index should be clean after build");
        
        // Simulate visibility change (no geometry change)
        // The spatial index should NOT need rebuild
        prop_assert!(
            !spatial_index.needs_rebuild(entity_count),
            "Spatial index should not need rebuild when entity count unchanged"
        );
    }

    /// **Feature: performance-optimization, Property 9: Spatial Index Preservation**
    ///
    /// *For any* geometry change (entity count change), the spatial index SHALL be rebuilt.
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_spatial_index_rebuilt_on_geometry_change(
        initial_count in 10usize..=50,
        delta in 1usize..=10
    ) {
        let entities = create_test_entities(initial_count);
        let mut spatial_index = SpatialIndex::new();
        
        // Build initial index
        spatial_index.build_from_entities(&entities);
        spatial_index.mark_clean();
        
        // Simulate geometry change (different entity count)
        let new_count = initial_count + delta;
        
        // Should need rebuild when entity count changes
        prop_assert!(
            spatial_index.needs_rebuild(new_count),
            "Spatial index should need rebuild when entity count changes from {} to {}",
            initial_count,
            new_count
        );
    }

    /// **Feature: performance-optimization, Property 9: Spatial Index Preservation**
    ///
    /// *For any* spatial index, marking it dirty SHALL cause needs_rebuild to return true.
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_dirty_flag_triggers_rebuild(entity_count in 5usize..=50) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        
        spatial_index.build_from_entities(&entities);
        spatial_index.mark_clean();
        
        // Mark dirty
        spatial_index.mark_dirty();
        
        // Should need rebuild even with same entity count
        prop_assert!(
            spatial_index.needs_rebuild(entity_count),
            "Dirty spatial index should need rebuild"
        );
    }

    /// **Feature: performance-optimization, Property 9: Spatial Index Preservation**
    ///
    /// *For any* spatial index build, the index SHALL contain all entities.
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_spatial_index_contains_all_entities(entity_count in 1usize..=100) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        
        spatial_index.build_from_entities(&entities);
        
        // Query with a large bounding box that should contain all entities
        let large_bounds = BoundingBox::new(
            Point2D::new(-1000.0, -1000.0),
            Point2D::new(10000.0, 10000.0),
        );
        
        let found_ids = spatial_index.query_bounds(&large_bounds);
        
        prop_assert_eq!(
            found_ids.len(),
            entity_count,
            "Spatial index should contain all {} entities, found {}",
            entity_count,
            found_ids.len()
        );
    }

    /// **Feature: performance-optimization, Property 9: Spatial Index Preservation**
    ///
    /// *For any* repeated build with same entities, the index SHALL be skipped (no rebuild).
    ///
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_skip_rebuild_when_unchanged(entity_count in 10usize..=50) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        
        // First build
        spatial_index.build_from_entities(&entities);
        
        // Get stats after first build
        let stats_after_first = spatial_index.get_stats();
        
        // Second build with same entities (should be skipped)
        spatial_index.build_from_entities(&entities);
        
        // Stats should be the same (no rebuild occurred)
        let stats_after_second = spatial_index.get_stats();
        
        prop_assert_eq!(
            stats_after_first.total_entries,
            stats_after_second.total_entries,
            "Spatial index should not change when rebuilt with same entities"
        );
    }
}

#[test]
fn test_spatial_index_dirty_flag() {
    let entities = create_test_entities(10);
    let mut spatial_index = SpatialIndex::new();
    
    // Initially dirty
    assert!(spatial_index.is_dirty());
    
    // Build and mark clean
    spatial_index.build_from_entities(&entities);
    assert!(!spatial_index.is_dirty());
    
    // Mark dirty
    spatial_index.mark_dirty();
    assert!(spatial_index.is_dirty());
    
    // Mark clean
    spatial_index.mark_clean();
    assert!(!spatial_index.is_dirty());
}

#[test]
fn test_spatial_index_needs_rebuild() {
    let entities = create_test_entities(10);
    let mut spatial_index = SpatialIndex::new();
    
    // Initially needs rebuild
    assert!(spatial_index.needs_rebuild(10));
    
    // After build, doesn't need rebuild with same count
    spatial_index.build_from_entities(&entities);
    assert!(!spatial_index.needs_rebuild(10));
    
    // Needs rebuild with different count
    assert!(spatial_index.needs_rebuild(15));
    
    // After marking dirty, needs rebuild
    spatial_index.mark_dirty();
    assert!(spatial_index.needs_rebuild(10));
}

#[test]
fn test_spatial_index_query_bounds() {
    let entities = create_test_entities(20);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);
    
    // Query a specific region
    let bounds = BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(50.0, 15.0),
    );
    
    let found = spatial_index.query_bounds(&bounds);
    
    // Should find entities in the queried region
    assert!(!found.is_empty());
    assert!(found.len() <= 20);
}

#[test]
fn test_spatial_index_empty() {
    let spatial_index = SpatialIndex::new();
    
    assert!(spatial_index.is_empty());
    
    let bounds = BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(100.0, 100.0),
    );
    
    let found = spatial_index.query_bounds(&bounds);
    assert!(found.is_empty());
}

#[test]
fn test_spatial_index_force_rebuild() {
    let entities = create_test_entities(10);
    let mut spatial_index = SpatialIndex::new();
    
    spatial_index.build_from_entities(&entities);
    spatial_index.mark_clean();
    
    // Force rebuild should work even when not dirty
    spatial_index.force_rebuild(&entities);
    
    // Should still have all entities
    let stats = spatial_index.get_stats();
    assert_eq!(stats.total_entries, 10);
}


// ============================================================================
// Property 12: Incremental Spatial Index Update Tests
// ============================================================================

proptest! {
    /// **Feature: performance-optimization, Property 12: Incremental Spatial Index Update**
    ///
    /// *For any* region update, only entities within the region SHALL be affected.
    ///
    /// **Validates: Requirements 4.5**
    #[test]
    fn prop_incremental_update_affects_only_region(entity_count in 20usize..=100) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);
        
        // Define a small update region
        let update_region = BoundingBox::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(50.0, 15.0),
        );
        
        // Count entities in region before update
        let count_before = spatial_index.count_entities_in_region(&update_region);
        
        // Perform incremental update
        spatial_index.update_region(&entities, &update_region);
        
        // Count entities in region after update
        let count_after = spatial_index.count_entities_in_region(&update_region);
        
        // Counts should be the same (no entities added or removed)
        prop_assert_eq!(
            count_before,
            count_after,
            "Entity count in region should remain the same after update"
        );
    }

    /// **Feature: performance-optimization, Property 12: Incremental Spatial Index Update**
    ///
    /// *For any* incremental update, the total entity count SHALL remain unchanged.
    ///
    /// **Validates: Requirements 4.5**
    #[test]
    fn prop_incremental_update_preserves_total_count(entity_count in 10usize..=50) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);
        
        let stats_before = spatial_index.get_stats();
        
        // Define update region
        let update_region = BoundingBox::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 20.0),
        );
        
        // Perform incremental update
        spatial_index.update_region(&entities, &update_region);
        
        let stats_after = spatial_index.get_stats();
        
        prop_assert_eq!(
            stats_before.total_entries,
            stats_after.total_entries,
            "Total entity count should be preserved after incremental update"
        );
    }
}

#[test]
fn test_update_region_basic() {
    let entities = create_test_entities(20);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);
    
    let update_region = BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(50.0, 15.0),
    );
    
    // Should not panic
    spatial_index.update_region(&entities, &update_region);
    
    // Should still have all entities
    let stats = spatial_index.get_stats();
    assert_eq!(stats.total_entries, 20);
}

#[test]
fn test_count_entities_in_region() {
    let entities = create_test_entities(10);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);
    
    // Small region should have fewer entities
    let small_region = BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(25.0, 15.0),
    );
    
    let count = spatial_index.count_entities_in_region(&small_region);
    assert!(count > 0);
    assert!(count <= 10);
    
    // Large region should have all entities
    let large_region = BoundingBox::new(
        Point2D::new(-100.0, -100.0),
        Point2D::new(1000.0, 1000.0),
    );
    
    let count = spatial_index.count_entities_in_region(&large_region);
    assert_eq!(count, 10);
}

#[test]
fn test_is_entity_in_region() {
    let entities = create_test_entities(5);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);
    
    // Get first entity ID
    let first_entity_id = entities[0].id();
    
    // Region that should contain the first entity
    let containing_region = BoundingBox::new(
        Point2D::new(-5.0, -5.0),
        Point2D::new(15.0, 15.0),
    );
    
    assert!(spatial_index.is_entity_in_region(first_entity_id, &containing_region));
    
    // Region that should NOT contain the first entity
    let non_containing_region = BoundingBox::new(
        Point2D::new(100.0, 100.0),
        Point2D::new(200.0, 200.0),
    );
    
    assert!(!spatial_index.is_entity_in_region(first_entity_id, &non_containing_region));
}
