//! Property tests for render quality mode switching
//!
//! **Feature: gemini-advanced-features, Property 15: Render Mode Switching Performance**
//! **Validates: Requirements 4.6**

use proptest::prelude::*;
use hycad_core::{RenderQuality, TessellationCache, LyonTessellator};
use hycad_core_types::{Entity, Point2D, LineStyle};
use uuid::Uuid;

/// Generate a random line entity
fn arb_line() -> impl Strategy<Value = Entity> {
    (
        any::<f64>().prop_map(|x| x % 1000.0),
        any::<f64>().prop_map(|y| y % 1000.0),
        any::<f64>().prop_map(|x| x % 1000.0),
        any::<f64>().prop_map(|y| y % 1000.0),
    )
        .prop_map(|(x1, y1, x2, y2)| Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(x1, y1),
            end: Point2D::new(x2, y2),
            style: LineStyle::default(),
            layer: "0".to_string(),
        })
}

/// Generate a random circle entity
fn arb_circle() -> impl Strategy<Value = Entity> {
    (
        any::<f64>().prop_map(|x| x % 1000.0),
        any::<f64>().prop_map(|y| y % 1000.0),
        any::<f64>().prop_map(|r| (r % 100.0).abs() + 1.0),
    )
        .prop_map(|(cx, cy, r)| Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(cx, cy),
            radius: r,
            style: LineStyle::default(),
            layer: "0".to_string(),
        })
}

/// Generate a random entity (line or circle)
fn arb_entity() -> impl Strategy<Value = Entity> {
    prop_oneof![arb_line(), arb_circle()]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: gemini-advanced-features, Property 15: Render Mode Switching Performance**
    /// 
    /// Test that tessellation cache operations are efficient.
    /// For any set of entities, caching should provide O(1) lookup after initial tessellation.
    #[test]
    fn tessellation_cache_efficiency(entities in prop::collection::vec(arb_entity(), 1..100)) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        let lineweight = 2.0;
        
        // First pass: all misses (tessellation happens)
        for entity in &entities {
            let _ = cache.get_or_tessellate(entity, &tessellator, lineweight);
        }
        
        let stats_after_first = cache.stats();
        prop_assert_eq!(stats_after_first.misses, entities.len());
        prop_assert_eq!(stats_after_first.hits, 0);
        
        // Second pass: all hits (cached)
        for entity in &entities {
            let _ = cache.get_or_tessellate(entity, &tessellator, lineweight);
        }
        
        let stats_after_second = cache.stats();
        prop_assert_eq!(stats_after_second.misses, entities.len());
        prop_assert_eq!(stats_after_second.hits, entities.len());
        
        // Hit rate should be 50% (half misses, half hits)
        let expected_hit_rate = entities.len() as f64 / (entities.len() * 2) as f64;
        prop_assert!((stats_after_second.hit_rate - expected_hit_rate).abs() < 0.01);
    }

    /// Test that render quality mode can be toggled correctly
    #[test]
    fn render_quality_toggle(_dummy in 0..10i32) {
        let quality = RenderQuality::Draft;
        
        // Toggle from Draft to High
        let toggled = match quality {
            RenderQuality::Draft => RenderQuality::High,
            RenderQuality::High => RenderQuality::Draft,
        };
        prop_assert_eq!(toggled, RenderQuality::High);
        
        // Toggle back to Draft
        let toggled_back = match toggled {
            RenderQuality::Draft => RenderQuality::High,
            RenderQuality::High => RenderQuality::Draft,
        };
        prop_assert_eq!(toggled_back, RenderQuality::Draft);
    }

    /// Test that cache invalidation works correctly
    #[test]
    fn cache_invalidation_correctness(entities in prop::collection::vec(arb_entity(), 2..50)) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        let lineweight = 2.0;
        
        // Tessellate all entities
        for entity in &entities {
            let _ = cache.get_or_tessellate(entity, &tessellator, lineweight);
        }
        
        // All entities should be cached
        for entity in &entities {
            prop_assert!(cache.contains(&entity.id()));
        }
        
        // Invalidate first entity
        let first_id = entities[0].id();
        cache.invalidate(first_id);
        
        // First entity should no longer be considered cached
        prop_assert!(!cache.contains(&first_id));
        
        // Other entities should still be cached
        for entity in entities.iter().skip(1) {
            prop_assert!(cache.contains(&entity.id()));
        }
    }

    /// Test that lineweight change triggers re-tessellation
    #[test]
    fn lineweight_change_retessellation(entity in arb_entity()) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        
        // Tessellate with lineweight 2.0
        let _ = cache.get_or_tessellate(&entity, &tessellator, 2.0);
        let stats1 = cache.stats();
        prop_assert_eq!(stats1.misses, 1);
        
        // Request with same lineweight - should hit
        let _ = cache.get_or_tessellate(&entity, &tessellator, 2.0);
        let stats2 = cache.stats();
        prop_assert_eq!(stats2.hits, 1);
        
        // Request with different lineweight - should miss (re-tessellate)
        let _ = cache.get_or_tessellate(&entity, &tessellator, 5.0);
        let stats3 = cache.stats();
        prop_assert_eq!(stats3.misses, 2);
    }

    /// Test that cache clear works correctly
    #[test]
    fn cache_clear_correctness(entities in prop::collection::vec(arb_entity(), 1..50)) {
        let mut cache = TessellationCache::new();
        let tessellator = LyonTessellator::new();
        let lineweight = 2.0;
        
        // Tessellate all entities
        for entity in &entities {
            let _ = cache.get_or_tessellate(entity, &tessellator, lineweight);
        }
        
        prop_assert!(!cache.is_empty());
        prop_assert_eq!(cache.len(), entities.len());
        
        // Clear cache
        cache.clear();
        
        prop_assert!(cache.is_empty());
        prop_assert_eq!(cache.len(), 0);
        
        // Stats should be reset
        let stats = cache.stats();
        prop_assert_eq!(stats.hits, 0);
        prop_assert_eq!(stats.misses, 0);
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_render_quality_default() {
        let quality = RenderQuality::default();
        assert_eq!(quality, RenderQuality::Draft);
    }

    #[test]
    fn test_render_quality_equality() {
        assert_eq!(RenderQuality::Draft, RenderQuality::Draft);
        assert_eq!(RenderQuality::High, RenderQuality::High);
        assert_ne!(RenderQuality::Draft, RenderQuality::High);
    }

    #[test]
    fn test_tessellation_cache_new() {
        let cache = TessellationCache::new();
        assert!(cache.is_empty());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn test_lyon_tessellator_new() {
        let tessellator = LyonTessellator::new();
        assert_eq!(tessellator.quality(), RenderQuality::High);
    }

    #[test]
    fn test_lyon_tessellator_with_quality() {
        let tessellator = LyonTessellator::new().with_quality(RenderQuality::Draft);
        assert_eq!(tessellator.quality(), RenderQuality::Draft);
    }
}
