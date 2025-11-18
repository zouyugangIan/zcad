use crate::*;
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Result of a measurement operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementResult {
    pub measurement_type: MeasurementType,
    pub value: f64,
    pub description: String,
    pub additional_info: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeasurementType {
    Distance,
    Area,
    Angle,
    Perimeter,
}

/// Command to measure distance between two points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasureDistanceCommand {
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub result: Option<MeasurementResult>,
}

impl MeasureDistanceCommand {
    pub fn new(start_point: Point2D, end_point: Point2D) -> Self {
        Self {
            start_point,
            end_point,
            result: None,
        }
    }
    
    pub fn get_result(&self) -> Option<&MeasurementResult> {
        self.result.as_ref()
    }
}

impl Command for MeasureDistanceCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let dx = self.end_point.x - self.start_point.x;
        let dy = self.end_point.y - self.start_point.y;
        let _distance = (dx * dx + dy * dy).sqrt();
        
        let mut additional_info = Vec::new();
        additional_info.push(("Delta X".to_string(), format!("{:.4}", dx)));
        additional_info.push(("Delta Y".to_string(), format!("{:.4}", dy)));
        additional_info.push(("Angle".to_string(), format!("{:.2}°", dy.atan2(dx).to_degrees())));
        
        // Note: Measurement commands don't modify geometry, they just compute values
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        "Measure distance".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "measure_distance"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to measure area of a closed region
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasureAreaCommand {
    pub boundary_points: Vec<Point2D>,
    pub result: Option<MeasurementResult>,
}

impl MeasureAreaCommand {
    pub fn new(boundary_points: Vec<Point2D>) -> Self {
        Self {
            boundary_points,
            result: None,
        }
    }
    
    pub fn get_result(&self) -> Option<&MeasurementResult> {
        self.result.as_ref()
    }
    
    pub fn calculate_area(&self) -> f64 {
        if self.boundary_points.len() < 3 {
            return 0.0;
        }
        
        let mut area = 0.0;
        let n = self.boundary_points.len();
        
        for i in 0..n {
            let j = (i + 1) % n;
            area += self.boundary_points[i].x * self.boundary_points[j].y;
            area -= self.boundary_points[j].x * self.boundary_points[i].y;
        }
        
        (area / 2.0).abs()
    }
    
    pub fn calculate_perimeter(&self) -> f64 {
        if self.boundary_points.len() < 2 {
            return 0.0;
        }
        
        let mut perimeter = 0.0;
        let n = self.boundary_points.len();
        
        for i in 0..n {
            let j = (i + 1) % n;
            let dx = self.boundary_points[j].x - self.boundary_points[i].x;
            let dy = self.boundary_points[j].y - self.boundary_points[i].y;
            perimeter += (dx * dx + dy * dy).sqrt();
        }
        
        perimeter
    }
}

impl Command for MeasureAreaCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        if self.boundary_points.len() < 3 {
            return Err(CommandError::InvalidParameters(
                "Area measurement requires at least 3 points".to_string()
            ));
        }
        
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        "Measure area".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "measure_area"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to measure angle between three points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasureAngleCommand {
    pub first_point: Point2D,
    pub vertex: Point2D,
    pub second_point: Point2D,
    pub result: Option<MeasurementResult>,
}

impl MeasureAngleCommand {
    pub fn new(first_point: Point2D, vertex: Point2D, second_point: Point2D) -> Self {
        Self {
            first_point,
            vertex,
            second_point,
            result: None,
        }
    }
    
    pub fn get_result(&self) -> Option<&MeasurementResult> {
        self.result.as_ref()
    }
}

impl Command for MeasureAngleCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        "Measure angle".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "measure_angle"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to list properties of an entity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListPropertiesCommand {
    pub entity_id: EntityId,
    pub properties: Option<EntityProperties>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityProperties {
    pub entity_type: String,
    pub layer: String,
    pub color: String,
    pub line_weight: f32,
    pub specific_properties: Vec<(String, String)>,
}

impl ListPropertiesCommand {
    pub fn new(entity_id: EntityId) -> Self {
        Self {
            entity_id,
            properties: None,
        }
    }
    
    pub fn get_properties(&self) -> Option<&EntityProperties> {
        self.properties.as_ref()
    }
}

impl Command for ListPropertiesCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // This command queries entity properties but doesn't modify geometry
        // The actual property extraction would need to be done by the caller
        // with access to the geometry data
        Ok(GeometryDelta::new())
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }
    
    fn description(&self) -> String {
        "List entity properties".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "list_properties"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}
