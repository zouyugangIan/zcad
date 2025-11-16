use crate::{Command, CommandError, Entity, EntityId, GeometryDelta, Point2D};
use crate::{SelectionMode, SelectionFilter, SelectionGeometry};
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Command for selecting entities using various selection modes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectCommand {
    pub mode: SelectionMode,
    pub geometry: SelectionGeometryData,
    pub filter: SelectionFilter,
    pub add_to_selection: bool,
    selected_ids: Vec<EntityId>,
}

/// Geometry data for different selection modes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SelectionGeometryData {
    /// Rectangle defined by two corners
    Rectangle { min: Point2D, max: Point2D },
    /// Polygon defined by vertices
    Polygon { vertices: Vec<Point2D> },
    /// Circle defined by center and radius
    Circle { center: Point2D, radius: f64 },
    /// Fence defined by polyline points
    Fence { points: Vec<Point2D> },
    /// Single point selection
    Point { point: Point2D, tolerance: f64 },
}

impl SelectCommand {
    /// Create a window selection command
    pub fn window(min: Point2D, max: Point2D) -> Self {
        Self {
            mode: SelectionMode::Window,
            geometry: SelectionGeometryData::Rectangle { min, max },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a crossing selection command
    pub fn crossing(min: Point2D, max: Point2D) -> Self {
        Self {
            mode: SelectionMode::Crossing,
            geometry: SelectionGeometryData::Rectangle { min, max },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a fence selection command
    pub fn fence(points: Vec<Point2D>) -> Self {
        Self {
            mode: SelectionMode::Fence,
            geometry: SelectionGeometryData::Fence { points },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a polygon window selection command
    pub fn polygon_window(vertices: Vec<Point2D>) -> Self {
        Self {
            mode: SelectionMode::PolygonWindow,
            geometry: SelectionGeometryData::Polygon { vertices },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a polygon crossing selection command
    pub fn polygon_crossing(vertices: Vec<Point2D>) -> Self {
        Self {
            mode: SelectionMode::PolygonCrossing,
            geometry: SelectionGeometryData::Polygon { vertices },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a circle selection command
    pub fn circle(center: Point2D, radius: f64, crossing: bool) -> Self {
        Self {
            mode: if crossing { SelectionMode::Crossing } else { SelectionMode::Window },
            geometry: SelectionGeometryData::Circle { center, radius },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Create a point selection command
    pub fn point(point: Point2D, tolerance: f64) -> Self {
        Self {
            mode: SelectionMode::Point,
            geometry: SelectionGeometryData::Point { point, tolerance },
            filter: SelectionFilter::new(),
            add_to_selection: false,
            selected_ids: Vec::new(),
        }
    }
    
    /// Set the selection filter
    pub fn with_filter(mut self, filter: SelectionFilter) -> Self {
        self.filter = filter;
        self
    }
    
    /// Set whether to add to existing selection
    pub fn add_to_selection(mut self, add: bool) -> Self {
        self.add_to_selection = add;
        self
    }
    
    /// Perform the selection on a list of entities
    pub fn select_entities(&mut self, entities: &[Entity]) -> Vec<EntityId> {
        let mut selected = Vec::new();
        
        for entity in entities {
            // Apply filter first
            if !self.filter.matches(entity) {
                continue;
            }
            
            // Check if entity matches selection geometry
            let matches = match (&self.mode, &self.geometry) {
                (SelectionMode::Window, SelectionGeometryData::Rectangle { min, max }) => {
                    SelectionGeometry::window_select(*min, *max, entity)
                }
                (SelectionMode::Crossing, SelectionGeometryData::Rectangle { min, max }) => {
                    SelectionGeometry::crossing_select(*min, *max, entity)
                }
                (SelectionMode::Fence, SelectionGeometryData::Fence { points }) => {
                    SelectionGeometry::fence_select(points, entity)
                }
                (SelectionMode::PolygonWindow, SelectionGeometryData::Polygon { vertices }) => {
                    SelectionGeometry::polygon_window_select(vertices, entity)
                }
                (SelectionMode::PolygonCrossing, SelectionGeometryData::Polygon { vertices }) => {
                    SelectionGeometry::polygon_crossing_select(vertices, entity)
                }
                (_, SelectionGeometryData::Circle { center, radius }) => {
                    let crossing = matches!(self.mode, SelectionMode::Crossing);
                    SelectionGeometry::circle_select(*center, *radius, entity, crossing)
                }
                (SelectionMode::Point, SelectionGeometryData::Point { point, tolerance }) => {
                    let bounds = entity.bounding_box();
                    // Expand bounds by tolerance
                    let expanded_min = Point2D::new(bounds.min.x - tolerance, bounds.min.y - tolerance);
                    let expanded_max = Point2D::new(bounds.max.x + tolerance, bounds.max.y + tolerance);
                    point.x >= expanded_min.x && point.x <= expanded_max.x
                        && point.y >= expanded_min.y && point.y <= expanded_max.y
                }
                _ => false,
            };
            
            if matches {
                selected.push(entity.id());
            }
        }
        
        self.selected_ids = selected.clone();
        selected
    }
    
    /// Get the selected entity IDs
    pub fn get_selected_ids(&self) -> &[EntityId] {
        &self.selected_ids
    }
}

impl Command for SelectCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Selection commands don't modify geometry, they just return information
        // The actual selection state is managed by the UI/application layer
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        // Selection commands are not undoable in the traditional sense
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        match self.mode {
            SelectionMode::Window => format!("Window select {} entities", self.selected_ids.len()),
            SelectionMode::Crossing => format!("Crossing select {} entities", self.selected_ids.len()),
            SelectionMode::Fence => format!("Fence select {} entities", self.selected_ids.len()),
            SelectionMode::PolygonWindow => format!("Polygon window select {} entities", self.selected_ids.len()),
            SelectionMode::PolygonCrossing => format!("Polygon crossing select {} entities", self.selected_ids.len()),
            SelectionMode::Circle => format!("Circle select {} entities", self.selected_ids.len()),
            SelectionMode::Point => format!("Point select {} entities", self.selected_ids.len()),
        }
    }
    
    fn command_type(&self) -> &'static str {
        "select"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        match &self.geometry {
            SelectionGeometryData::Rectangle { min, max } => {
                if min.x >= max.x || min.y >= max.y {
                    return Err(CommandError::ValidationFailed(
                        "Invalid rectangle: min must be less than max".to_string()
                    ));
                }
            }
            SelectionGeometryData::Polygon { vertices } => {
                if vertices.len() < 3 {
                    return Err(CommandError::ValidationFailed(
                        "Polygon must have at least 3 vertices".to_string()
                    ));
                }
            }
            SelectionGeometryData::Circle { radius, .. } => {
                if *radius <= 0.0 {
                    return Err(CommandError::ValidationFailed(
                        "Circle radius must be positive".to_string()
                    ));
                }
            }
            SelectionGeometryData::Fence { points } => {
                if points.len() < 2 {
                    return Err(CommandError::ValidationFailed(
                        "Fence must have at least 2 points".to_string()
                    ));
                }
            }
            SelectionGeometryData::Point { tolerance, .. } => {
                if *tolerance < 0.0 {
                    return Err(CommandError::ValidationFailed(
                        "Point selection tolerance must be non-negative".to_string()
                    ));
                }
            }
        }
        
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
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
    fn test_window_select_command() {
        let entities = vec![
            create_test_line(5.0, 5.0, 10.0, 10.0, "0"),
            create_test_line(15.0, 15.0, 20.0, 20.0, "0"),
        ];
        
        let mut cmd = SelectCommand::window(
            Point2D::new(0.0, 0.0),
            Point2D::new(12.0, 12.0)
        );
        
        let selected = cmd.select_entities(&entities);
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn test_crossing_select_command() {
        let entities = vec![
            create_test_line(5.0, 5.0, 10.0, 10.0, "0"),
            create_test_line(15.0, 15.0, 20.0, 20.0, "0"),
        ];
        
        let mut cmd = SelectCommand::crossing(
            Point2D::new(0.0, 0.0),
            Point2D::new(8.0, 8.0)
        );
        
        let selected = cmd.select_entities(&entities);
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn test_circle_select_command() {
        let entities = vec![
            create_test_line(5.0, 5.0, 10.0, 10.0, "0"),
            create_test_line(50.0, 50.0, 60.0, 60.0, "0"),
        ];
        
        let mut cmd = SelectCommand::circle(
            Point2D::new(7.5, 7.5),
            10.0,
            true
        );
        
        let selected = cmd.select_entities(&entities);
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn test_filter_by_layer() {
        let entities = vec![
            create_test_line(5.0, 5.0, 10.0, 10.0, "Layer1"),
            create_test_line(6.0, 6.0, 11.0, 11.0, "Layer2"),
        ];
        
        let filter = SelectionFilter::by_layer(vec!["Layer1".to_string()]);
        let mut cmd = SelectCommand::window(
            Point2D::new(0.0, 0.0),
            Point2D::new(15.0, 15.0)
        ).with_filter(filter);
        
        let selected = cmd.select_entities(&entities);
        assert_eq!(selected.len(), 1);
    }

    #[test]
    fn test_command_validation() {
        // Invalid rectangle
        let invalid_rect = SelectCommand::window(
            Point2D::new(10.0, 10.0),
            Point2D::new(5.0, 5.0)
        );
        assert!(invalid_rect.validate().is_err());
        
        // Invalid circle
        let invalid_circle = SelectCommand::circle(
            Point2D::new(0.0, 0.0),
            -5.0,
            false
        );
        assert!(invalid_circle.validate().is_err());
        
        // Valid command
        let valid = SelectCommand::window(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0)
        );
        assert!(valid.validate().is_ok());
    }
}
