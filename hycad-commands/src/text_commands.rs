use crate::*;
use serde::{Deserialize, Serialize};
use std::any::Any;
use uuid::Uuid;

/// Command to create single-line text (DTEXT)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SingleLineTextCommand {
    pub position: Point2D,
    pub content: String,
    pub height: f64,
    pub rotation: f64,
    pub text_style: Option<TextStyle>,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

impl SingleLineTextCommand {
    pub fn new(
        position: Point2D,
        content: String,
        height: f64,
        rotation: f64,
        text_style: Option<TextStyle>,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            position,
            content,
            height,
            rotation,
            text_style,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for SingleLineTextCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        
        let entity = Entity::Text {
            id: Uuid::new_v4(),
            position: self.position,
            content: self.content.clone(),
            height: self.height,
            rotation: self.rotation,
            style: self.style.clone(),
            layer: self.layer.clone(),
            text_style: self.text_style.clone(),
        };
        
        delta.add_entity(entity);
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        if let Some(id) = self.created_entity_id {
            delta.remove_entity(id);
        }
        Ok(delta)
    }
    
    fn description(&self) -> String {
        format!("Create text: '{}'", self.content)
    }
    
    fn command_type(&self) -> &'static str {
        "single_line_text"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create multi-line text (MTEXT)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiLineTextCommand {
    pub position: Point2D,
    pub content: String,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub text_style: Option<TextStyle>,
    pub style: LineStyle,
    pub layer: String,
    created_entity_ids: Vec<EntityId>,
}

impl MultiLineTextCommand {
    pub fn new(
        position: Point2D,
        content: String,
        width: f64,
        height: f64,
        rotation: f64,
        text_style: Option<TextStyle>,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            position,
            content,
            width,
            height,
            rotation,
            text_style,
            style,
            layer,
            created_entity_ids: Vec::new(),
        }
    }
}

impl Command for MultiLineTextCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        
        let lines: Vec<&str> = self.content.lines().collect();
        let line_spacing = self.height * 1.5;
        
        for (i, line) in lines.iter().enumerate() {
            let y_offset = -(i as f64) * line_spacing;
            let line_position = Point2D::new(
                self.position.x,
                self.position.y + y_offset,
            );
            
            let entity = Entity::Text {
                id: Uuid::new_v4(),
                position: line_position,
                content: line.to_string(),
                height: self.height,
                rotation: self.rotation,
                style: self.style.clone(),
                layer: self.layer.clone(),
                text_style: self.text_style.clone(),
            };
            
            delta.add_entity(entity);
        }
        
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        for id in &self.created_entity_ids {
            delta.remove_entity(*id);
        }
        Ok(delta)
    }
    
    fn description(&self) -> String {
        format!("Create multi-line text ({} lines)", self.content.lines().count())
    }
    
    fn command_type(&self) -> &'static str {
        "multi_line_text"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create a leader with text annotation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaderCommand {
    pub vertices: Vec<Point2D>,
    pub text_content: String,
    pub text_height: f64,
    pub has_arrow: bool,
    pub text_style: Option<TextStyle>,
    pub style: LineStyle,
    pub layer: String,
    created_entity_ids: Vec<EntityId>,
}

impl LeaderCommand {
    pub fn new(
        vertices: Vec<Point2D>,
        text_content: String,
        text_height: f64,
        has_arrow: bool,
        text_style: Option<TextStyle>,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            vertices,
            text_content,
            text_height,
            has_arrow,
            text_style,
            style,
            layer,
            created_entity_ids: Vec::new(),
        }
    }
    
    fn create_arrow(&self, tip: Point2D, next_point: Point2D, size: f64) -> Vec<Entity> {
        let mut entities = Vec::new();
        
        let dx = next_point.x - tip.x;
        let dy = next_point.y - tip.y;
        let length = (dx * dx + dy * dy).sqrt();
        
        if length < 1e-6 {
            return entities;
        }
        
        let dir_x = dx / length;
        let dir_y = dy / length;
        
        let arrow_angle = std::f64::consts::PI / 6.0;
        let cos_angle = arrow_angle.cos();
        let sin_angle = arrow_angle.sin();
        
        let left_x = tip.x + size * (dir_x * cos_angle + dir_y * sin_angle);
        let left_y = tip.y + size * (dir_y * cos_angle - dir_x * sin_angle);
        
        entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: tip,
            end: Point2D::new(left_x, left_y),
            style: self.style.clone(),
            layer: self.layer.clone(),
        });
        
        let right_x = tip.x + size * (dir_x * cos_angle - dir_y * sin_angle);
        let right_y = tip.y + size * (dir_y * cos_angle + dir_x * sin_angle);
        
        entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: tip,
            end: Point2D::new(right_x, right_y),
            style: self.style.clone(),
            layer: self.layer.clone(),
        });
        
        entities
    }
}

impl Command for LeaderCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        
        if self.vertices.len() < 2 {
            return Err(CommandError::InvalidParameters(
                "Leader requires at least 2 vertices".to_string()
            ));
        }
        
        let leader_line = Entity::Polyline {
            id: Uuid::new_v4(),
            points: self.vertices.clone(),
            bulges: vec![0.0; self.vertices.len()],
            closed: false,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };
        
        delta.add_entity(leader_line);
        
        if self.has_arrow && self.vertices.len() >= 2 {
            let arrow_entities = self.create_arrow(
                self.vertices[0],
                self.vertices[1],
                self.text_height * 0.5,
            );
            
            for entity in arrow_entities {
                delta.add_entity(entity);
            }
        }
        
        if !self.text_content.is_empty() {
            let text_position = *self.vertices.last().unwrap();
            let text_entity = Entity::Text {
                id: Uuid::new_v4(),
                position: text_position,
                content: self.text_content.clone(),
                height: self.text_height,
                rotation: 0.0,
                style: self.style.clone(),
                layer: self.layer.clone(),
                text_style: self.text_style.clone(),
            };
            
            delta.add_entity(text_entity);
        }
        
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        for id in &self.created_entity_ids {
            delta.remove_entity(*id);
        }
        Ok(delta)
    }
    
    fn description(&self) -> String {
        "Create leader with annotation".to_string()
    }
    
    fn command_type(&self) -> &'static str {
        "leader"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create a multi-leader
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiLeaderCommand {
    pub leader_lines: Vec<Vec<Point2D>>,
    pub text_content: String,
    pub text_position: Point2D,
    pub text_height: f64,
    pub text_style: Option<TextStyle>,
    pub style: LineStyle,
    pub layer: String,
    created_entity_ids: Vec<EntityId>,
}

impl MultiLeaderCommand {
    pub fn new(
        leader_lines: Vec<Vec<Point2D>>,
        text_content: String,
        text_position: Point2D,
        text_height: f64,
        text_style: Option<TextStyle>,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            leader_lines,
            text_content,
            text_position,
            text_height,
            text_style,
            style,
            layer,
            created_entity_ids: Vec::new(),
        }
    }
    
    fn create_arrow(&self, tip: Point2D, next_point: Point2D, size: f64) -> Vec<Entity> {
        let mut entities = Vec::new();
        
        let dx = next_point.x - tip.x;
        let dy = next_point.y - tip.y;
        let length = (dx * dx + dy * dy).sqrt();
        
        if length < 1e-6 {
            return entities;
        }
        
        let dir_x = dx / length;
        let dir_y = dy / length;
        
        let arrow_angle = std::f64::consts::PI / 6.0;
        let cos_angle = arrow_angle.cos();
        let sin_angle = arrow_angle.sin();
        
        let left_x = tip.x + size * (dir_x * cos_angle + dir_y * sin_angle);
        let left_y = tip.y + size * (dir_y * cos_angle - dir_x * sin_angle);
        
        entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: tip,
            end: Point2D::new(left_x, left_y),
            style: self.style.clone(),
            layer: self.layer.clone(),
        });
        
        let right_x = tip.x + size * (dir_x * cos_angle - dir_y * sin_angle);
        let right_y = tip.y + size * (dir_y * cos_angle + dir_x * sin_angle);
        
        entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: tip,
            end: Point2D::new(right_x, right_y),
            style: self.style.clone(),
            layer: self.layer.clone(),
        });
        
        entities
    }
}

impl Command for MultiLeaderCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        
        for vertices in &self.leader_lines {
            if vertices.len() < 2 {
                continue;
            }
            
            let leader_line = Entity::Polyline {
                id: Uuid::new_v4(),
                points: vertices.clone(),
                bulges: vec![0.0; vertices.len()],
                closed: false,
                style: self.style.clone(),
                layer: self.layer.clone(),
            };
            
            delta.add_entity(leader_line);
            
            if vertices.len() >= 2 {
                let arrow_entities = self.create_arrow(
                    vertices[0],
                    vertices[1],
                    self.text_height * 0.5,
                );
                
                for entity in arrow_entities {
                    delta.add_entity(entity);
                }
            }
        }
        
        if !self.text_content.is_empty() {
            let text_entity = Entity::Text {
                id: Uuid::new_v4(),
                position: self.text_position,
                content: self.text_content.clone(),
                height: self.text_height,
                rotation: 0.0,
                style: self.style.clone(),
                layer: self.layer.clone(),
                text_style: self.text_style.clone(),
            };
            
            delta.add_entity(text_entity);
        }
        
        Ok(delta)
    }
    
    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        for id in &self.created_entity_ids {
            delta.remove_entity(*id);
        }
        Ok(delta)
    }
    
    fn description(&self) -> String {
        format!("Create multi-leader with {} leaders", self.leader_lines.len())
    }
    
    fn command_type(&self) -> &'static str {
        "multi_leader"
    }
    
    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }
    
    fn as_any(&self) -> &dyn Any {
        self
    }
}
