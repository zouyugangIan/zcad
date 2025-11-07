use crate::{GeometryDelta, EntityId, BoundingBox, Point2D};
use crate::vertex::{LineInstance, CircleInstance};
use std::collections::{HashMap, HashSet};

/// Tracks changes for incremental rendering
#[derive(Debug, Clone)]
pub struct RenderChange {
    pub added_entities: HashSet<EntityId>,
    pub modified_entities: HashSet<EntityId>,
    pub removed_entities: HashSet<EntityId>,
    pub affected_bounds: Option<BoundingBox>,
}

impl RenderChange {
    pub fn new() -> Self {
        Self {
            added_entities: HashSet::new(),
            modified_entities: HashSet::new(),
            removed_entities: HashSet::new(),
            affected_bounds: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.added_entities.is_empty() && 
        self.modified_entities.is_empty() && 
        self.removed_entities.is_empty()
    }

    pub fn merge(&mut self, other: RenderChange) {
        self.added_entities.extend(other.added_entities);
        self.modified_entities.extend(other.modified_entities);
        self.removed_entities.extend(other.removed_entities);
        
        // Merge bounds
        if let Some(other_bounds) = other.affected_bounds {
            if let Some(current_bounds) = &mut self.affected_bounds {
                // Expand current bounds to include other bounds
                current_bounds.min.x = current_bounds.min.x.min(other_bounds.min.x);
                current_bounds.min.y = current_bounds.min.y.min(other_bounds.min.y);
                current_bounds.max.x = current_bounds.max.x.max(other_bounds.max.x);
                current_bounds.max.y = current_bounds.max.y.max(other_bounds.max.y);
            } else {
                self.affected_bounds = Some(other_bounds);
            }
        }
    }

    pub fn clear(&mut self) {
        self.added_entities.clear();
        self.modified_entities.clear();
        self.removed_entities.clear();
        self.affected_bounds = None;
    }
}

/// Manages incremental rendering updates
pub struct IncrementalRenderer {
    // Track dirty regions that need re-rendering
    dirty_regions: Vec<BoundingBox>,
    
    // Cache of rendered instances by entity ID
    line_instance_cache: HashMap<EntityId, LineInstance>,
    circle_instance_cache: HashMap<EntityId, CircleInstance>,
    
    // Track which entities are currently visible
    visible_entities: HashSet<EntityId>,
    
    // Pending changes to apply
    pending_changes: RenderChange,
    
    // Performance settings
    max_dirty_regions: usize,
    dirty_region_merge_threshold: f64,
}

impl IncrementalRenderer {
    pub fn new() -> Self {
        Self {
            dirty_regions: Vec::new(),
            line_instance_cache: HashMap::new(),
            circle_instance_cache: HashMap::new(),
            visible_entities: HashSet::new(),
            pending_changes: RenderChange::new(),
            max_dirty_regions: 100,
            dirty_region_merge_threshold: 50.0, // Merge regions if they're close
        }
    }

    /// Apply geometry delta and track changes
    pub fn apply_delta(&mut self, delta: &GeometryDelta) -> RenderChange {
        let mut change = RenderChange::new();

        // Track added entities
        for entity in &delta.added {
            let entity_id = entity.id();
            change.added_entities.insert(entity_id);
            self.add_dirty_region(entity.bounding_box());
        }

        // Track modified entities
        for (entity_id, entity) in &delta.modified {
            change.modified_entities.insert(*entity_id);
            self.add_dirty_region(entity.bounding_box());
            
            // Also mark old location as dirty if we have it cached
            if let Some(old_line) = self.line_instance_cache.get(entity_id) {
                let old_bounds = self.line_instance_bounds(old_line);
                self.add_dirty_region(old_bounds);
            }
            if let Some(old_circle) = self.circle_instance_cache.get(entity_id) {
                let old_bounds = self.circle_instance_bounds(old_circle);
                self.add_dirty_region(old_bounds);
            }
        }

        // Track removed entities
        for entity_id in &delta.removed {
            change.removed_entities.insert(*entity_id);
            
            // Mark old location as dirty
            if let Some(old_line) = self.line_instance_cache.remove(entity_id) {
                let old_bounds = self.line_instance_bounds(&old_line);
                self.add_dirty_region(old_bounds);
            }
            if let Some(old_circle) = self.circle_instance_cache.remove(entity_id) {
                let old_bounds = self.circle_instance_bounds(&old_circle);
                self.add_dirty_region(old_bounds);
            }
            
            self.visible_entities.remove(entity_id);
        }

        // Calculate affected bounds
        if !self.dirty_regions.is_empty() {
            change.affected_bounds = Some(self.calculate_combined_bounds());
        }

        self.pending_changes.merge(change.clone());
        change
    }

    /// Update instance cache
    pub fn update_instance_cache(&mut self, 
                                line_instances: &[(EntityId, LineInstance)],
                                circle_instances: &[(EntityId, CircleInstance)]) {
        // Update line instance cache
        for (entity_id, instance) in line_instances {
            self.line_instance_cache.insert(*entity_id, *instance);
            self.visible_entities.insert(*entity_id);
        }

        // Update circle instance cache
        for (entity_id, instance) in circle_instances {
            self.circle_instance_cache.insert(*entity_id, *instance);
            self.visible_entities.insert(*entity_id);
        }
    }

    /// Get entities that need re-rendering in a specific region
    pub fn get_entities_in_region(&self, region: &BoundingBox) -> Vec<EntityId> {
        let mut entities = Vec::new();

        // Check line instances
        for (entity_id, instance) in &self.line_instance_cache {
            let bounds = self.line_instance_bounds(instance);
            if self.bounds_intersect(&bounds, region) {
                entities.push(*entity_id);
            }
        }

        // Check circle instances
        for (entity_id, instance) in &self.circle_instance_cache {
            let bounds = self.circle_instance_bounds(instance);
            if self.bounds_intersect(&bounds, region) {
                entities.push(*entity_id);
            }
        }

        entities
    }

    /// Check if incremental rendering should be used
    pub fn should_use_incremental(&self, viewport_bounds: &BoundingBox) -> bool {
        if self.pending_changes.is_empty() {
            return false;
        }

        // Use incremental rendering if changes affect less than 25% of viewport
        if let Some(affected_bounds) = &self.pending_changes.affected_bounds {
            let affected_area = affected_bounds.width() * affected_bounds.height();
            let viewport_area = viewport_bounds.width() * viewport_bounds.height();
            
            affected_area < viewport_area * 0.25
        } else {
            false
        }
    }

    /// Get dirty regions for partial re-rendering
    pub fn get_dirty_regions(&self) -> &[BoundingBox] {
        &self.dirty_regions
    }

    /// Clear dirty regions after rendering
    pub fn clear_dirty_regions(&mut self) {
        self.dirty_regions.clear();
        self.pending_changes.clear();
    }

    /// Get statistics about incremental rendering
    pub fn get_stats(&self) -> IncrementalRenderStats {
        IncrementalRenderStats {
            cached_line_instances: self.line_instance_cache.len(),
            cached_circle_instances: self.circle_instance_cache.len(),
            visible_entities: self.visible_entities.len(),
            dirty_regions: self.dirty_regions.len(),
            pending_added: self.pending_changes.added_entities.len(),
            pending_modified: self.pending_changes.modified_entities.len(),
            pending_removed: self.pending_changes.removed_entities.len(),
        }
    }

    /// Add a dirty region, merging with nearby regions if needed
    fn add_dirty_region(&mut self, bounds: BoundingBox) {
        // Try to merge with existing regions
        let mut merge_index = None;
        for (i, existing_region) in self.dirty_regions.iter().enumerate() {
            if self.should_merge_regions(existing_region, &bounds) {
                merge_index = Some(i);
                break;
            }
        }

        if let Some(index) = merge_index {
            let existing_region = &self.dirty_regions[index];
            let merged_bounds = self.merge_bounds(existing_region, &bounds);
            self.dirty_regions[index] = merged_bounds;
        } else {
            self.dirty_regions.push(bounds);
        }

        // Limit number of dirty regions to prevent performance issues
        if self.dirty_regions.len() > self.max_dirty_regions {
            self.merge_all_dirty_regions();
        }
    }

    /// Check if two regions should be merged
    fn should_merge_regions(&self, region1: &BoundingBox, region2: &BoundingBox) -> bool {
        let distance = self.bounds_distance(region1, region2);
        distance < self.dirty_region_merge_threshold
    }

    /// Calculate distance between two bounding boxes
    fn bounds_distance(&self, bounds1: &BoundingBox, bounds2: &BoundingBox) -> f64 {
        let dx = if bounds1.max.x < bounds2.min.x {
            bounds2.min.x - bounds1.max.x
        } else if bounds2.max.x < bounds1.min.x {
            bounds1.min.x - bounds2.max.x
        } else {
            0.0
        };

        let dy = if bounds1.max.y < bounds2.min.y {
            bounds2.min.y - bounds1.max.y
        } else if bounds2.max.y < bounds1.min.y {
            bounds1.min.y - bounds2.max.y
        } else {
            0.0
        };

        (dx * dx + dy * dy).sqrt()
    }

    /// Merge two bounding boxes
    fn merge_bounds(&self, bounds1: &BoundingBox, bounds2: &BoundingBox) -> BoundingBox {
        BoundingBox::new(
            Point2D::new(
                bounds1.min.x.min(bounds2.min.x),
                bounds1.min.y.min(bounds2.min.y),
            ),
            Point2D::new(
                bounds1.max.x.max(bounds2.max.x),
                bounds1.max.y.max(bounds2.max.y),
            ),
        )
    }

    /// Merge all dirty regions into one
    fn merge_all_dirty_regions(&mut self) {
        if self.dirty_regions.is_empty() {
            return;
        }

        let combined = self.calculate_combined_bounds();
        self.dirty_regions.clear();
        self.dirty_regions.push(combined);
    }

    /// Calculate combined bounds of all dirty regions
    fn calculate_combined_bounds(&self) -> BoundingBox {
        if self.dirty_regions.is_empty() {
            return BoundingBox::new(Point2D::origin(), Point2D::origin());
        }

        let mut combined = self.dirty_regions[0].clone();
        for region in &self.dirty_regions[1..] {
            combined = self.merge_bounds(&combined, region);
        }
        combined
    }

    /// Check if two bounding boxes intersect
    fn bounds_intersect(&self, bounds1: &BoundingBox, bounds2: &BoundingBox) -> bool {
        bounds1.min.x <= bounds2.max.x && bounds1.max.x >= bounds2.min.x &&
        bounds1.min.y <= bounds2.max.y && bounds1.max.y >= bounds2.min.y
    }

    /// Calculate bounding box for a line instance
    fn line_instance_bounds(&self, instance: &LineInstance) -> BoundingBox {
        let start = instance.start;
        let end = instance.end;
        let half_width = instance.width * 0.5;

        BoundingBox::new(
            Point2D::new(
                (start[0].min(end[0]) - half_width) as f64,
                (start[1].min(end[1]) - half_width) as f64,
            ),
            Point2D::new(
                (start[0].max(end[0]) + half_width) as f64,
                (start[1].max(end[1]) + half_width) as f64,
            ),
        )
    }

    /// Calculate bounding box for a circle instance
    fn circle_instance_bounds(&self, instance: &CircleInstance) -> BoundingBox {
        let center = instance.center;
        let radius = instance.radius + instance.width * 0.5;

        BoundingBox::new(
            Point2D::new(
                (center[0] - radius) as f64,
                (center[1] - radius) as f64,
            ),
            Point2D::new(
                (center[0] + radius) as f64,
                (center[1] + radius) as f64,
            ),
        )
    }

    /// Clear all cached data
    pub fn clear(&mut self) {
        self.dirty_regions.clear();
        self.line_instance_cache.clear();
        self.circle_instance_cache.clear();
        self.visible_entities.clear();
        self.pending_changes.clear();
    }
}

/// Statistics about incremental rendering
#[derive(Debug, Clone)]
pub struct IncrementalRenderStats {
    pub cached_line_instances: usize,
    pub cached_circle_instances: usize,
    pub visible_entities: usize,
    pub dirty_regions: usize,
    pub pending_added: usize,
    pub pending_modified: usize,
    pub pending_removed: usize,
}

impl Default for IncrementalRenderer {
    fn default() -> Self {
        Self::new()
    }
}