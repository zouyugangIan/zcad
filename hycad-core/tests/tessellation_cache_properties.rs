//! Property-based tests for tessellation cache
//!
//! These tests verify the correctness properties of the tessellation cache implementation.

use hycad_core::{LyonTessellator, TessellationCache};
use hycad_core_types::{Entity, LineStyle, Point2D};
use proptest::prelude::*;
use uuid::Uuid;

/// Strategy for generating random line entities
fn line_entity_strategy() -> impl Strategy<Value = Entity> {
    (
        -1000.0f64..1000.0f64,
        -1000.0f64..1000.0f64,
        -1000.0f64..1000.0f64,
        -1000.0f64..1000.0f64,
    )
        .prop_map(|(x1, y1, x2, y2)| Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(x1, y1),
            end: Point2D::new(x2, y2),
            style: LineStyle::default(),
            layer: "0".to_string(),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50))]

    /// **Feature: gemini-advanced-features, Property 14: Tessellation Cache Efficiency**
    ///
    /// For any sequence of render frames with static geometry, the tessellation function
    /// SHALL be called at most once per entity (subsequent frames use cached results).
    ///
    /// **Validates: Requirements 4.3, 4.4**
    #[test]
    fn prop_cache_efficiency_single_entity(
        entity in line_entity_strategy(),
        num_frames in 2usize..10,
        lineweight in 1.0f64..10.0f64,
    ) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        
        // Simulate multiple render frames
        for _ in 0..num_frames {
            let _mesh = cache.get_or_tessellate(&entity, &tessellator, lineweight);
        }
        
        let stats = cache.stats();
        
        // Should have exactly 1 miss (first frame) and (num_frames - 1) hits
        prop_assert_eq!(stats.misses, 1, 
            "Should have exactly 1 miss, got {}", stats.misses);
        prop_assert_eq!(stats.hits, num_frames - 1, 
            "Should have {} hits, got {}", num_frames - 1, stats.hits);
        
        // Hit rate should be (num_frames - 1) / num_frames
        let expected_hit_rate = (num_frames - 1) as f64 / num_frames as f64;
        prop_assert!((stats.hit_rate - expected_hit_rate).abs() < 0.01,
            "Expected hit rate ~{}, got {}", expected_hit_rate, stats.hit_rate);
    }

    /// **Feature: gemini-advanced-features, Property 14: Tessellation Cache Efficiency (Multiple Entities)**
    ///
    /// For multiple entities rendered over multiple frames, each entity should be
    /// tessellated exactly once.
    ///
    /// **Validates: Requirements 4.3, 4.4**
    #[test]
    fn prop_cache_efficiency_multiple_entities(
        num_entities in 2usize..10,
        num_frames in 2usize..5,
        lineweight in 1.0f64..10.0f64,
    ) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        
        // Create entities with fixed IDs
        let entities: Vec<Entity> = (0..num_entities)
            .map(|i| Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(i as f64 * 10.0, 0.0),
                end: Point2D::new(i as f64 * 10.0 + 100.0, 100.0),
                style: LineStyle::default(),
                layer: "0".to_string(),
            })
            .collect();
        
        // Simulate multiple render frames
        for _ in 0..num_frames {
            for entity in &entities {
                let _mesh = cache.get_or_tessellate(entity, &tessellator, lineweight);
            }
        }
        
        let stats = cache.stats();
        
        // Should have exactly num_entities misses (one per entity on first frame)
        prop_assert_eq!(stats.misses, num_entities,
            "Should have {} misses, got {}", num_entities, stats.misses);
        
        // Should have (num_frames - 1) * num_entities hits
        let expected_hits = (num_frames - 1) * num_entities;
        prop_assert_eq!(stats.hits, expected_hits,
            "Should have {} hits, got {}", expected_hits, stats.hits);
    }

    /// **Feature: gemini-advanced-features, Property 14: Cache Invalidation Correctness**
    ///
    /// When an entity is invalidated, the next access should re-tessellate.
    ///
    /// **Validates: Requirements 4.3, 4.4**
    #[test]
    fn prop_cache_invalidation_correctness(
        entity in line_entity_strategy(),
        lineweight in 1.0f64..10.0f64,
    ) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        let entity_id = entity.id();
        
        // First access - should miss
        let _mesh1 = cache.get_or_tessellate(&entity, &tessellator, lineweight);
        prop_assert_eq!(cache.stats().misses, 1);
        
        // Second access - should hit
        let _mesh2 = cache.get_or_tessellate(&entity, &tessellator, lineweight);
        prop_assert_eq!(cache.stats().hits, 1);
        
        // Invalidate
        cache.invalidate(entity_id);
        
        // Third access - should miss again
        let _mesh3 = cache.get_or_tessellate(&entity, &tessellator, lineweight);
        prop_assert_eq!(cache.stats().misses, 2);
    }

    /// **Feature: gemini-advanced-features, Property 14: Lineweight Change Detection**
    ///
    /// When lineweight changes, the cache should re-tessellate.
    ///
    /// **Validates: Requirements 4.3, 4.4**
    #[test]
    fn prop_lineweight_change_retessellates(
        entity in line_entity_strategy(),
        lineweight1 in 1.0f64..5.0f64,
        lineweight2 in 6.0f64..10.0f64,
    ) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        
        // First access with lineweight1
        let _mesh1 = cache.get_or_tessellate(&entity, &tessellator, lineweight1);
        prop_assert_eq!(cache.stats().misses, 1);
        
        // Second access with same lineweight - should hit
        let _mesh2 = cache.get_or_tessellate(&entity, &tessellator, lineweight1);
        prop_assert_eq!(cache.stats().hits, 1);
        
        // Third access with different lineweight - should miss
        let _mesh3 = cache.get_or_tessellate(&entity, &tessellator, lineweight2);
        prop_assert_eq!(cache.stats().misses, 2);
    }
}
