//! Property-based tests for lazy block evaluation
//!
//! **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
//! **Validates: Requirements 1.4**

use hycad_parser::{
    EntityType, LazyBlockCache, LazyBlockStats, Point2D, PropertyValue, RawEntityData,
};
use proptest::prelude::*;
use std::collections::HashMap;

/// Create a test line entity
fn create_test_line(start: Point2D, end: Point2D, layer: &str) -> RawEntityData {
    let mut properties = HashMap::new();
    properties.insert("start".to_string(), PropertyValue::Point(start));
    properties.insert("end".to_string(), PropertyValue::Point(end));
    properties.insert("layer".to_string(), PropertyValue::String(layer.to_string()));

    RawEntityData {
        entity_type: EntityType::Line,
        properties,
    }
}

/// Create a test circle entity
fn create_test_circle(center: Point2D, radius: f64, layer: &str) -> RawEntityData {
    let mut properties = HashMap::new();
    properties.insert("center".to_string(), PropertyValue::Point(center));
    properties.insert("radius".to_string(), PropertyValue::Float(radius));
    properties.insert("layer".to_string(), PropertyValue::String(layer.to_string()));

    RawEntityData {
        entity_type: EntityType::Circle,
        properties,
    }
}

proptest! {
    /// **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
    ///
    /// *For any* block definition, entities SHALL NOT be expanded until first access.
    ///
    /// **Validates: Requirements 1.4**
    #[test]
    fn prop_block_not_expanded_until_access(
        entity_count in 1usize..=50,
        block_count in 1usize..=10
    ) {
        let mut cache = LazyBlockCache::new();
        
        // Register multiple blocks
        for i in 0..block_count {
            let entities: Vec<RawEntityData> = (0..entity_count)
                .map(|j| create_test_line(
                    Point2D::new(j as f64, 0.0),
                    Point2D::new((j + 1) as f64, 1.0),
                    "0"
                ))
                .collect();
            
            cache.register_block(format!("Block_{}", i), Point2D::origin(), entities);
        }
        
        // Verify no blocks are expanded
        for i in 0..block_count {
            prop_assert!(
                !cache.is_expanded(&format!("Block_{}", i)),
                "Block should not be expanded before access"
            );
        }
        
        // Verify stats show no expansions
        let stats = cache.get_stats();
        prop_assert_eq!(stats.expanded_blocks, 0);
        prop_assert_eq!(stats.expanded_entities, 0);
    }

    /// **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
    ///
    /// *For any* block access, only the accessed block SHALL be expanded.
    ///
    /// **Validates: Requirements 1.4**
    #[test]
    fn prop_only_accessed_block_expanded(
        entity_count in 1usize..=20,
        block_count in 2usize..=5,
        access_index in 0usize..5
    ) {
        let block_count = block_count.max(2);
        let access_index = access_index % block_count;
        
        let mut cache = LazyBlockCache::new();
        
        // Register multiple blocks
        for i in 0..block_count {
            let entities: Vec<RawEntityData> = (0..entity_count)
                .map(|j| create_test_line(
                    Point2D::new(j as f64, 0.0),
                    Point2D::new((j + 1) as f64, 1.0),
                    "0"
                ))
                .collect();
            
            cache.register_block(format!("Block_{}", i), Point2D::origin(), entities);
        }
        
        // Access only one block
        let block_name = format!("Block_{}", access_index);
        let _ = cache.get_block_entities(&block_name);
        
        // Verify only accessed block is expanded
        for i in 0..block_count {
            let name = format!("Block_{}", i);
            if i == access_index {
                prop_assert!(
                    cache.is_expanded(&name),
                    "Accessed block should be expanded"
                );
            } else {
                prop_assert!(
                    !cache.is_expanded(&name),
                    "Non-accessed block should not be expanded"
                );
            }
        }
        
        // Verify stats
        let stats = cache.get_stats();
        prop_assert_eq!(stats.expanded_blocks, 1);
    }

    /// **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
    ///
    /// *For any* repeated block access, the cached result SHALL be returned.
    ///
    /// **Validates: Requirements 1.4**
    #[test]
    fn prop_cached_result_on_repeated_access(
        entity_count in 1usize..=20,
        access_count in 2usize..=10
    ) {
        let mut cache = LazyBlockCache::new();
        
        let entities: Vec<RawEntityData> = (0..entity_count)
            .map(|j| create_test_line(
                Point2D::new(j as f64, 0.0),
                Point2D::new((j + 1) as f64, 1.0),
                "0"
            ))
            .collect();
        
        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);
        
        // Access multiple times
        for _ in 0..access_count {
            let _ = cache.get_block_entities("TestBlock");
        }
        
        // Verify cache hits
        let stats = cache.get_stats();
        prop_assert_eq!(stats.cache_misses, 1, "Should have exactly one cache miss");
        prop_assert_eq!(
            stats.cache_hits,
            access_count - 1,
            "Should have {} cache hits",
            access_count - 1
        );
    }

    /// **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
    ///
    /// *For any* block, the entity count SHALL be available without expansion.
    ///
    /// **Validates: Requirements 1.4**
    #[test]
    fn prop_entity_count_without_expansion(entity_count in 1usize..=100) {
        let mut cache = LazyBlockCache::new();
        
        let entities: Vec<RawEntityData> = (0..entity_count)
            .map(|j| create_test_line(
                Point2D::new(j as f64, 0.0),
                Point2D::new((j + 1) as f64, 1.0),
                "0"
            ))
            .collect();
        
        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);
        
        // Get entity count without expanding
        let count = cache.get_entity_count("TestBlock");
        
        prop_assert_eq!(count, Some(entity_count));
        prop_assert!(!cache.is_expanded("TestBlock"));
    }

    /// **Feature: performance-optimization, Property 3: Lazy Block Evaluation**
    ///
    /// *For any* expanded block, the entity count SHALL match the expanded entities.
    ///
    /// **Validates: Requirements 1.4**
    #[test]
    fn prop_expanded_count_matches(entity_count in 1usize..=50) {
        let mut cache = LazyBlockCache::new();
        
        let entities: Vec<RawEntityData> = (0..entity_count)
            .map(|j| create_test_line(
                Point2D::new(j as f64, 0.0),
                Point2D::new((j + 1) as f64, 1.0),
                "0"
            ))
            .collect();
        
        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);
        
        // Get expanded entities
        let expanded = cache.get_block_entities("TestBlock").unwrap();
        let pre_count = cache.get_entity_count("TestBlock").unwrap();
        
        prop_assert_eq!(
            expanded.len(),
            pre_count,
            "Expanded entity count should match pre-computed count"
        );
    }
}

#[test]
fn test_lazy_block_basic() {
    let mut cache = LazyBlockCache::new();

    let entities = vec![
        create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0), "0"),
        create_test_circle(Point2D::new(5.0, 5.0), 2.0, "0"),
    ];

    cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

    assert!(cache.has_block("TestBlock"));
    assert!(!cache.is_expanded("TestBlock"));
    assert_eq!(cache.get_entity_count("TestBlock"), Some(2));
}

#[test]
fn test_lazy_expansion_creates_entities() {
    let mut cache = LazyBlockCache::new();

    let entities = vec![
        create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0), "Layer1"),
    ];

    cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

    let expanded = cache.get_block_entities("TestBlock").unwrap();
    assert_eq!(expanded.len(), 1);

    // Verify entity properties
    match &expanded[0] {
        hycad_parser::Entity::Line { start, end, layer, .. } => {
            assert_eq!(start.x, 0.0);
            assert_eq!(start.y, 0.0);
            assert_eq!(end.x, 10.0);
            assert_eq!(end.y, 10.0);
            assert_eq!(layer, "Layer1");
        }
        _ => panic!("Expected Line entity"),
    }
}

#[test]
fn test_multiple_entity_types() {
    let mut cache = LazyBlockCache::new();

    let entities = vec![
        create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0), "0"),
        create_test_circle(Point2D::new(5.0, 5.0), 2.0, "0"),
    ];

    cache.register_block("MixedBlock".to_string(), Point2D::origin(), entities);

    let expanded = cache.get_block_entities("MixedBlock").unwrap();
    assert_eq!(expanded.len(), 2);

    // First should be line
    assert!(matches!(expanded[0], hycad_parser::Entity::Line { .. }));
    // Second should be circle
    assert!(matches!(expanded[1], hycad_parser::Entity::Circle { .. }));
}

#[test]
fn test_stats_tracking() {
    let mut cache = LazyBlockCache::new();

    // Register two blocks
    cache.register_block(
        "Block1".to_string(),
        Point2D::origin(),
        vec![create_test_line(Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0), "0")],
    );
    cache.register_block(
        "Block2".to_string(),
        Point2D::origin(),
        vec![
            create_test_line(Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0), "0"),
            create_test_line(Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0), "0"),
        ],
    );

    let stats = cache.get_stats();
    assert_eq!(stats.total_blocks, 2);
    assert_eq!(stats.total_entities, 3);
    assert_eq!(stats.expanded_blocks, 0);

    // Expand one block
    let _ = cache.get_block_entities("Block1");

    let stats = cache.get_stats();
    assert_eq!(stats.expanded_blocks, 1);
    assert_eq!(stats.expanded_entities, 1);
    assert_eq!(stats.cache_misses, 1);

    // Access again (cache hit)
    let _ = cache.get_block_entities("Block1");

    let stats = cache.get_stats();
    assert_eq!(stats.cache_hits, 1);
}
