use crate::{Entity, EntityId, Point2D, BoundingBox, Color, LineType};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Selection mode types (AutoCAD-style)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    /// Window selection: left-to-right, entities must be fully enclosed
    Window,
    /// Crossing selection: right-to-left, entities touching or enclosed
    Crossing,
    /// Fence selection: polyline crossing entities
    Fence,
    /// Polygon window selection: polygon boundary, fully enclosed
    PolygonWindow,
    /// Polygon crossing selection: polygon boundary, touching or enclosed
    PolygonCrossing,
    /// Circle selection: circular boundary
    Circle,
    /// Single point selection
    Point,
}

/// Selection filter criteria
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionFilter {
    /// Filter by layer names (None = all layers)
    pub layers: Option<HashSet<String>>,
    /// Filter by entity types (None = all types)
    pub entity_types: Option<HashSet<EntityType>>,
    /// Filter by colors (None = all colors)
    pub colors: Option<HashSet<Color>>,
    /// Filter by line types (None = all line types)
    pub line_types: Option<HashSet<LineType>>,
}

impl SelectionFilter {
    /// Create a new empty filter (matches all entities)
    pub fn new() -> Self {
        Self {
            layers: None,
            entity_types: None,
            colors: None,
            line_types: None,
        }
    }
    
    /// Create a filter for specific layers
    pub fn by_layer(layers: Vec<String>) -> Self {
        Self {
            layers: Some(layers.into_iter().collect()),
            entity_types: None,
            colors: None,
            line_types: None,
        }
    }
    
    /// Create a filter for specific entity types
    pub fn by_type(types: Vec<EntityType>) -> Self {
        Self {
            layers: None,
            entity_types: Some(types.into_iter().collect()),
            colors: None,
            line_types: None,
        }
    }
    
    /// Create a filter for specific colors
    pub fn by_color(colors: Vec<Color>) -> Self {
        Self {
            layers: None,
            entity_types: None,
            colors: Some(colors.into_iter().collect()),
            line_types: None,
        }
    }
    
    /// Create a filter for specific line types
    pub fn by_linetype(line_types: Vec<LineType>) -> Self {
        Self {
            layers: None,
            entity_types: None,
            colors: None,
            line_types: Some(line_types.into_iter().collect()),
        }
    }
    
    /// Check if an entity matches this filter
    pub fn matches(&self, entity: &Entity) -> bool {
        // Check layer filter
        if let Some(ref layers) = self.layers {
            if !layers.contains(entity.layer()) {
                return false;
            }
        }
        
        // Check entity type filter
        if let Some(ref types) = self.entity_types {
            if !types.contains(&EntityType::from_entity(entity)) {
                return false;
            }
        }
        
        // Check color filter
        if let Some(ref colors) = self.colors {
            let entity_color = Self::get_entity_color(entity);
            if !colors.contains(&entity_color) {
                return false;
            }
        }
        
        // Check line type filter
        if let Some(ref line_types) = self.line_types {
            let entity_linetype = Self::get_entity_linetype(entity);
            if !line_types.contains(&entity_linetype) {
                return false;
            }
        }
        
        true
    }
    
    pub fn get_entity_color(entity: &Entity) -> Color {
        match entity {
            Entity::Line { style, .. } |
            Entity::Circle { style, .. } |
            Entity::Arc { style, .. } |
            Entity::Polyline { style, .. } |
            Entity::Ellipse { style, .. } |
            Entity::Text { style, .. } |
            Entity::Point { style, .. } |
            Entity::Spline { style, .. } |
            Entity::Hatch { style, .. } |
            Entity::Dimension { style, .. } |
            Entity::Insert { style, .. } |
            Entity::ConstructionLine { style, .. } |
            Entity::Ray { style, .. } |
            Entity::Solid { style, .. } |
            Entity::Leader { style, .. } => style.color,
        }
    }
    
    pub fn get_entity_linetype(entity: &Entity) -> LineType {
        match entity {
            Entity::Line { style, .. } |
            Entity::Circle { style, .. } |
            Entity::Arc { style, .. } |
            Entity::Polyline { style, .. } |
            Entity::Ellipse { style, .. } |
            Entity::Text { style, .. } |
            Entity::Point { style, .. } |
            Entity::Spline { style, .. } |
            Entity::Hatch { style, .. } |
            Entity::Dimension { style, .. } |
            Entity::Insert { style, .. } |
            Entity::ConstructionLine { style, .. } |
            Entity::Ray { style, .. } |
            Entity::Solid { style, .. } |
            Entity::Leader { style, .. } => style.line_type.clone(),
        }
    }
}

impl Default for SelectionFilter {
    fn default() -> Self {
        Self::new()
    }
}

/// Entity type enumeration for filtering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityType {
    Line,
    Circle,
    Arc,
    Polyline,
    Ellipse,
    Text,
    Point,
    Spline,
    Hatch,
    Dimension,
    Insert,
    ConstructionLine,
    Ray,
    Solid,
    Leader,
}

impl EntityType {
    pub fn from_entity(entity: &Entity) -> Self {
        match entity {
            Entity::Line { .. } => EntityType::Line,
            Entity::Circle { .. } => EntityType::Circle,
            Entity::Arc { .. } => EntityType::Arc,
            Entity::Polyline { .. } => EntityType::Polyline,
            Entity::Ellipse { .. } => EntityType::Ellipse,
            Entity::Text { .. } => EntityType::Text,
            Entity::Point { .. } => EntityType::Point,
            Entity::Spline { .. } => EntityType::Spline,
            Entity::Hatch { .. } => EntityType::Hatch,
            Entity::Dimension { .. } => EntityType::Dimension,
            Entity::Insert { .. } => EntityType::Insert,
            Entity::ConstructionLine { .. } => EntityType::ConstructionLine,
            Entity::Ray { .. } => EntityType::Ray,
            Entity::Solid { .. } => EntityType::Solid,
            Entity::Leader { .. } => EntityType::Leader,
        }
    }
    
    pub fn name(&self) -> &'static str {
        match self {
            EntityType::Line => "Line",
            EntityType::Circle => "Circle",
            EntityType::Arc => "Arc",
            EntityType::Polyline => "Polyline",
            EntityType::Ellipse => "Ellipse",
            EntityType::Text => "Text",
            EntityType::Point => "Point",
            EntityType::Spline => "Spline",
            EntityType::Hatch => "Hatch",
            EntityType::Dimension => "Dimension",
            EntityType::Insert => "Insert",
            EntityType::ConstructionLine => "ConstructionLine",
            EntityType::Ray => "Ray",
            EntityType::Solid => "Solid",
            EntityType::Leader => "Leader",
        }
    }
}

/// Selection set manager
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionSet {
    selected_entities: HashSet<EntityId>,
    filter: SelectionFilter,
}

impl SelectionSet {
    pub fn new() -> Self {
        Self {
            selected_entities: HashSet::new(),
            filter: SelectionFilter::new(),
        }
    }
    
    /// Add an entity to the selection
    pub fn add(&mut self, entity_id: EntityId) {
        self.selected_entities.insert(entity_id);
    }
    
    /// Remove an entity from the selection
    pub fn remove(&mut self, entity_id: EntityId) {
        self.selected_entities.remove(&entity_id);
    }
    
    /// Toggle an entity's selection state
    pub fn toggle(&mut self, entity_id: EntityId) {
        if self.selected_entities.contains(&entity_id) {
            self.selected_entities.remove(&entity_id);
        } else {
            self.selected_entities.insert(entity_id);
        }
    }
    
    /// Clear all selections
    pub fn clear(&mut self) {
        self.selected_entities.clear();
    }
    
    /// Check if an entity is selected
    pub fn contains(&self, entity_id: &EntityId) -> bool {
        self.selected_entities.contains(entity_id)
    }
    
    /// Get all selected entity IDs
    pub fn get_all(&self) -> Vec<EntityId> {
        self.selected_entities.iter().copied().collect()
    }
    
    /// Get the count of selected entities
    pub fn count(&self) -> usize {
        self.selected_entities.len()
    }
    
    /// Check if the selection is empty
    pub fn is_empty(&self) -> bool {
        self.selected_entities.is_empty()
    }
    
    /// Set the selection filter
    pub fn set_filter(&mut self, filter: SelectionFilter) {
        self.filter = filter;
    }
    
    /// Get the current filter
    pub fn get_filter(&self) -> &SelectionFilter {
        &self.filter
    }
    
    /// Select all entities matching the filter
    pub fn select_all(&mut self, entities: &[Entity]) {
        self.selected_entities.clear();
        for entity in entities {
            if self.filter.matches(entity) {
                self.selected_entities.insert(entity.id());
            }
        }
    }
    
    /// Select similar entities (same type, layer, color, linetype as reference)
    pub fn select_similar(&mut self, reference_entity: &Entity, entities: &[Entity]) {
        let ref_type = EntityType::from_entity(reference_entity);
        let ref_layer = reference_entity.layer();
        let ref_color = SelectionFilter::get_entity_color(reference_entity);
        let ref_linetype = SelectionFilter::get_entity_linetype(reference_entity);
        
        for entity in entities {
            if EntityType::from_entity(entity) == ref_type
                && entity.layer() == ref_layer
                && SelectionFilter::get_entity_color(entity) == ref_color
                && SelectionFilter::get_entity_linetype(entity) == ref_linetype
            {
                self.selected_entities.insert(entity.id());
            }
        }
    }
}

impl Default for SelectionSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Selection geometry helper functions
pub struct SelectionGeometry;

impl SelectionGeometry {
    /// Window selection: check if entity is fully enclosed in rectangle
    pub fn window_select(rect_min: Point2D, rect_max: Point2D, entity: &Entity) -> bool {
        let bounds = entity.bounding_box();
        
        // Entity must be fully inside the rectangle
        bounds.min.x >= rect_min.x
            && bounds.max.x <= rect_max.x
            && bounds.min.y >= rect_min.y
            && bounds.max.y <= rect_max.y
    }
    
    /// Crossing selection: check if entity touches or is enclosed by rectangle
    pub fn crossing_select(rect_min: Point2D, rect_max: Point2D, entity: &Entity) -> bool {
        let bounds = entity.bounding_box();
        
        // Check if bounding boxes overlap
        !(bounds.max.x < rect_min.x
            || bounds.min.x > rect_max.x
            || bounds.max.y < rect_min.y
            || bounds.min.y > rect_max.y)
    }
    
    /// Fence selection: check if entity crosses a polyline fence
    pub fn fence_select(fence_points: &[Point2D], entity: &Entity) -> bool {
        // Check if any line segment of the fence intersects the entity's bounding box
        for i in 0..fence_points.len().saturating_sub(1) {
            let p1 = fence_points[i];
            let p2 = fence_points[i + 1];
            
            if Self::line_intersects_bounds(p1, p2, &entity.bounding_box()) {
                return true;
            }
        }
        
        false
    }
    
    /// Polygon window selection: check if entity is fully enclosed in polygon
    pub fn polygon_window_select(polygon: &[Point2D], entity: &Entity) -> bool {
        let bounds = entity.bounding_box();
        
        // Check if all corners of the bounding box are inside the polygon
        let corners = [
            bounds.min,
            Point2D::new(bounds.max.x, bounds.min.y),
            bounds.max,
            Point2D::new(bounds.min.x, bounds.max.y),
        ];
        
        corners.iter().all(|corner| Self::point_in_polygon(*corner, polygon))
    }
    
    /// Polygon crossing selection: check if entity touches or is enclosed by polygon
    pub fn polygon_crossing_select(polygon: &[Point2D], entity: &Entity) -> bool {
        let bounds = entity.bounding_box();
        
        // Check if any corner is inside the polygon
        let corners = [
            bounds.min,
            Point2D::new(bounds.max.x, bounds.min.y),
            bounds.max,
            Point2D::new(bounds.min.x, bounds.max.y),
        ];
        
        if corners.iter().any(|corner| Self::point_in_polygon(*corner, polygon)) {
            return true;
        }
        
        // Check if any polygon edge intersects the bounding box
        for i in 0..polygon.len() {
            let p1 = polygon[i];
            let p2 = polygon[(i + 1) % polygon.len()];
            
            if Self::line_intersects_bounds(p1, p2, &bounds) {
                return true;
            }
        }
        
        false
    }
    
    /// Circle selection: check if entity is within circular boundary
    pub fn circle_select(center: Point2D, radius: f64, entity: &Entity, crossing: bool) -> bool {
        let bounds = entity.bounding_box();
        
        if crossing {
            // Crossing mode: check if any part of the bounding box is within the circle
            // Check if circle intersects with bounding box
            let closest_x = center.x.clamp(bounds.min.x, bounds.max.x);
            let closest_y = center.y.clamp(bounds.min.y, bounds.max.y);
            
            let dx = center.x - closest_x;
            let dy = center.y - closest_y;
            let distance_sq = dx * dx + dy * dy;
            
            distance_sq <= radius * radius
        } else {
            // Window mode: check if entire bounding box is within the circle
            let corners = [
                bounds.min,
                Point2D::new(bounds.max.x, bounds.min.y),
                bounds.max,
                Point2D::new(bounds.min.x, bounds.max.y),
            ];
            
            corners.iter().all(|corner| {
                let dx = corner.x - center.x;
                let dy = corner.y - center.y;
                dx * dx + dy * dy <= radius * radius
            })
        }
    }
    
    /// Point-in-polygon test using ray casting algorithm
    fn point_in_polygon(point: Point2D, polygon: &[Point2D]) -> bool {
        if polygon.len() < 3 {
            return false;
        }
        
        let mut inside = false;
        let mut j = polygon.len() - 1;
        
        for i in 0..polygon.len() {
            let pi = polygon[i];
            let pj = polygon[j];
            
            if ((pi.y > point.y) != (pj.y > point.y))
                && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y) + pi.x)
            {
                inside = !inside;
            }
            
            j = i;
        }
        
        inside
    }
    
    /// Check if a line segment intersects a bounding box
    fn line_intersects_bounds(p1: Point2D, p2: Point2D, bounds: &BoundingBox) -> bool {
        // Check if either endpoint is inside the bounds
        if bounds.contains(p1) || bounds.contains(p2) {
            return true;
        }
        
        // Check if line intersects any edge of the bounding box
        let edges = [
            (bounds.min, Point2D::new(bounds.max.x, bounds.min.y)),
            (Point2D::new(bounds.max.x, bounds.min.y), bounds.max),
            (bounds.max, Point2D::new(bounds.min.x, bounds.max.y)),
            (Point2D::new(bounds.min.x, bounds.max.y), bounds.min),
        ];
        
        for (e1, e2) in &edges {
            if Self::line_segments_intersect(p1, p2, *e1, *e2) {
                return true;
            }
        }
        
        false
    }
    
    /// Check if two line segments intersect
    fn line_segments_intersect(p1: Point2D, p2: Point2D, p3: Point2D, p4: Point2D) -> bool {
        let d1 = Self::cross_product_sign(p3, p4, p1);
        let d2 = Self::cross_product_sign(p3, p4, p2);
        let d3 = Self::cross_product_sign(p1, p2, p3);
        let d4 = Self::cross_product_sign(p1, p2, p4);
        
        if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
            return true;
        }
        
        // Check for collinear cases
        if d1.abs() < 1e-10 && Self::point_on_segment(p3, p4, p1) {
            return true;
        }
        if d2.abs() < 1e-10 && Self::point_on_segment(p3, p4, p2) {
            return true;
        }
        if d3.abs() < 1e-10 && Self::point_on_segment(p1, p2, p3) {
            return true;
        }
        if d4.abs() < 1e-10 && Self::point_on_segment(p1, p2, p4) {
            return true;
        }
        
        false
    }
    
    /// Calculate cross product sign for orientation test
    fn cross_product_sign(p1: Point2D, p2: Point2D, p3: Point2D) -> f64 {
        (p2.x - p1.x) * (p3.y - p1.y) - (p2.y - p1.y) * (p3.x - p1.x)
    }
    
    /// Check if point p is on line segment (p1, p2)
    fn point_on_segment(p1: Point2D, p2: Point2D, p: Point2D) -> bool {
        p.x >= p1.x.min(p2.x)
            && p.x <= p1.x.max(p2.x)
            && p.y >= p1.y.min(p2.y)
            && p.y <= p1.y.max(p2.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;
    use uuid::Uuid;

    fn create_test_line(x1: f64, y1: f64, x2: f64, y2: f64, layer: &str) -> Entity {
        Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(x1, y1),
            end: Point2D::new(x2, y2),
            style: LineStyle::default(),
            layer: layer.to_string(),
        }
    }

    #[test]
    fn test_window_selection() {
        let entity = create_test_line(5.0, 5.0, 10.0, 10.0, "0");
        
        // Entity fully inside window
        assert!(SelectionGeometry::window_select(
            Point2D::new(0.0, 0.0),
            Point2D::new(15.0, 15.0),
            &entity
        ));
        
        // Entity partially outside window
        assert!(!SelectionGeometry::window_select(
            Point2D::new(0.0, 0.0),
            Point2D::new(8.0, 8.0),
            &entity
        ));
    }

    #[test]
    fn test_crossing_selection() {
        let entity = create_test_line(5.0, 5.0, 10.0, 10.0, "0");
        
        // Entity fully inside
        assert!(SelectionGeometry::crossing_select(
            Point2D::new(0.0, 0.0),
            Point2D::new(15.0, 15.0),
            &entity
        ));
        
        // Entity partially overlapping
        assert!(SelectionGeometry::crossing_select(
            Point2D::new(0.0, 0.0),
            Point2D::new(8.0, 8.0),
            &entity
        ));
        
        // Entity completely outside
        assert!(!SelectionGeometry::crossing_select(
            Point2D::new(0.0, 0.0),
            Point2D::new(3.0, 3.0),
            &entity
        ));
    }

    #[test]
    fn test_selection_filter() {
        let entity1 = create_test_line(0.0, 0.0, 10.0, 10.0, "Layer1");
        let entity2 = create_test_line(0.0, 0.0, 10.0, 10.0, "Layer2");
        
        let filter = SelectionFilter::by_layer(vec!["Layer1".to_string()]);
        
        assert!(filter.matches(&entity1));
        assert!(!filter.matches(&entity2));
    }

    #[test]
    fn test_selection_set() {
        let mut selection = SelectionSet::new();
        let id1 = Uuid::new_v4();
        let id2 = Uuid::new_v4();
        
        assert!(selection.is_empty());
        
        selection.add(id1);
        assert_eq!(selection.count(), 1);
        assert!(selection.contains(&id1));
        
        selection.add(id2);
        assert_eq!(selection.count(), 2);
        
        selection.remove(id1);
        assert_eq!(selection.count(), 1);
        assert!(!selection.contains(&id1));
        
        selection.clear();
        assert!(selection.is_empty());
    }

    #[test]
    fn test_circle_selection() {
        let entity = create_test_line(5.0, 5.0, 10.0, 10.0, "0");
        let center = Point2D::new(7.5, 7.5);
        
        // Large radius - should select in both modes
        assert!(SelectionGeometry::circle_select(center, 10.0, &entity, false));
        assert!(SelectionGeometry::circle_select(center, 10.0, &entity, true));
        
        // Small radius - should not select in window mode
        assert!(!SelectionGeometry::circle_select(center, 2.0, &entity, false));
        // But should select in crossing mode
        assert!(SelectionGeometry::circle_select(center, 2.0, &entity, true));
    }

    #[test]
    fn test_polygon_selection() {
        let entity = create_test_line(5.0, 5.0, 10.0, 10.0, "0");
        
        // Rectangle polygon fully enclosing the entity
        let polygon = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(15.0, 0.0),
            Point2D::new(15.0, 15.0),
            Point2D::new(0.0, 15.0),
        ];
        
        assert!(SelectionGeometry::polygon_window_select(&polygon, &entity));
        assert!(SelectionGeometry::polygon_crossing_select(&polygon, &entity));
        
        // Polygon that only partially overlaps
        let partial_polygon = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(8.0, 0.0),
            Point2D::new(8.0, 8.0),
            Point2D::new(0.0, 8.0),
        ];
        
        // Should not select in window mode (not fully enclosed)
        assert!(!SelectionGeometry::polygon_window_select(&partial_polygon, &entity));
        // Should select in crossing mode (partially overlaps)
        assert!(SelectionGeometry::polygon_crossing_select(&partial_polygon, &entity));
    }
}
