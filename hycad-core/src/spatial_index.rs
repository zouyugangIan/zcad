use crate::{Entity, EntityId, BoundingBox, Point2D};
use rstar::{RTree, RTreeObject, AABB};

/// Spatial index entry for R-tree
#[derive(Debug, Clone)]
pub struct SpatialEntry {
    pub entity_id: EntityId,
    pub bounds: AABB<[f32; 2]>,
    pub lod_level: u8, // Level of detail (0 = highest detail)
}

impl RTreeObject for SpatialEntry {
    type Envelope = AABB<[f32; 2]>;

    fn envelope(&self) -> Self::Envelope {
        self.bounds
    }
}

/// Spatial index for efficient geometry queries
pub struct SpatialIndex {
    rtree: RTree<SpatialEntry>,
    entity_entries: std::collections::HashMap<EntityId, SpatialEntry>,
}

impl SpatialIndex {
    pub fn new() -> Self {
        Self {
            rtree: RTree::new(),
            entity_entries: std::collections::HashMap::new(),
        }
    }

    /// Build spatial index from entities
    pub fn build_from_entities(&mut self, entities: &[Entity]) {
        let mut entries = Vec::new();
        self.entity_entries.clear();

        for entity in entities {
            let bounds = entity.bounding_box();
            let lod_level = self.calculate_lod_level(entity, &bounds);
            
            let aabb = AABB::from_corners(
                [bounds.min.x as f32, bounds.min.y as f32],
                [bounds.max.x as f32, bounds.max.y as f32],
            );

            let entry = SpatialEntry {
                entity_id: entity.id(),
                bounds: aabb,
                lod_level,
            };

            self.entity_entries.insert(entity.id(), entry.clone());
            entries.push(entry);
        }

        self.rtree = RTree::bulk_load(entries);
    }

    /// Query entities within a bounding box
    pub fn query_bounds(&self, bounds: &BoundingBox) -> Vec<EntityId> {
        let query_aabb = AABB::from_corners(
            [bounds.min.x as f32, bounds.min.y as f32],
            [bounds.max.x as f32, bounds.max.y as f32],
        );

        self.rtree
            .locate_in_envelope_intersecting(&query_aabb)
            .map(|entry| entry.entity_id)
            .collect()
    }

    /// Query entities within a bounding box with LOD filtering
    pub fn query_bounds_with_lod(&self, bounds: &BoundingBox, max_lod_level: u8) -> Vec<EntityId> {
        let query_aabb = AABB::from_corners(
            [bounds.min.x as f32, bounds.min.y as f32],
            [bounds.max.x as f32, bounds.max.y as f32],
        );

        self.rtree
            .locate_in_envelope_intersecting(&query_aabb)
            .filter(|entry| entry.lod_level <= max_lod_level)
            .map(|entry| entry.entity_id)
            .collect()
    }

    /// Query entities within a radius of a point (using bounding box approximation)
    pub fn query_radius(&self, center: Point2D, radius: f64) -> Vec<EntityId> {
        let bounds = BoundingBox::new(
            Point2D::new(center.x - radius, center.y - radius),
            Point2D::new(center.x + radius, center.y + radius),
        );
        self.query_bounds(&bounds)
    }

    /// Get the LOD level for an entity
    pub fn get_lod_level(&self, entity_id: EntityId) -> Option<u8> {
        self.entity_entries.get(&entity_id).map(|entry| entry.lod_level)
    }

    /// Update an entity in the spatial index
    pub fn update_entity(&mut self, entity: &Entity) {
        let entity_id = entity.id();
        
        // Remove old entry if it exists
        if let Some(_old_entry) = self.entity_entries.remove(&entity_id) {
            // Note: RTree doesn't support efficient removal, so we'll rebuild when needed
            // For now, we'll mark this as needing a rebuild
        }

        // Add new entry
        let bounds = entity.bounding_box();
        let lod_level = self.calculate_lod_level(entity, &bounds);
        
        let aabb = AABB::from_corners(
            [bounds.min.x as f32, bounds.min.y as f32],
            [bounds.max.x as f32, bounds.max.y as f32],
        );

        let entry = SpatialEntry {
            entity_id,
            bounds: aabb,
            lod_level,
        };

        self.entity_entries.insert(entity_id, entry);
        // Mark for rebuild - in a real implementation, we'd use a more efficient update strategy
    }

    /// Remove an entity from the spatial index
    pub fn remove_entity(&mut self, entity_id: EntityId) {
        self.entity_entries.remove(&entity_id);
        // Mark for rebuild - in a real implementation, we'd use a more efficient update strategy
    }

    /// Get statistics about the spatial index
    pub fn get_stats(&self) -> SpatialIndexStats {
        let total_entries = self.rtree.size();
        let mut lod_counts = [0; 8]; // Support up to 8 LOD levels

        for entry in self.entity_entries.values() {
            if (entry.lod_level as usize) < lod_counts.len() {
                lod_counts[entry.lod_level as usize] += 1;
            }
        }

        SpatialIndexStats {
            total_entries,
            lod_counts,
        }
    }

    /// Calculate LOD level based on entity properties
    fn calculate_lod_level(&self, entity: &Entity, bounds: &BoundingBox) -> u8 {
        let size = bounds.width().max(bounds.height());
        
        // Simple LOD calculation based on entity size
        match entity {
            Entity::Line { .. } => {
                if size < 1.0 { 3 }      // Very small lines - high LOD
                else if size < 10.0 { 2 } // Small lines - medium LOD
                else if size < 100.0 { 1 } // Medium lines - low LOD
                else { 0 }               // Large lines - full detail
            }
            Entity::Circle { radius, .. } => {
                if *radius < 1.0 { 3 }      // Very small circles
                else if *radius < 10.0 { 2 } // Small circles
                else if *radius < 100.0 { 1 } // Medium circles
                else { 0 }                  // Large circles
            }
            Entity::Arc { radius, .. } => {
                if *radius < 1.0 { 3 }      // Very small arcs
                else if *radius < 10.0 { 2 } // Small arcs
                else if *radius < 100.0 { 1 } // Medium arcs
                else { 0 }                  // Large arcs
            }
            // Handle new entity types with default LOD
            Entity::Polyline { .. } | Entity::Ellipse { .. } | Entity::Text { .. } | Entity::Point { .. }
            | Entity::Spline { .. } | Entity::Hatch { .. } | Entity::Dimension { .. } | Entity::Insert { .. }
            | Entity::ConstructionLine { .. } | Entity::Ray { .. } => {
                if size < 10.0 { 2 } else { 1 }
            }
        }
    }

    /// Clear the spatial index
    pub fn clear(&mut self) {
        self.rtree = RTree::new();
        self.entity_entries.clear();
    }

    /// Check if the index is empty
    pub fn is_empty(&self) -> bool {
        self.rtree.size() == 0
    }
}

/// Statistics about the spatial index
#[derive(Debug, Clone)]
pub struct SpatialIndexStats {
    pub total_entries: usize,
    pub lod_counts: [usize; 8], // Count of entities at each LOD level
}

impl Default for SpatialIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Level of detail manager
pub struct LodManager {
    /// Current zoom level (higher = more zoomed in)
    zoom_level: f32,
    
    /// LOD thresholds for different zoom levels
    lod_thresholds: [f32; 4],
}

impl LodManager {
    pub fn new() -> Self {
        Self {
            zoom_level: 1.0,
            lod_thresholds: [0.1, 0.5, 2.0, 10.0], // Zoom thresholds for LOD levels
        }
    }

    /// Update zoom level and return appropriate LOD level
    pub fn update_zoom(&mut self, zoom: f32) -> u8 {
        self.zoom_level = zoom;
        self.calculate_lod_level()
    }

    /// Get current LOD level based on zoom
    pub fn get_lod_level(&self) -> u8 {
        self.calculate_lod_level()
    }

    /// Calculate appropriate LOD level for current zoom
    fn calculate_lod_level(&self) -> u8 {
        for (level, &threshold) in self.lod_thresholds.iter().enumerate() {
            if self.zoom_level < threshold {
                return level as u8;
            }
        }
        0 // Highest detail for very high zoom levels
    }

    /// Check if an entity should be rendered at current LOD
    pub fn should_render(&self, entity_lod: u8) -> bool {
        entity_lod <= self.get_lod_level()
    }

    /// Get detail factor for rendering (0.0 to 1.0)
    pub fn get_detail_factor(&self) -> f32 {
        let lod_level = self.get_lod_level();
        match lod_level {
            0 => 1.0,   // Full detail
            1 => 0.75,  // High detail
            2 => 0.5,   // Medium detail
            3 => 0.25,  // Low detail
            _ => 0.1,   // Minimal detail
        }
    }
}

impl Default for LodManager {
    fn default() -> Self {
        Self::new()
    }
}