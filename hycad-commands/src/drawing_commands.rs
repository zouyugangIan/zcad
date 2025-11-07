use crate::{Command, CommandError, CommandFactory, SerializableCommand, Entity, GeometryDelta, Point2D, LineStyle};
use serde::{Deserialize, Serialize};
use std::any::Any;

use uuid::Uuid;

/// Command for drawing a line between two points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawLineCommand {
    pub start: Point2D,
    pub end: Point2D,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawLineCommand {
    pub fn new(start: Point2D, end: Point2D, style: LineStyle, layer: String) -> Self {
        Self {
            start,
            end,
            style,
            layer,
            entity_id: None,
        }
    }
    
    /// Create a preview version of the command for real-time display
    pub fn preview(&self, current_end: Point2D) -> Entity {
        Entity::Line {
            id: Uuid::new_v4(), // Temporary ID for preview
            start: self.start,
            end: current_end,
            style: self.style.clone(),
            layer: self.layer.clone(),
        }
    }
}

impl Command for DrawLineCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Validate line parameters
        if self.start == self.end {
            return Err(CommandError::InvalidParameters("Line start and end points cannot be the same".to_string()));
        }
        
        let entity_id = Uuid::new_v4();
        let entity = Entity::Line {
            id: entity_id,
            start: self.start,
            end: self.end,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };
        
        // Store the entity ID for undo
        let mut cmd = self.clone();
        cmd.entity_id = Some(entity_id);
        
        let mut delta = GeometryDelta::new();
        delta.add_entity(entity);
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(entity_id) = self.entity_id {
            let mut delta = GeometryDelta::new();
            delta.remove_entity(entity_id);
            Ok(delta)
        } else {
            Err(CommandError::UndoFailed("No entity ID stored for undo".to_string()))
        }
    }
    
    fn description(&self) -> String {
        format!("Draw line from ({:.2}, {:.2}) to ({:.2}, {:.2})", 
                self.start.x, self.start.y, self.end.x, self.end.y)
    }
    
    fn command_type(&self) -> &'static str {
        "draw_line"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        if self.start == self.end {
            return Err(CommandError::ValidationFailed("Line start and end points cannot be the same".to_string()));
        }
        
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed("Layer name cannot be empty".to_string()));
        }
        
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a circle with center and radius
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawCircleCommand {
    pub center: Point2D,
    pub radius: f64,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawCircleCommand {
    pub fn new(center: Point2D, radius: f64, style: LineStyle, layer: String) -> Self {
        Self {
            center,
            radius,
            style,
            layer,
            entity_id: None,
        }
    }
    
    /// Create a preview version of the command for real-time display
    pub fn preview(&self, current_radius: f64) -> Entity {
        Entity::Circle {
            id: Uuid::new_v4(), // Temporary ID for preview
            center: self.center,
            radius: current_radius,
            style: self.style.clone(),
            layer: self.layer.clone(),
        }
    }
}

impl Command for DrawCircleCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // Validate circle parameters
        if self.radius <= 0.0 {
            return Err(CommandError::InvalidParameters("Circle radius must be positive".to_string()));
        }
        
        let entity_id = Uuid::new_v4();
        let entity = Entity::Circle {
            id: entity_id,
            center: self.center,
            radius: self.radius,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };
        
        // Store the entity ID for undo
        let mut cmd = self.clone();
        cmd.entity_id = Some(entity_id);
        
        let mut delta = GeometryDelta::new();
        delta.add_entity(entity);
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        if let Some(entity_id) = self.entity_id {
            let mut delta = GeometryDelta::new();
            delta.remove_entity(entity_id);
            Ok(delta)
        } else {
            Err(CommandError::UndoFailed("No entity ID stored for undo".to_string()))
        }
    }
    
    fn description(&self) -> String {
        format!("Draw circle at ({:.2}, {:.2}) with radius {:.2}", 
                self.center.x, self.center.y, self.radius)
    }
    
    fn command_type(&self) -> &'static str {
        "draw_circle"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn validate(&self) -> Result<(), CommandError> {
        if self.radius <= 0.0 {
            return Err(CommandError::ValidationFailed("Circle radius must be positive".to_string()));
        }
        
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed("Layer name cannot be empty".to_string()));
        }
        
        Ok(())
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Parameter input system for interactive command creation
#[derive(Debug, Clone)]
pub enum CommandParameter {
    Point(Point2D),
    Distance(f64),
    Angle(f64),
    Text(String),
}

/// State machine for collecting command parameters interactively
#[derive(Debug)]
pub struct CommandParameterCollector {
    command_type: String,
    parameters: Vec<CommandParameter>,
    expected_parameters: Vec<String>,
    current_parameter_index: usize,
    preview_entity: Option<Entity>,
}

impl CommandParameterCollector {
    pub fn new_line_command() -> Self {
        Self {
            command_type: "draw_line".to_string(),
            parameters: Vec::new(),
            expected_parameters: vec!["start_point".to_string(), "end_point".to_string()],
            current_parameter_index: 0,
            preview_entity: None,
        }
    }
    
    pub fn new_circle_command() -> Self {
        Self {
            command_type: "draw_circle".to_string(),
            parameters: Vec::new(),
            expected_parameters: vec!["center_point".to_string(), "radius".to_string()],
            current_parameter_index: 0,
            preview_entity: None,
        }
    }
    
    /// Add a parameter to the collector
    pub fn add_parameter(&mut self, parameter: CommandParameter) -> Result<(), CommandError> {
        if self.current_parameter_index >= self.expected_parameters.len() {
            return Err(CommandError::InvalidParameters("Too many parameters provided".to_string()));
        }
        
        self.parameters.push(parameter);
        self.current_parameter_index += 1;
        
        Ok(())
    }
    
    /// Get the current parameter prompt
    pub fn current_prompt(&self) -> Option<String> {
        if self.current_parameter_index < self.expected_parameters.len() {
            Some(format!("Enter {}: ", self.expected_parameters[self.current_parameter_index]))
        } else {
            None
        }
    }
    
    /// Check if all parameters have been collected
    pub fn is_complete(&self) -> bool {
        self.current_parameter_index >= self.expected_parameters.len()
    }
    
    /// Update preview entity based on current parameters and mouse position
    pub fn update_preview(&mut self, mouse_pos: Option<Point2D>, style: LineStyle, layer: String) {
        match self.command_type.as_str() {
            "draw_line" => {
                if self.parameters.len() == 1 {
                    if let (CommandParameter::Point(start), Some(current_pos)) = (&self.parameters[0], mouse_pos) {
                        let preview_cmd = DrawLineCommand::new(*start, current_pos, style, layer);
                        self.preview_entity = Some(preview_cmd.preview(current_pos));
                    }
                }
            }
            "draw_circle" => {
                if self.parameters.len() == 1 {
                    if let (CommandParameter::Point(center), Some(current_pos)) = (&self.parameters[0], mouse_pos) {
                        let radius = ((current_pos.x - center.x).powi(2) + (current_pos.y - center.y).powi(2)).sqrt();
                        let preview_cmd = DrawCircleCommand::new(*center, radius, style, layer);
                        self.preview_entity = Some(preview_cmd.preview(radius));
                    }
                }
            }
            _ => {}
        }
    }
    
    /// Get the current preview entity
    pub fn preview_entity(&self) -> Option<&Entity> {
        self.preview_entity.as_ref()
    }
    
    /// Create the final command from collected parameters
    pub fn create_command(&self, style: LineStyle, layer: String) -> Result<Box<dyn Command>, CommandError> {
        if !self.is_complete() {
            return Err(CommandError::InvalidParameters("Not all parameters collected".to_string()));
        }
        
        match self.command_type.as_str() {
            "draw_line" => {
                if let (CommandParameter::Point(start), CommandParameter::Point(end)) = (&self.parameters[0], &self.parameters[1]) {
                    Ok(Box::new(DrawLineCommand::new(*start, *end, style, layer)))
                } else {
                    Err(CommandError::InvalidParameters("Invalid parameters for line command".to_string()))
                }
            }
            "draw_circle" => {
                if let (CommandParameter::Point(center), CommandParameter::Distance(radius)) = (&self.parameters[0], &self.parameters[1]) {
                    Ok(Box::new(DrawCircleCommand::new(*center, *radius, style, layer)))
                } else {
                    Err(CommandError::InvalidParameters("Invalid parameters for circle command".to_string()))
                }
            }
            _ => Err(CommandError::InvalidParameters("Unknown command type".to_string()))
        }
    }
    
    /// Reset the parameter collector
    pub fn reset(&mut self) {
        self.parameters.clear();
        self.current_parameter_index = 0;
        self.preview_entity = None;
    }
}

/// Factory for creating drawing commands from serialized data
pub struct DrawingCommandFactory;

impl CommandFactory for DrawingCommandFactory {
    fn create_command(&self, serializable: &SerializableCommand) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "draw_line" => {
                let cmd: DrawLineCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_circle" => {
                let cmd: DrawCircleCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            _ => Err(CommandError::SerializationError(
                serde_json::Error::io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Unknown command type: {}", serializable.command_type)
                ))
            ))
        }
    }
    
    fn supported_types(&self) -> Vec<&'static str> {
        vec!["draw_line", "draw_circle"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_draw_line_command() {
        let start = Point2D::new(0.0, 0.0);
        let end = Point2D::new(10.0, 10.0);
        let style = LineStyle::default();
        let layer = "test".to_string();
        
        let cmd = DrawLineCommand::new(start, end, style, layer);
        
        assert_eq!(cmd.command_type(), "draw_line");
        assert!(cmd.validate().is_ok());
        
        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);
        
        if let Entity::Line { start: line_start, end: line_end, .. } = &delta.added[0] {
            assert_eq!(*line_start, start);
            assert_eq!(*line_end, end);
        } else {
            panic!("Expected line entity");
        }
    }
    
    #[test]
    fn test_draw_circle_command() {
        let center = Point2D::new(5.0, 5.0);
        let radius = 3.0;
        let style = LineStyle::default();
        let layer = "test".to_string();
        
        let cmd = DrawCircleCommand::new(center, radius, style, layer);
        
        assert_eq!(cmd.command_type(), "draw_circle");
        assert!(cmd.validate().is_ok());
        
        let delta = cmd.execute().unwrap();
        assert_eq!(delta.added.len(), 1);
        
        if let Entity::Circle { center: circle_center, radius: circle_radius, .. } = &delta.added[0] {
            assert_eq!(*circle_center, center);
            assert_eq!(*circle_radius, radius);
        } else {
            panic!("Expected circle entity");
        }
    }
    
    #[test]
    fn test_command_validation() {
        // Test invalid line (same start and end points)
        let invalid_line = DrawLineCommand::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(0.0, 0.0),
            LineStyle::default(),
            "test".to_string()
        );
        assert!(invalid_line.validate().is_err());
        
        // Test invalid circle (negative radius)
        let invalid_circle = DrawCircleCommand::new(
            Point2D::new(0.0, 0.0),
            -1.0,
            LineStyle::default(),
            "test".to_string()
        );
        assert!(invalid_circle.validate().is_err());
    }
    
    #[test]
    fn test_parameter_collector() {
        let mut collector = CommandParameterCollector::new_line_command();
        
        assert!(!collector.is_complete());
        assert!(collector.current_prompt().is_some());
        
        collector.add_parameter(CommandParameter::Point(Point2D::new(0.0, 0.0))).unwrap();
        collector.add_parameter(CommandParameter::Point(Point2D::new(10.0, 10.0))).unwrap();
        
        assert!(collector.is_complete());
        
        let command = collector.create_command(LineStyle::default(), "test".to_string()).unwrap();
        assert_eq!(command.command_type(), "draw_line");
    }
    
    #[test]
    fn test_command_serialization() {
        let cmd = DrawLineCommand::new(
            Point2D::new(1.0, 2.0),
            Point2D::new(3.0, 4.0),
            LineStyle::default(),
            "test".to_string()
        );
        
        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = DrawingCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();
        
        assert_eq!(cmd.command_type(), deserialized.command_type());
        assert_eq!(cmd.description(), deserialized.description());
    }
}