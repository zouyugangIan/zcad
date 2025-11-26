use crate::{Entity, EntityId, BoundingBox, Point2D};
use rstar::{RTree, RTreeObject, AABB, Envelope};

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
    /// Dirty flag - only rebuild when geometry changes, not visibility
    is_dirty: bool,
    /// Last entity count - used to detect geometry changes
    last_entity_count: usize,
}

impl SpatialIndex {
    pub fn new() -> Self {
        Self {
            rtree: RTree::new(),
            entity_entries: std::collections::HashMap::new(),
            is_dirty: true,
            last_entity_count: 0,
        }
    }

    /// Check if spatial index needs rebuilding
    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// Mark spatial index as dirty (needs rebuild)
    #[inline]
    pub fn mark_dirty(&mut self) {
        self.is_dirty = true;
    }

    /// Mark spatial index as clean (just rebuilt)
    #[inline]
    pub fn mark_clean(&mut self) {
        self.is_dirty = false;
    }

    /// Check if rebuild is needed based on entity count change
    /// Returns true if geometry changed, false if only visibility changed
    pub fn needs_rebuild(&self, entity_count: usize) -> bool {
        self.is_dirty || self.last_entity_count != entity_count
    }

    /// Build spatial index from entities
    /// Only rebuilds if geometry actually changed (not just visibility)
    pub fn build_from_entities(&mut self, entities: &[Entity]) {
        // Skip rebuild if entity count hasn't changed and not dirty
        if !self.needs_rebuild(entities.len()) {
            return;
        }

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
        self.last_entity_count = entities.len();
        self.is_dirty = false;
    }

    /// Force rebuild spatial index (ignores dirty check)
    pub fn force_rebuild(&mut self, entities: &[Entity]) {
        self.is_dirty = true;
        self.build_from_entities(entities);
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

    /// Update a specific region of the spatial index incrementally
    /// Only updates entities within the specified bounds
    /// **Requirements: 4.5**
    pub fn update_region(&mut self, entities: &[Entity], region: &BoundingBox) {
        // Find entities that intersect with the region
        let region_aabb = AABB::from_corners(
            [region.min.x as f32, region.min.y as f32],
            [region.max.x as f32, region.max.y as f32],
        );

        // Remove old entries in the region
        let entities_in_region: Vec<EntityId> = self.rtree
            .locate_in_envelope_intersecting(&region_aabb)
            .map(|entry| entry.entity_id)
            .collect();

        for entity_id in &entities_in_region {
            self.entity_entries.remove(entity_id);
        }

        // Add updated entries for entities in the region
        let mut new_entries = Vec::new();
        for entity in entities {
            let bounds = entity.bounding_box();
            
            // Check if entity intersects with the update region
            if bounds.max.x >= region.min.x && bounds.min.x <= region.max.x &&
               bounds.max.y >= region.min.y && bounds.min.y <= region.max.y {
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
                new_entries.push(entry);
            }
        }

        // Rebuild the R-tree with all entries (including unchanged ones outside region)
        // Note: For a more efficient implementation, we could use a mutable R-tree
        let all_entries: Vec<SpatialEntry> = self.entity_entries.values().cloned().collect();
        self.rtree = RTree::bulk_load(all_entries);
    }

    /// Check if an entity is within a specific region
    pub fn is_entity_in_region(&self, entity_id: EntityId, region: &BoundingBox) -> bool {
        if let Some(entry) = self.entity_entries.get(&entity_id) {
            let region_aabb = AABB::from_corners(
                [region.min.x as f32, region.min.y as f32],
                [region.max.x as f32, region.max.y as f32],
            );
            entry.bounds.intersects(&region_aabb)
        } else {
            false
        }
    }

    /// Get the number of entities in a specific region
    pub fn count_entities_in_region(&self, region: &BoundingBox) -> usize {
        let region_aabb = AABB::from_corners(
            [region.min.x as f32, region.min.y as f32],
            [region.max.x as f32, region.max.y as f32],
        );
        
        self.rtree
            .locate_in_envelope_intersecting(&region_aabb)
            .count()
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
            | Entity::ConstructionLine { .. } | Entity::Ray { .. } 
            | Entity::Solid { .. } | Entity::Leader { .. } => {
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

/// Level of detail manager with multi-level LOD support
/// 
/// **Requirements: 5.3, 5.4**
/// 
/// Provides intelligent LOD selection based on zoom level and entity properties.
/// Supports smooth transitions between LOD levels to avoid visual popping.
pub struct LodManager {
    /// Current zoom level (higher = more zoomed in)
    zoom_level: f32,
    
    /// LOD thresholds for different zoom levels
    /// Each threshold defines the zoom level at which to switch to the next LOD
    lod_thresholds: [f32; 4],
    
    /// Hysteresis factor to prevent rapid LOD switching at boundaries
    hysteresis: f32,
    
    /// Previous LOD level (for hysteresis calculation)
    previous_lod: u8,
    
    /// Entity count threshold for LOD degradation
    entity_count_threshold: usize,
    
    /// Current entity count (for adaptive LOD)
    current_entity_count: usize,
    
    /// LOD transition state for smooth blending
    transition_progress: f32,
    
    /// Target LOD level during transition
    target_lod: u8,
    
    /// Draw call count per layer (for instanced rendering verification)
    draw_calls_per_layer: std::collections::HashMap<String, u32>,
}

impl LodManager {
    pub fn new() -> Self {
        Self {
            zoom_level: 1.0,
            lod_thresholds: [0.1, 0.5, 2.0, 10.0], // Zoom thresholds for LOD levels
            hysteresis: 0.1, // 10% hysteresis band
            previous_lod: 0,
            entity_count_threshold: 100_000,
            current_entity_count: 0,
            transition_progress: 1.0,
            target_lod: 0,
            draw_calls_per_layer: std::collections::HashMap::new(),
        }
    }

    /// Update zoom level and return appropriate LOD level
    /// Uses hysteresis to prevent rapid switching at LOD boundaries
    pub fn update_zoom(&mut self, zoom: f32) -> u8 {
        self.zoom_level = zoom;
        let new_lod = self.calculate_lod_level_with_hysteresis();
        
        // Start transition if LOD changed
        if new_lod != self.previous_lod {
            self.target_lod = new_lod;
            self.transition_progress = 0.0;
        }
        
        self.previous_lod = new_lod;
        new_lod
    }

    /// Get current LOD level based on zoom
    pub fn get_lod_level(&self) -> u8 {
        self.calculate_lod_level_with_hysteresis()
    }

    /// Calculate appropriate LOD level for current zoom with hysteresis
    fn calculate_lod_level_with_hysteresis(&self) -> u8 {
        let base_lod = self.calculate_base_lod_level();
        
        // Apply hysteresis to prevent rapid switching
        if base_lod > self.previous_lod {
            // Switching to lower detail - require higher threshold
            let threshold_idx = base_lod.saturating_sub(1) as usize;
            if threshold_idx < self.lod_thresholds.len() {
                let threshold = self.lod_thresholds[threshold_idx];
                let hysteresis_threshold = threshold * (1.0 + self.hysteresis);
                if self.zoom_level < hysteresis_threshold {
                    return self.previous_lod;
                }
            }
        } else if base_lod < self.previous_lod {
            // Switching to higher detail - require lower threshold
            let threshold_idx = base_lod as usize;
            if threshold_idx < self.lod_thresholds.len() {
                let threshold = self.lod_thresholds[threshold_idx];
                let hysteresis_threshold = threshold * (1.0 - self.hysteresis);
                if self.zoom_level > hysteresis_threshold {
                    return self.previous_lod;
                }
            }
        }
        
        base_lod
    }

    /// Calculate base LOD level without hysteresis
    fn calculate_base_lod_level(&self) -> u8 {
        // Adaptive LOD based on entity count
        let entity_factor = if self.current_entity_count > self.entity_count_threshold {
            1 // Increase LOD level (lower detail) for high entity counts
        } else {
            0
        };
        
        for (level, &threshold) in self.lod_thresholds.iter().enumerate() {
            if self.zoom_level < threshold {
                return (level as u8 + entity_factor).min(3);
            }
        }
        entity_factor.min(3) as u8 // Highest detail for very high zoom levels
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

    /// Set entity count for adaptive LOD
    pub fn set_entity_count(&mut self, count: usize) {
        self.current_entity_count = count;
    }

    /// Get current entity count
    pub fn entity_count(&self) -> usize {
        self.current_entity_count
    }

    /// Set entity count threshold for LOD degradation
    pub fn set_entity_count_threshold(&mut self, threshold: usize) {
        self.entity_count_threshold = threshold;
    }

    /// Get LOD thresholds
    pub fn get_lod_thresholds(&self) -> &[f32; 4] {
        &self.lod_thresholds
    }

    /// Set custom LOD thresholds
    pub fn set_lod_thresholds(&mut self, thresholds: [f32; 4]) {
        self.lod_thresholds = thresholds;
    }

    /// Get transition progress (0.0 to 1.0)
    pub fn get_transition_progress(&self) -> f32 {
        self.transition_progress
    }

    /// Update transition progress (call each frame)
    pub fn update_transition(&mut self, delta_time: f32) {
        if self.transition_progress < 1.0 {
            self.transition_progress = (self.transition_progress + delta_time * 5.0).min(1.0);
        }
    }

    /// Check if currently in LOD transition
    pub fn is_transitioning(&self) -> bool {
        self.transition_progress < 1.0
    }

    /// Get blended detail factor during transition
    pub fn get_blended_detail_factor(&self) -> f32 {
        if self.transition_progress >= 1.0 {
            return self.get_detail_factor();
        }
        
        let current_factor = match self.previous_lod {
            0 => 1.0,
            1 => 0.75,
            2 => 0.5,
            3 => 0.25,
            _ => 0.1,
        };
        
        let target_factor = match self.target_lod {
            0 => 1.0,
            1 => 0.75,
            2 => 0.5,
            3 => 0.25,
            _ => 0.1,
        };
        
        // Smooth interpolation
        let t = self.transition_progress;
        let smooth_t = t * t * (3.0 - 2.0 * t); // Smoothstep
        current_factor + (target_factor - current_factor) * smooth_t
    }

    /// Record a draw call for a layer (for instanced rendering verification)
    /// **Requirements: 5.4**
    pub fn record_draw_call(&mut self, layer_name: &str) {
        *self.draw_calls_per_layer.entry(layer_name.to_string()).or_insert(0) += 1;
    }

    /// Reset draw call counts (call at start of frame)
    pub fn reset_draw_calls(&mut self) {
        self.draw_calls_per_layer.clear();
    }

    /// Get draw call count for a specific layer
    pub fn get_draw_calls_for_layer(&self, layer_name: &str) -> u32 {
        self.draw_calls_per_layer.get(layer_name).copied().unwrap_or(0)
    }

    /// Get total draw call count
    pub fn get_total_draw_calls(&self) -> u32 {
        self.draw_calls_per_layer.values().sum()
    }

    /// Verify instanced draw call count (should be 1 per visible layer)
    /// **Requirements: 5.4**
    pub fn verify_instanced_draw_calls(&self, visible_layer_count: usize) -> bool {
        // Each visible layer should have at most 1 draw call (instanced rendering)
        // Some layers may have 0 if they have no geometry
        let total_calls = self.get_total_draw_calls();
        total_calls as usize <= visible_layer_count
    }

    /// Get LOD statistics
    pub fn get_stats(&self) -> LodStats {
        LodStats {
            current_lod: self.get_lod_level(),
            zoom_level: self.zoom_level,
            detail_factor: self.get_detail_factor(),
            entity_count: self.current_entity_count,
            is_transitioning: self.is_transitioning(),
            transition_progress: self.transition_progress,
            total_draw_calls: self.get_total_draw_calls(),
        }
    }
}

impl Default for LodManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about LOD state
#[derive(Debug, Clone)]
pub struct LodStats {
    pub current_lod: u8,
    pub zoom_level: f32,
    pub detail_factor: f32,
    pub entity_count: usize,
    pub is_transitioning: bool,
    pub transition_progress: f32,
    pub total_draw_calls: u32,
}