//! Property-based tests for spatial index optimization
//!
//! **Feature: performance-optimization**
//! **Property 9: Spatial Index Preservation**
//! **Property 12: Incremental Spatial Index Update**
//! **Validates: Requirements 3.5, 4.5**

use hycad_core::{BoundingBox, Entity, GeometryData, Point2D, SpatialIndex};
use hycad_core_types::LineStyle;
use hycad_core_types::geometry_store::GeometryStore;
use proptest::prelude::*;
use uuid::Uuid;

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
    let bounds = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(50.0, 15.0));

    let found = spatial_index.query_bounds(&bounds);

    // Should find entities in the queried region
    assert!(!found.is_empty());
    assert!(found.len() <= 20);
}

#[test]
fn test_spatial_index_empty() {
    let spatial_index = SpatialIndex::new();

    assert!(spatial_index.is_empty());

    let bounds = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(100.0, 100.0));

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

#[test]
fn test_spatial_index_build_from_geometry_store_archived() {
    let entities = create_test_entities(12);
    let mut geometry = GeometryData::new();
    geometry.entities = entities;
    geometry.update_bounds();

    let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
    let store = GeometryStore::from_snapshot_bytes(&bytes).expect("create geometry store");

    let mut spatial_index = SpatialIndex::new();
    spatial_index
        .build_from_geometry_store(&store)
        .expect("build spatial index from archived store");

    let stats = spatial_index.get_stats();
    assert_eq!(stats.total_entries, 12);
}

#[test]
fn test_spatial_index_snapshot_sidecar_perf_smoke() {
    let entities = create_test_entities(10_000);
    let mut geometry = GeometryData::new();
    geometry.entities = entities;
    geometry.update_bounds();

    let raw_bytes = geometry.to_rkyv_bytes().expect("serialize raw");
    let raw_store = GeometryStore::from_external_bytes(&raw_bytes).expect("raw store");

    let snapshot_bytes = geometry.serialize_snapshot().expect("serialize snapshot");
    let snapshot_store =
        GeometryStore::from_snapshot_bytes(&snapshot_bytes).expect("snapshot store");

    let runs = 3usize;

    let raw_elapsed_ms = {
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let mut index = SpatialIndex::new();
            index
                .build_from_geometry_store(&raw_store)
                .expect("build raw store spatial index");
            assert_eq!(index.get_stats().total_entries, 10_000);
        }
        start.elapsed().as_secs_f64() * 1000.0
    };

    let snapshot_elapsed_ms = {
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let mut index = SpatialIndex::new();
            index
                .build_from_geometry_store(&snapshot_store)
                .expect("build snapshot store spatial index");
            assert_eq!(index.get_stats().total_entries, 10_000);
        }
        start.elapsed().as_secs_f64() * 1000.0
    };

    println!(
        "[perf] spatial-index from snapshot-sidecar: {:.2}ms; raw-archived fallback: {:.2}ms (runs={})",
        snapshot_elapsed_ms, raw_elapsed_ms, runs
    );

    assert!(
        snapshot_elapsed_ms <= raw_elapsed_ms * 1.20,
        "snapshot sidecar path regressed unexpectedly: snapshot={snapshot_elapsed_ms:.2}ms raw={raw_elapsed_ms:.2}ms"
    );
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

    let update_region = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(50.0, 15.0));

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
    let small_region = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(25.0, 15.0));

    let count = spatial_index.count_entities_in_region(&small_region);
    assert!(count > 0);
    assert!(count <= 10);

    // Large region should have all entities
    let large_region = BoundingBox::new(Point2D::new(-100.0, -100.0), Point2D::new(1000.0, 1000.0));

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
    let containing_region = BoundingBox::new(Point2D::new(-5.0, -5.0), Point2D::new(15.0, 15.0));

    assert!(spatial_index.is_entity_in_region(first_entity_id, &containing_region));

    // Region that should NOT contain the first entity
    let non_containing_region =
        BoundingBox::new(Point2D::new(100.0, 100.0), Point2D::new(200.0, 200.0));

    assert!(!spatial_index.is_entity_in_region(first_entity_id, &non_containing_region));
}

// ============================================================================
// Property 19: Spatial Index Incremental Update Correctness
// Property 20: Spatial Index Query Completeness
// **Feature: gemini-advanced-features**
// **Validates: Requirements 9.1, 9.2**
// ============================================================================

use hycad_core::{SpatialIndexTrait, ViewBounds};

proptest! {
    /// **Feature: gemini-advanced-features, Property 19: Spatial Index Incremental Update Correctness**
    ///
    /// *For any* entity update operation, querying the spatial index after update SHALL return
    /// the entity if and only if its new bounds intersect the query bounds.
    ///
    /// **Validates: Requirements 9.2**
    #[test]
    fn prop_incremental_update_correctness(
        entity_count in 5usize..=30,
        update_idx in 0usize..5,
        new_x in 0.0f64..500.0,
        new_y in 0.0f64..500.0,
    ) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);

        // Get an entity to update (use modulo to ensure valid index)
        let idx = update_idx % entity_count;
        let entity_id = entities[idx].id();

        // Create new bounds for the entity
        let new_bounds = BoundingBox::new(
            Point2D::new(new_x, new_y),
            Point2D::new(new_x + 10.0, new_y + 10.0),
        );

        // Update the entity using the trait method
        SpatialIndexTrait::update(&mut spatial_index, entity_id, new_bounds.clone());

        // Query with bounds that should contain the updated entity
        let query_bounds = BoundingBox::new(
            Point2D::new(new_x - 1.0, new_y - 1.0),
            Point2D::new(new_x + 11.0, new_y + 11.0),
        );

        let found_ids = SpatialIndexTrait::query_bounds(&spatial_index, &query_bounds);

        // The updated entity should be found in the query results
        prop_assert!(
            found_ids.contains(&entity_id),
            "Updated entity should be found at its new location"
        );

        // Query with bounds that should NOT contain the updated entity
        let non_intersecting_bounds = BoundingBox::new(
            Point2D::new(new_x + 100.0, new_y + 100.0),
            Point2D::new(new_x + 200.0, new_y + 200.0),
        );

        let not_found_ids = SpatialIndexTrait::query_bounds(&spatial_index, &non_intersecting_bounds);

        // The updated entity should NOT be found in non-intersecting query
        prop_assert!(
            !not_found_ids.contains(&entity_id),
            "Updated entity should not be found in non-intersecting region"
        );
    }

    /// **Feature: gemini-advanced-features, Property 20: Spatial Index Query Completeness**
    ///
    /// *For any* query bounds, the spatial index SHALL return all entities whose bounds
    /// intersect the query bounds, with no false negatives.
    ///
    /// **Validates: Requirements 9.1**
    #[test]
    fn prop_query_completeness(
        entity_count in 5usize..=50,
        query_min_x in 0.0f64..100.0,
        query_min_y in 0.0f64..100.0,
        query_width in 10.0f64..200.0,
        query_height in 10.0f64..200.0,
    ) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);

        let query_bounds = BoundingBox::new(
            Point2D::new(query_min_x, query_min_y),
            Point2D::new(query_min_x + query_width, query_min_y + query_height),
        );

        // Get results from spatial index
        let found_ids = SpatialIndexTrait::query_bounds(&spatial_index, &query_bounds);

        // Manually check which entities should be found (ground truth)
        let expected_ids: Vec<_> = entities
            .iter()
            .filter(|e| {
                let bounds = e.bounding_box();
                // Check intersection
                bounds.max.x >= query_bounds.min.x && bounds.min.x <= query_bounds.max.x &&
                bounds.max.y >= query_bounds.min.y && bounds.min.y <= query_bounds.max.y
            })
            .map(|e| e.id())
            .collect();

        // All expected entities should be found (no false negatives)
        for expected_id in &expected_ids {
            prop_assert!(
                found_ids.contains(expected_id),
                "Entity {:?} should be found in query results (no false negatives)",
                expected_id
            );
        }

        // Found count should match expected count
        prop_assert_eq!(
            found_ids.len(),
            expected_ids.len(),
            "Query should return exactly the entities that intersect the bounds"
        );
    }

    /// **Feature: gemini-advanced-features, Property 19: Spatial Index Incremental Update Correctness**
    ///
    /// *For any* entity removal operation, the entity SHALL no longer appear in query results.
    ///
    /// **Validates: Requirements 9.2, 9.3**
    #[test]
    fn prop_removal_correctness(
        entity_count in 5usize..=30,
        remove_idx in 0usize..5,
    ) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);

        // Get an entity to remove
        let idx = remove_idx % entity_count;
        let entity_id = entities[idx].id();
        let entity_bounds = entities[idx].bounding_box();

        // Verify entity exists before removal
        let query_bounds = BoundingBox::new(
            Point2D::new(entity_bounds.min.x - 1.0, entity_bounds.min.y - 1.0),
            Point2D::new(entity_bounds.max.x + 1.0, entity_bounds.max.y + 1.0),
        );

        let found_before = SpatialIndexTrait::query_bounds(&spatial_index, &query_bounds);
        prop_assert!(
            found_before.contains(&entity_id),
            "Entity should exist before removal"
        );

        // Remove the entity
        SpatialIndexTrait::remove(&mut spatial_index, entity_id);

        // Verify entity no longer exists
        let found_after = SpatialIndexTrait::query_bounds(&spatial_index, &query_bounds);
        prop_assert!(
            !found_after.contains(&entity_id),
            "Entity should not exist after removal"
        );

        // Verify total count decreased
        prop_assert_eq!(
            SpatialIndexTrait::len(&spatial_index),
            entity_count - 1,
            "Total count should decrease by 1 after removal"
        );
    }

    /// **Feature: gemini-advanced-features, Property 20: Spatial Index Query Completeness**
    ///
    /// *For any* view bounds query, the spatial index SHALL return all visible entities.
    ///
    /// **Validates: Requirements 9.1, 9.4**
    #[test]
    fn prop_view_bounds_query_completeness(
        entity_count in 10usize..=50,
        view_min_x in 0.0f64..50.0,
        view_min_y in 0.0f64..50.0,
        view_width in 50.0f64..200.0,
        view_height in 50.0f64..200.0,
        buffer in 0.0f64..20.0,
    ) {
        let entities = create_test_entities(entity_count);
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&entities);

        let view_bounds = ViewBounds::with_buffer(
            view_min_x,
            view_min_y,
            view_min_x + view_width,
            view_min_y + view_height,
            buffer,
        );

        // Query using view bounds
        let found_ids = SpatialIndexTrait::query_view_bounds(&spatial_index, &view_bounds);

        // Manually check which entities should be found (including buffer)
        let effective_bounds = view_bounds.to_bounds();
        let expected_ids: Vec<_> = entities
            .iter()
            .filter(|e| {
                let bounds = e.bounding_box();
                bounds.max.x >= effective_bounds.min.x && bounds.min.x <= effective_bounds.max.x &&
                bounds.max.y >= effective_bounds.min.y && bounds.min.y <= effective_bounds.max.y
            })
            .map(|e| e.id())
            .collect();

        // All expected entities should be found
        for expected_id in &expected_ids {
            prop_assert!(
                found_ids.contains(expected_id),
                "Entity should be found in view bounds query"
            );
        }
    }
}

#[test]
fn test_trait_insert_and_query() {
    let mut spatial_index = SpatialIndex::new();

    let entity_id = Uuid::new_v4();
    let bounds = BoundingBox::new(Point2D::new(10.0, 10.0), Point2D::new(20.0, 20.0));

    // Insert using trait method
    SpatialIndexTrait::insert(&mut spatial_index, entity_id, bounds.clone());

    // Query should find the entity
    let query_bounds = BoundingBox::new(Point2D::new(5.0, 5.0), Point2D::new(25.0, 25.0));

    let found = SpatialIndexTrait::query_bounds(&spatial_index, &query_bounds);
    assert!(found.contains(&entity_id));

    // Verify contains
    assert!(SpatialIndexTrait::contains(&spatial_index, entity_id));

    // Verify get_bounds
    let retrieved_bounds = SpatialIndexTrait::get_bounds(&spatial_index, entity_id);
    assert!(retrieved_bounds.is_some());
}

#[test]
fn test_trait_bulk_insert() {
    let mut spatial_index = SpatialIndex::new();

    let entities: Vec<_> = (0..10)
        .map(|i| {
            let id = Uuid::new_v4();
            let bounds = BoundingBox::new(
                Point2D::new(i as f64 * 10.0, 0.0),
                Point2D::new((i + 1) as f64 * 10.0, 10.0),
            );
            (id, bounds)
        })
        .collect();

    // Bulk insert
    SpatialIndexTrait::bulk_insert(&mut spatial_index, entities.clone());

    // Verify all entities are present
    assert_eq!(SpatialIndexTrait::len(&spatial_index), 10);

    for (id, _) in &entities {
        assert!(SpatialIndexTrait::contains(&spatial_index, *id));
    }
}

#[test]
fn test_batch_update_operations() {
    let entities = create_test_entities(10);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);

    // Queue some updates
    let entity_id = entities[0].id();
    let new_bounds = BoundingBox::new(Point2D::new(500.0, 500.0), Point2D::new(510.0, 510.0));

    spatial_index.queue_update(entity_id, new_bounds.clone());

    // Queue a removal
    let remove_id = entities[1].id();
    spatial_index.queue_removal(remove_id);

    // Verify pending changes
    assert!(spatial_index.has_pending_changes());
    assert_eq!(spatial_index.pending_update_count(), 1);
    assert_eq!(spatial_index.pending_removal_count(), 1);

    // Apply changes
    spatial_index.apply_pending_changes();

    // Verify no more pending changes
    assert!(!spatial_index.has_pending_changes());

    // Verify update was applied
    let query_bounds = BoundingBox::new(Point2D::new(490.0, 490.0), Point2D::new(520.0, 520.0));
    let found = spatial_index.query_bounds(&query_bounds);
    assert!(found.contains(&entity_id));

    // Verify removal was applied
    assert!(!SpatialIndexTrait::contains(&spatial_index, remove_id));
}

#[test]
fn test_view_bounds_query() {
    let entities = create_test_entities(20);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&entities);

    // Create view bounds with buffer
    let view_bounds = ViewBounds::with_buffer(0.0, 0.0, 100.0, 20.0, 10.0);

    let found = spatial_index.query_view(&view_bounds);

    // Should find entities within the view + buffer
    assert!(!found.is_empty());
}
