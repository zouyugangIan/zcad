//! Lazy block definition loading
//!
//! **Feature: performance-optimization**
//! **Requirements: 1.4**

use crate::{Entity, Point2D};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Lazy block cache for deferred block entity expansion
///
/// Block definitions are stored but their entities are not expanded
/// until first access, reducing initial parsing time.
pub struct LazyBlockCache {
    /// Raw block data (not yet expanded)
    raw_blocks: HashMap<String, RawBlockData>,
    /// Expanded block entities (cached after first access)
    expanded_cache: RwLock<HashMap<String, Arc<Vec<Entity>>>>,
    /// Statistics
    stats: RwLock<LazyBlockStats>,
}

/// Raw block data before expansion
#[derive(Debug, Clone)]
pub struct RawBlockData {
    /// Block name
    pub name: String,
    /// Base point
    pub base_point: Point2D,
    /// Number of entities in the block
    pub entity_count: usize,
    /// Whether the block has been expanded
    pub expanded: bool,
    /// Raw entity data (stored for lazy expansion)
    pub raw_entities: Vec<RawEntityData>,
}

/// Raw entity data for lazy expansion
#[derive(Debug, Clone)]
pub struct RawEntityData {
    /// Entity type identifier
    pub entity_type: EntityType,
    /// Entity properties as key-value pairs
    pub properties: HashMap<String, PropertyValue>,
}

/// Entity type for lazy loading
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityType {
    Line,
    Circle,
    Arc,
    Polyline,
    Text,
    Other,
}

/// Property value for lazy loading
#[derive(Debug, Clone)]
pub enum PropertyValue {
    Float(f64),
    Int(i64),
    String(String),
    Point(Point2D),
    Points(Vec<Point2D>),
}

/// Statistics for lazy block loading
#[derive(Debug, Clone, Default)]
pub struct LazyBlockStats {
    /// Total blocks registered
    pub total_blocks: usize,
    /// Blocks that have been expanded
    pub expanded_blocks: usize,
    /// Total entities in all blocks
    pub total_entities: usize,
    /// Entities that have been expanded
    pub expanded_entities: usize,
    /// Cache hits
    pub cache_hits: usize,
    /// Cache misses (expansions)
    pub cache_misses: usize,
}

impl LazyBlockCache {
    /// Create a new lazy block cache
    pub fn new() -> Self {
        Self {
            raw_blocks: HashMap::new(),
            expanded_cache: RwLock::new(HashMap::new()),
            stats: RwLock::new(LazyBlockStats::default()),
        }
    }

    /// Register a block for lazy loading
    pub fn register_block(
        &mut self,
        name: String,
        base_point: Point2D,
        raw_entities: Vec<RawEntityData>,
    ) {
        let entity_count = raw_entities.len();

        let raw_block = RawBlockData {
            name: name.clone(),
            base_point,
            entity_count,
            expanded: false,
            raw_entities,
        };

        self.raw_blocks.insert(name, raw_block);

        let mut stats = self.stats.write().unwrap();
        stats.total_blocks += 1;
        stats.total_entities += entity_count;
    }

    /// Get block entities, expanding lazily if needed
    pub fn get_block_entities(&self, name: &str) -> Option<Arc<Vec<Entity>>> {
        // Check cache first
        {
            let cache = self.expanded_cache.read().unwrap();
            if let Some(entities) = cache.get(name) {
                let mut stats = self.stats.write().unwrap();
                stats.cache_hits += 1;
                return Some(Arc::clone(entities));
            }
        }

        // Not in cache, need to expand
        let raw_block = self.raw_blocks.get(name)?;

        // Expand the block
        let entities = self.expand_block(raw_block);
        let entities = Arc::new(entities);

        // Store in cache
        {
            let mut cache = self.expanded_cache.write().unwrap();
            cache.insert(name.to_string(), Arc::clone(&entities));
        }

        // Update stats
        {
            let mut stats = self.stats.write().unwrap();
            stats.cache_misses += 1;
            stats.expanded_blocks += 1;
            stats.expanded_entities += raw_block.entity_count;
        }

        Some(entities)
    }

    /// Check if a block exists
    pub fn has_block(&self, name: &str) -> bool {
        self.raw_blocks.contains_key(name)
    }

    /// Check if a block has been expanded
    pub fn is_expanded(&self, name: &str) -> bool {
        let cache = self.expanded_cache.read().unwrap();
        cache.contains_key(name)
    }

    /// Get block base point
    pub fn get_base_point(&self, name: &str) -> Option<Point2D> {
        self.raw_blocks.get(name).map(|b| b.base_point)
    }

    /// Get block entity count (without expanding)
    pub fn get_entity_count(&self, name: &str) -> Option<usize> {
        self.raw_blocks.get(name).map(|b| b.entity_count)
    }

    /// Get all block names
    pub fn block_names(&self) -> Vec<String> {
        self.raw_blocks.keys().cloned().collect()
    }

    /// Get statistics
    pub fn get_stats(&self) -> LazyBlockStats {
        self.stats.read().unwrap().clone()
    }

    /// Clear the expansion cache (keeps raw blocks)
    pub fn clear_cache(&self) {
        let mut cache = self.expanded_cache.write().unwrap();
        cache.clear();

        let mut stats = self.stats.write().unwrap();
        stats.expanded_blocks = 0;
        stats.expanded_entities = 0;
        stats.cache_hits = 0;
        stats.cache_misses = 0;
    }

    /// Expand a raw block into entities
    fn expand_block(&self, raw_block: &RawBlockData) -> Vec<Entity> {
        let mut entities = Vec::with_capacity(raw_block.entity_count);

        for raw_entity in &raw_block.raw_entities {
            if let Some(entity) = self.expand_entity(raw_entity, &raw_block.base_point) {
                entities.push(entity);
            }
        }

        entities
    }

    /// Expand a single raw entity
    fn expand_entity(&self, raw: &RawEntityData, _base_point: &Point2D) -> Option<Entity> {
        use crate::LineStyle;
        use uuid::Uuid;

        match raw.entity_type {
            EntityType::Line => {
                let start = raw
                    .properties
                    .get("start")
                    .and_then(|v| {
                        if let PropertyValue::Point(p) = v {
                            Some(*p)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Point2D::origin());
                let end = raw
                    .properties
                    .get("end")
                    .and_then(|v| {
                        if let PropertyValue::Point(p) = v {
                            Some(*p)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Point2D::origin());
                let layer = raw
                    .properties
                    .get("layer")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());

                Some(Entity::Line {
                    id: Uuid::new_v4(),
                    start,
                    end,
                    style: LineStyle::default(),
                    layer,
                })
            }
            EntityType::Circle => {
                let center = raw
                    .properties
                    .get("center")
                    .and_then(|v| {
                        if let PropertyValue::Point(p) = v {
                            Some(*p)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Point2D::origin());
                let radius = raw
                    .properties
                    .get("radius")
                    .and_then(|v| {
                        if let PropertyValue::Float(r) = v {
                            Some(*r)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(1.0);
                let layer = raw
                    .properties
                    .get("layer")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());

                Some(Entity::Circle {
                    id: Uuid::new_v4(),
                    center,
                    radius,
                    style: LineStyle::default(),
                    layer,
                })
            }
            EntityType::Arc => {
                let center = raw
                    .properties
                    .get("center")
                    .and_then(|v| {
                        if let PropertyValue::Point(p) = v {
                            Some(*p)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Point2D::origin());
                let radius = raw
                    .properties
                    .get("radius")
                    .and_then(|v| {
                        if let PropertyValue::Float(r) = v {
                            Some(*r)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(1.0);
                let start_angle = raw
                    .properties
                    .get("start_angle")
                    .and_then(|v| {
                        if let PropertyValue::Float(a) = v {
                            Some(*a)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0.0);
                let end_angle = raw
                    .properties
                    .get("end_angle")
                    .and_then(|v| {
                        if let PropertyValue::Float(a) = v {
                            Some(*a)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(std::f64::consts::TAU);
                let layer = raw
                    .properties
                    .get("layer")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());

                Some(Entity::Arc {
                    id: Uuid::new_v4(),
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style: LineStyle::default(),
                    layer,
                })
            }
            EntityType::Polyline => {
                let points = raw
                    .properties
                    .get("points")
                    .and_then(|v| {
                        if let PropertyValue::Points(pts) = v {
                            Some(pts.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                let closed = raw
                    .properties
                    .get("closed")
                    .and_then(|v| {
                        if let PropertyValue::Int(c) = v {
                            Some(*c != 0)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(false);
                let layer = raw
                    .properties
                    .get("layer")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());

                if points.is_empty() {
                    return None;
                }

                let bulges = vec![0.0; points.len()]; // Default to no bulges
                Some(Entity::Polyline {
                    id: Uuid::new_v4(),
                    points,
                    bulges,
                    closed,
                    style: LineStyle::default(),
                    layer,
                })
            }
            EntityType::Text => {
                let position = raw
                    .properties
                    .get("position")
                    .and_then(|v| {
                        if let PropertyValue::Point(p) = v {
                            Some(*p)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Point2D::origin());
                let content = raw
                    .properties
                    .get("content")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_default();
                let height = raw
                    .properties
                    .get("height")
                    .and_then(|v| {
                        if let PropertyValue::Float(h) = v {
                            Some(*h)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(1.0);
                let rotation = raw
                    .properties
                    .get("rotation")
                    .and_then(|v| {
                        if let PropertyValue::Float(r) = v {
                            Some(*r)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0.0);
                let layer = raw
                    .properties
                    .get("layer")
                    .and_then(|v| {
                        if let PropertyValue::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "0".to_string());

                Some(Entity::Text {
                    id: Uuid::new_v4(),
                    position,
                    content,
                    height,
                    rotation,
                    style: LineStyle::default(),
                    layer,
                    text_style: None,
                })
            }
            EntityType::Other => None,
        }
    }
}

impl Default for LazyBlockCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_line_entity(start: Point2D, end: Point2D, layer: &str) -> RawEntityData {
        let mut properties = HashMap::new();
        properties.insert("start".to_string(), PropertyValue::Point(start));
        properties.insert("end".to_string(), PropertyValue::Point(end));
        properties.insert(
            "layer".to_string(),
            PropertyValue::String(layer.to_string()),
        );

        RawEntityData {
            entity_type: EntityType::Line,
            properties,
        }
    }

    #[test]
    fn test_lazy_block_cache_creation() {
        let cache = LazyBlockCache::new();
        assert!(cache.block_names().is_empty());
    }

    #[test]
    fn test_register_block() {
        let mut cache = LazyBlockCache::new();

        let entities = vec![
            create_test_line_entity(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0), "0"),
            create_test_line_entity(Point2D::new(10.0, 10.0), Point2D::new(20.0, 0.0), "0"),
        ];

        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

        assert!(cache.has_block("TestBlock"));
        assert_eq!(cache.get_entity_count("TestBlock"), Some(2));
        assert!(!cache.is_expanded("TestBlock"));
    }

    #[test]
    fn test_lazy_expansion() {
        let mut cache = LazyBlockCache::new();

        let entities = vec![create_test_line_entity(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0),
            "0",
        )];

        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

        // Not expanded yet
        assert!(!cache.is_expanded("TestBlock"));

        // Get entities (triggers expansion)
        let expanded = cache.get_block_entities("TestBlock");
        assert!(expanded.is_some());
        assert_eq!(expanded.unwrap().len(), 1);

        // Now expanded
        assert!(cache.is_expanded("TestBlock"));

        // Check stats
        let stats = cache.get_stats();
        assert_eq!(stats.expanded_blocks, 1);
        assert_eq!(stats.cache_misses, 1);
    }

    #[test]
    fn test_cache_hit() {
        let mut cache = LazyBlockCache::new();

        let entities = vec![create_test_line_entity(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0),
            "0",
        )];

        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

        // First access (cache miss)
        let _ = cache.get_block_entities("TestBlock");

        // Second access (cache hit)
        let _ = cache.get_block_entities("TestBlock");

        let stats = cache.get_stats();
        assert_eq!(stats.cache_hits, 1);
        assert_eq!(stats.cache_misses, 1);
    }

    #[test]
    fn test_clear_cache() {
        let mut cache = LazyBlockCache::new();

        let entities = vec![create_test_line_entity(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0),
            "0",
        )];

        cache.register_block("TestBlock".to_string(), Point2D::origin(), entities);

        // Expand
        let _ = cache.get_block_entities("TestBlock");
        assert!(cache.is_expanded("TestBlock"));

        // Clear cache
        cache.clear_cache();
        assert!(!cache.is_expanded("TestBlock"));

        // Block still exists
        assert!(cache.has_block("TestBlock"));
    }

    #[test]
    fn test_nonexistent_block() {
        let cache = LazyBlockCache::new();

        assert!(!cache.has_block("NonExistent"));
        assert!(cache.get_block_entities("NonExistent").is_none());
        assert!(cache.get_entity_count("NonExistent").is_none());
    }
}
