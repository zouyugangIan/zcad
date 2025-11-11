use crate::{Point2D, LineStyle, BoundingBox, Layer, EntityId, TextStyle};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Dimension type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DimensionType {
    Linear,
    Aligned,
    Angular,
    Radial,
    Diameter,
    Ordinate,
}

/// Geometric entity types supported by the CAD system
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Entity {
    Line {
        id: EntityId,
        start: Point2D,
        end: Point2D,
        style: LineStyle,
        layer: String,
    },
    Circle {
        id: EntityId,
        center: Point2D,
        radius: f64,
        style: LineStyle,
        layer: String,
    },
    Arc {
        id: EntityId,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    },
    Polyline {
        id: EntityId,
        points: Vec<Point2D>,
        closed: bool,
        style: LineStyle,
        layer: String,
    },
    Ellipse {
        id: EntityId,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    },
    Text {
        id: EntityId,
        position: Point2D,
        content: String,
        height: f64,
        rotation: f64,
        style: LineStyle,
        layer: String,
        text_style: Option<TextStyle>,
    },
    Point {
        id: EntityId,
        position: Point2D,
        style: LineStyle,
        layer: String,
    },
    Spline {
        id: EntityId,
        control_points: Vec<Point2D>,
        degree: i32,
        closed: bool,
        knots: Vec<f64>,
        style: LineStyle,
        layer: String,
    },
    Hatch {
        id: EntityId,
        boundary_paths: Vec<Vec<Point2D>>,
        pattern_name: String,
        solid: bool,
        style: LineStyle,
        layer: String,
    },
    Dimension {
        id: EntityId,
        dimension_type: DimensionType,
        definition_point: Point2D,
        text_midpoint: Point2D,
        text: String,
        measurement: f64,
        style: LineStyle,
        layer: String,
    },
    Insert {
        id: EntityId,
        block_name: String,
        position: Point2D,
        scale: Point2D,
        rotation: f64,
        style: LineStyle,
        layer: String,
    },
}

impl Entity {
    /// Get the unique identifier of the entity
    pub fn id(&self) -> EntityId {
        match self {
            Entity::Line { id, .. } => *id,
            Entity::Circle { id, .. } => *id,
            Entity::Arc { id, .. } => *id,
            Entity::Polyline { id, .. } => *id,
            Entity::Ellipse { id, .. } => *id,
            Entity::Text { id, .. } => *id,
            Entity::Point { id, .. } => *id,
            Entity::Spline { id, .. } => *id,
            Entity::Hatch { id, .. } => *id,
            Entity::Dimension { id, .. } => *id,
            Entity::Insert { id, .. } => *id,
        }
    }
    
    /// Get the layer name of the entity
    pub fn layer(&self) -> &str {
        match self {
            Entity::Line { layer, .. } => layer,
            Entity::Circle { layer, .. } => layer,
            Entity::Arc { layer, .. } => layer,
            Entity::Polyline { layer, .. } => layer,
            Entity::Ellipse { layer, .. } => layer,
            Entity::Text { layer, .. } => layer,
            Entity::Point { layer, .. } => layer,
            Entity::Spline { layer, .. } => layer,
            Entity::Hatch { layer, .. } => layer,
            Entity::Dimension { layer, .. } => layer,
            Entity::Insert { layer, .. } => layer,
        }
    }
    
    /// Calculate the bounding box of the entity
    pub fn bounding_box(&self) -> BoundingBox {
        match self {
            Entity::Line { start, end, .. } => {
                let min_x = start.x.min(end.x);
                let max_x = start.x.max(end.x);
                let min_y = start.y.min(end.y);
                let max_y = start.y.max(end.y);
                BoundingBox::new(
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                )
            }
            Entity::Circle { center, radius, .. } => {
                BoundingBox::new(
                    Point2D::new(center.x - radius, center.y - radius),
                    Point2D::new(center.x + radius, center.y + radius),
                )
            }
            Entity::Arc { center, radius, .. } => {
                // Simplified bounding box for arc (full circle bounds)
                BoundingBox::new(
                    Point2D::new(center.x - radius, center.y - radius),
                    Point2D::new(center.x + radius, center.y + radius),
                )
            }
            Entity::Polyline { points, .. } => {
                if points.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = points[0].x;
                let mut max_x = points[0].x;
                let mut min_y = points[0].y;
                let mut max_y = points[0].y;
                for point in points {
                    min_x = min_x.min(point.x);
                    max_x = max_x.max(point.x);
                    min_y = min_y.min(point.y);
                    max_y = max_y.max(point.y);
                }
                BoundingBox::new(
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                )
            }
            Entity::Ellipse { center, major_axis, minor_axis_ratio, .. } => {
                let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
                let minor_length = major_length * minor_axis_ratio;
                let max_radius = major_length.max(minor_length);
                BoundingBox::new(
                    Point2D::new(center.x - max_radius, center.y - max_radius),
                    Point2D::new(center.x + max_radius, center.y + max_radius),
                )
            }
            Entity::Text { position, height, content, text_style, .. } => {
                // Estimate text width based on content and style
                let char_count = content.chars().count() as f64;
                
                // Base width estimation: average character width is ~0.6 * height for normal fonts
                let avg_char_width = height * 0.6;
                
                // Adjust for font weight (bold text is wider)
                let weight_factor = if let Some(style) = text_style {
                    // Bold fonts (weight >= 700) are ~10% wider
                    if style.font_weight >= 700 {
                        1.1
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                
                let estimated_width = char_count * avg_char_width * weight_factor;
                
                // Add some padding for safety
                let padding = height * 0.2;
                
                BoundingBox::new(
                    Point2D::new(position.x - padding, position.y - padding),
                    Point2D::new(position.x + estimated_width + padding, position.y + height + padding),
                )
            }
            Entity::Point { position, .. } => {
                BoundingBox::new(*position, *position)
            }
            Entity::Spline { control_points, .. } => {
                if control_points.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = control_points[0].x;
                let mut max_x = control_points[0].x;
                let mut min_y = control_points[0].y;
                let mut max_y = control_points[0].y;
                for point in control_points {
                    min_x = min_x.min(point.x);
                    max_x = max_x.max(point.x);
                    min_y = min_y.min(point.y);
                    max_y = max_y.max(point.y);
                }
                BoundingBox::new(
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                )
            }
            Entity::Hatch { boundary_paths, .. } => {
                if boundary_paths.is_empty() {
                    return BoundingBox::new(Point2D::origin(), Point2D::origin());
                }
                let mut min_x = f64::MAX;
                let mut max_x = f64::MIN;
                let mut min_y = f64::MAX;
                let mut max_y = f64::MIN;
                for path in boundary_paths {
                    for point in path {
                        min_x = min_x.min(point.x);
                        max_x = max_x.max(point.x);
                        min_y = min_y.min(point.y);
                        max_y = max_y.max(point.y);
                    }
                }
                BoundingBox::new(
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                )
            }
            Entity::Dimension { definition_point, text_midpoint, .. } => {
                let min_x = definition_point.x.min(text_midpoint.x);
                let max_x = definition_point.x.max(text_midpoint.x);
                let min_y = definition_point.y.min(text_midpoint.y);
                let max_y = definition_point.y.max(text_midpoint.y);
                BoundingBox::new(
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                )
            }
            Entity::Insert { position, .. } => {
                // Simplified bounding box for block insert
                // In a full implementation, this would need to resolve the block definition
                let size = 10.0; // Placeholder size
                BoundingBox::new(
                    Point2D::new(position.x - size, position.y - size),
                    Point2D::new(position.x + size, position.y + size),
                )
            }
        }
    }
}

/// Block definition containing entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockDefinition {
    pub name: String,
    pub base_point: Point2D,
    pub entities: Vec<Entity>,
}

impl BlockDefinition {
    pub fn new(name: String, base_point: Point2D) -> Self {
        Self {
            name,
            base_point,
            entities: Vec::new(),
        }
    }
}

/// Complete geometry data structure containing all CAD entities and layers
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryData {
    pub entities: Vec<Entity>,
    pub layers: HashMap<String, Layer>,
    pub blocks: HashMap<String, BlockDefinition>,
    pub bounds: BoundingBox,
}

impl GeometryData {
    /// Create a new empty geometry data structure
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            layers: HashMap::new(),
            blocks: HashMap::new(),
            bounds: BoundingBox::new(Point2D::origin(), Point2D::origin()),
        }
    }
    
    /// Add an entity to the geometry data
    pub fn add_entity(&mut self, entity: Entity) {
        self.entities.push(entity);
        self.update_bounds();
    }
    
    /// Remove an entity by ID
    pub fn remove_entity(&mut self, id: EntityId) -> Option<Entity> {
        if let Some(pos) = self.entities.iter().position(|e| e.id() == id) {
            let entity = self.entities.remove(pos);
            self.update_bounds();
            Some(entity)
        } else {
            None
        }
    }
    
    /// Find an entity by ID
    pub fn find_entity(&self, id: EntityId) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id() == id)
    }
    
    /// Find a mutable entity by ID
    pub fn find_entity_mut(&mut self, id: EntityId) -> Option<&mut Entity> {
        self.entities.iter_mut().find(|e| e.id() == id)
    }
    
    /// Add a layer to the geometry data
    pub fn add_layer(&mut self, layer: Layer) {
        self.layers.insert(layer.name.clone(), layer);
    }
    
    /// Add a block definition to the geometry data
    pub fn add_block(&mut self, block: BlockDefinition) {
        self.blocks.insert(block.name.clone(), block);
    }
    
    /// Get a block definition by name
    pub fn get_block(&self, name: &str) -> Option<&BlockDefinition> {
        self.blocks.get(name)
    }
    
    /// Get entities on a specific layer
    pub fn entities_on_layer(&self, layer_name: &str) -> Vec<&Entity> {
        self.entities.iter().filter(|e| e.layer() == layer_name).collect()
    }
    
    /// Update the overall bounding box based on all entities
    pub fn update_bounds(&mut self) {
        if self.entities.is_empty() {
            self.bounds = BoundingBox::new(Point2D::origin(), Point2D::origin());
            return;
        }
        
        let first_bounds = self.entities[0].bounding_box();
        let mut min_x = first_bounds.min.x;
        let mut max_x = first_bounds.max.x;
        let mut min_y = first_bounds.min.y;
        let mut max_y = first_bounds.max.y;
        
        for entity in &self.entities[1..] {
            let bounds = entity.bounding_box();
            min_x = min_x.min(bounds.min.x);
            max_x = max_x.max(bounds.max.x);
            min_y = min_y.min(bounds.min.y);
            max_y = max_y.max(bounds.max.y);
        }
        
        self.bounds = BoundingBox::new(
            Point2D::new(min_x, min_y),
            Point2D::new(max_x, max_y),
        );
    }
}

impl Default for GeometryData {
    fn default() -> Self {
        Self::new()
    }
}

/// Represents incremental changes to geometry data for efficient updates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeometryDelta {
    pub added: Vec<Entity>,
    pub modified: Vec<(EntityId, Entity)>,
    pub removed: Vec<EntityId>,
}

impl GeometryDelta {
    /// Create a new empty geometry delta
    pub fn new() -> Self {
        Self {
            added: Vec::new(),
            modified: Vec::new(),
            removed: Vec::new(),
        }
    }
    
    /// Add an entity to the delta
    pub fn add_entity(&mut self, entity: Entity) {
        self.added.push(entity);
    }
    
    /// Mark an entity as modified
    pub fn modify_entity(&mut self, id: EntityId, entity: Entity) {
        self.modified.push((id, entity));
    }
    
    /// Mark an entity as removed
    pub fn remove_entity(&mut self, id: EntityId) {
        self.removed.push(id);
    }
    
    /// Check if the delta is empty (no changes)
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.modified.is_empty() && self.removed.is_empty()
    }
    
    /// Apply this delta to a geometry data structure
    pub fn apply_to(&self, geometry: &mut GeometryData) {
        // Add new entities
        for entity in &self.added {
            geometry.add_entity(entity.clone());
        }
        
        // Modify existing entities
        for (id, new_entity) in &self.modified {
            if let Some(entity) = geometry.find_entity_mut(*id) {
                *entity = new_entity.clone();
            }
        }
        
        // Remove entities
        for id in &self.removed {
            geometry.remove_entity(*id);
        }
        
        geometry.update_bounds();
    }
    
    /// Merge another delta into this one
    pub fn merge(&mut self, other: GeometryDelta) {
        self.added.extend(other.added);
        self.modified.extend(other.modified);
        self.removed.extend(other.removed);
    }
}

impl Default for GeometryDelta {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_entity_creation_and_id() {
        let id = Uuid::new_v4();
        let entity = Entity::Line {
            id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "default".to_string(),
        };
        
        assert_eq!(entity.id(), id);
        assert_eq!(entity.layer(), "default");
    }

    #[test]
    fn test_geometry_data_operations() {
        let mut geometry = GeometryData::new();
        assert!(geometry.entities.is_empty());
        
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(5.0, 5.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "circles".to_string(),
        };
        
        let entity_id = entity.id();
        geometry.add_entity(entity);
        
        assert_eq!(geometry.entities.len(), 1);
        assert!(geometry.find_entity(entity_id).is_some());
        
        let removed = geometry.remove_entity(entity_id);
        assert!(removed.is_some());
        assert!(geometry.entities.is_empty());
    }

    #[test]
    fn test_geometry_delta_operations() {
        let mut delta = GeometryDelta::new();
        assert!(delta.is_empty());
        
        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(5.0, 5.0),
            style: LineStyle::default(),
            layer: "lines".to_string(),
        };
        
        delta.add_entity(entity);
        assert!(!delta.is_empty());
        assert_eq!(delta.added.len(), 1);
    }

    #[test]
    fn test_bounding_box_calculations() {
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(1.0, 2.0),
            end: Point2D::new(5.0, 8.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };
        
        let bounds = line.bounding_box();
        assert_eq!(bounds.min.x, 1.0);
        assert_eq!(bounds.min.y, 2.0);
        assert_eq!(bounds.max.x, 5.0);
        assert_eq!(bounds.max.y, 8.0);
    }

    #[test]
    fn test_serialization() {
        let entity = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(10.0, 20.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "test_layer".to_string(),
        };
        
        // Test JSON serialization
        let json = serde_json::to_string(&entity).expect("Failed to serialize entity");
        let deserialized: Entity = serde_json::from_str(&json).expect("Failed to deserialize entity");
        
        assert_eq!(entity.id(), deserialized.id());
        assert_eq!(entity.layer(), deserialized.layer());
    }
    
    #[test]
    fn test_geometry_data_serialization() {
        let mut geometry = GeometryData::new();
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "lines".to_string(),
        });
        
        let json = serde_json::to_string(&geometry).expect("Failed to serialize geometry data");
        let deserialized: GeometryData = serde_json::from_str(&json).expect("Failed to deserialize geometry data");
        
        assert_eq!(geometry.entities.len(), deserialized.entities.len());
    }
}