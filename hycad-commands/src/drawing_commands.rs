use crate::{
    Command, CommandError, CommandFactory, Entity, GeometryDelta, HatchBoundaryPath, HatchFillRule,
    HatchPathSemantic, HatchPatternType, LineStyle, Point2D, SerializableCommand,
};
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
            return Err(CommandError::InvalidParameters(
                "Line start and end points cannot be the same".to_string(),
            ));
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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw line from ({:.2}, {:.2}) to ({:.2}, {:.2})",
            self.start.x, self.start.y, self.end.x, self.end.y
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_line"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.start == self.end {
            return Err(CommandError::ValidationFailed(
                "Line start and end points cannot be the same".to_string(),
            ));
        }

        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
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
            return Err(CommandError::InvalidParameters(
                "Circle radius must be positive".to_string(),
            ));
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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw circle at ({:.2}, {:.2}) with radius {:.2}",
            self.center.x, self.center.y, self.radius
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_circle"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.radius <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Circle radius must be positive".to_string(),
            ));
        }

        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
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
            return Err(CommandError::InvalidParameters(
                "Too many parameters provided".to_string(),
            ));
        }

        self.parameters.push(parameter);
        self.current_parameter_index += 1;

        Ok(())
    }

    /// Get the current parameter prompt
    pub fn current_prompt(&self) -> Option<String> {
        if self.current_parameter_index < self.expected_parameters.len() {
            Some(format!(
                "Enter {}: ",
                self.expected_parameters[self.current_parameter_index]
            ))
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
                    if let (CommandParameter::Point(start), Some(current_pos)) =
                        (&self.parameters[0], mouse_pos)
                    {
                        let preview_cmd = DrawLineCommand::new(*start, current_pos, style, layer);
                        self.preview_entity = Some(preview_cmd.preview(current_pos));
                    }
                }
            }
            "draw_circle" => {
                if self.parameters.len() == 1 {
                    if let (CommandParameter::Point(center), Some(current_pos)) =
                        (&self.parameters[0], mouse_pos)
                    {
                        let radius = ((current_pos.x - center.x).powi(2)
                            + (current_pos.y - center.y).powi(2))
                        .sqrt();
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
    pub fn create_command(
        &self,
        style: LineStyle,
        layer: String,
    ) -> Result<Box<dyn Command>, CommandError> {
        if !self.is_complete() {
            return Err(CommandError::InvalidParameters(
                "Not all parameters collected".to_string(),
            ));
        }

        match self.command_type.as_str() {
            "draw_line" => {
                if let (CommandParameter::Point(start), CommandParameter::Point(end)) =
                    (&self.parameters[0], &self.parameters[1])
                {
                    Ok(Box::new(DrawLineCommand::new(*start, *end, style, layer)))
                } else {
                    Err(CommandError::InvalidParameters(
                        "Invalid parameters for line command".to_string(),
                    ))
                }
            }
            "draw_circle" => {
                if let (CommandParameter::Point(center), CommandParameter::Distance(radius)) =
                    (&self.parameters[0], &self.parameters[1])
                {
                    Ok(Box::new(DrawCircleCommand::new(
                        *center, *radius, style, layer,
                    )))
                } else {
                    Err(CommandError::InvalidParameters(
                        "Invalid parameters for circle command".to_string(),
                    ))
                }
            }
            _ => Err(CommandError::InvalidParameters(
                "Unknown command type".to_string(),
            )),
        }
    }

    /// Reset the parameter collector
    pub fn reset(&mut self) {
        self.parameters.clear();
        self.current_parameter_index = 0;
        self.preview_entity = None;
    }
}

/// Command for drawing a rectangle (creates a closed polyline)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawRectangleCommand {
    pub corner1: Point2D,
    pub corner2: Point2D,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawRectangleCommand {
    pub fn new(corner1: Point2D, corner2: Point2D, style: LineStyle, layer: String) -> Self {
        Self {
            corner1,
            corner2,
            style,
            layer,
            entity_id: None,
        }
    }
}

impl Command for DrawRectangleCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        // Create rectangle as closed polyline
        let points = vec![
            self.corner1,
            Point2D::new(self.corner2.x, self.corner1.y),
            self.corner2,
            Point2D::new(self.corner1.x, self.corner2.y),
        ];
        let bulges = vec![0.0; points.len()];

        let entity = Entity::Polyline {
            id: entity_id,
            points,
            bulges,
            closed: true,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw rectangle from ({:.2}, {:.2}) to ({:.2}, {:.2})",
            self.corner1.x, self.corner1.y, self.corner2.x, self.corner2.y
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_rectangle"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.corner1 == self.corner2 {
            return Err(CommandError::ValidationFailed(
                "Rectangle corners cannot be the same".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a regular polygon
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawPolygonCommand {
    pub center: Point2D,
    pub radius: f64,
    pub sides: u32,
    pub rotation: f64,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawPolygonCommand {
    pub fn new(
        center: Point2D,
        radius: f64,
        sides: u32,
        rotation: f64,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            center,
            radius,
            sides,
            rotation,
            style,
            layer,
            entity_id: None,
        }
    }
}

impl Command for DrawPolygonCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        // Generate polygon vertices
        let mut points = Vec::new();
        let angle_step = 2.0 * std::f64::consts::PI / self.sides as f64;

        for i in 0..self.sides {
            let angle = self.rotation + i as f64 * angle_step;
            let x = self.center.x + self.radius * angle.cos();
            let y = self.center.y + self.radius * angle.sin();
            points.push(Point2D::new(x, y));
        }
        let bulges = vec![0.0; points.len()];

        let entity = Entity::Polyline {
            id: entity_id,
            points,
            bulges,
            closed: true,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw {}-sided polygon at ({:.2}, {:.2}) with radius {:.2}",
            self.sides, self.center.x, self.center.y, self.radius
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_polygon"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.sides < 3 {
            return Err(CommandError::ValidationFailed(
                "Polygon must have at least 3 sides".to_string(),
            ));
        }
        if self.radius <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Polygon radius must be positive".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing an arc (3-point, start-center-end, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawArcCommand {
    pub center: Point2D,
    pub radius: f64,
    pub start_angle: f64,
    pub end_angle: f64,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawArcCommand {
    pub fn new(
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            center,
            radius,
            start_angle,
            end_angle,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create arc from three points
    pub fn from_three_points(
        p1: Point2D,
        p2: Point2D,
        p3: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Result<Self, CommandError> {
        // Calculate center and radius from three points
        // Using perpendicular bisector method

        let mid1 = Point2D::new((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0);
        let mid2 = Point2D::new((p2.x + p3.x) / 2.0, (p2.y + p3.y) / 2.0);

        let dx1 = p2.x - p1.x;
        let dy1 = p2.y - p1.y;
        let dx2 = p3.x - p2.x;
        let dy2 = p3.y - p2.y;

        // Perpendicular slopes
        let slope1 = if dx1.abs() < 1e-10 {
            f64::MAX
        } else {
            -dy1 / dx1
        };
        let slope2 = if dx2.abs() < 1e-10 {
            f64::MAX
        } else {
            -dy2 / dx2
        };

        // Find intersection of perpendicular bisectors
        let center = if (slope1 - slope2).abs() < 1e-10 {
            return Err(CommandError::InvalidParameters(
                "Points are collinear".to_string(),
            ));
        } else if slope1.abs() == f64::MAX {
            let x = mid1.x;
            let y = slope2 * (x - mid2.x) + mid2.y;
            Point2D::new(x, y)
        } else if slope2.abs() == f64::MAX {
            let x = mid2.x;
            let y = slope1 * (x - mid1.x) + mid1.y;
            Point2D::new(x, y)
        } else {
            let x = (slope1 * mid1.x - slope2 * mid2.x + mid2.y - mid1.y) / (slope1 - slope2);
            let y = slope1 * (x - mid1.x) + mid1.y;
            Point2D::new(x, y)
        };

        let radius = ((p1.x - center.x).powi(2) + (p1.y - center.y).powi(2)).sqrt();
        let start_angle = (p1.y - center.y).atan2(p1.x - center.x);
        let end_angle = (p3.y - center.y).atan2(p3.x - center.x);

        Ok(Self::new(
            center,
            radius,
            start_angle,
            end_angle,
            style,
            layer,
        ))
    }
}

impl Command for DrawArcCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let entity = Entity::Arc {
            id: entity_id,
            center: self.center,
            radius: self.radius,
            start_angle: self.start_angle,
            end_angle: self.end_angle,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw arc at ({:.2}, {:.2}) with radius {:.2}",
            self.center.x, self.center.y, self.radius
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_arc"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.radius <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Arc radius must be positive".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing an ellipse
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawEllipseCommand {
    pub center: Point2D,
    pub major_axis: Point2D,
    pub minor_axis_ratio: f64,
    pub start_angle: f64,
    pub end_angle: f64,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawEllipseCommand {
    pub fn new(
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle: 0.0,
            end_angle: 2.0 * std::f64::consts::PI,
            style,
            layer,
            entity_id: None,
        }
    }

    pub fn with_angles(mut self, start_angle: f64, end_angle: f64) -> Self {
        self.start_angle = start_angle;
        self.end_angle = end_angle;
        self
    }
}

impl Command for DrawEllipseCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let entity = Entity::Ellipse {
            id: entity_id,
            center: self.center,
            major_axis: self.major_axis,
            minor_axis_ratio: self.minor_axis_ratio,
            start_angle: self.start_angle,
            end_angle: self.end_angle,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw ellipse at ({:.2}, {:.2})",
            self.center.x, self.center.y
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_ellipse"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.minor_axis_ratio <= 0.0 || self.minor_axis_ratio > 1.0 {
            return Err(CommandError::ValidationFailed(
                "Minor axis ratio must be between 0 and 1".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a spline
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawSplineCommand {
    pub control_points: Vec<Point2D>,
    pub degree: i32,
    pub closed: bool,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawSplineCommand {
    pub fn new(
        control_points: Vec<Point2D>,
        degree: i32,
        closed: bool,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            control_points,
            degree,
            closed,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create spline from fit points (simplified - uses control points directly)
    pub fn from_fit_points(fit_points: Vec<Point2D>, style: LineStyle, layer: String) -> Self {
        Self::new(fit_points, 3, false, style, layer)
    }
}

impl Command for DrawSplineCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        // Generate uniform knot vector
        let n = self.control_points.len();
        let p = self.degree as usize;
        let m = n + p + 1;

        let mut knots = Vec::with_capacity(m);
        for i in 0..m {
            if i <= p {
                knots.push(0.0);
            } else if i >= m - p - 1 {
                knots.push(1.0);
            } else {
                knots.push((i - p) as f64 / (m - 2 * p - 1) as f64);
            }
        }

        let entity = Entity::Spline {
            id: entity_id,
            control_points: self.control_points.clone(),
            degree: self.degree,
            closed: self.closed,
            knots,
            weights: Vec::new(), // Non-rational B-spline by default
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw spline with {} control points",
            self.control_points.len()
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_spline"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.control_points.len() < 2 {
            return Err(CommandError::ValidationFailed(
                "Spline must have at least 2 control points".to_string(),
            ));
        }
        if self.degree < 1 {
            return Err(CommandError::ValidationFailed(
                "Spline degree must be at least 1".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawPointCommand {
    pub position: Point2D,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawPointCommand {
    pub fn new(position: Point2D, style: LineStyle, layer: String) -> Self {
        Self {
            position,
            style,
            layer,
            entity_id: None,
        }
    }
}

impl Command for DrawPointCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let entity = Entity::Point {
            id: entity_id,
            position: self.position,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw point at ({:.2}, {:.2})",
            self.position.x, self.position.y
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_point"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing multiple points
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawMultiplePointsCommand {
    pub positions: Vec<Point2D>,
    pub style: LineStyle,
    pub layer: String,
    entity_ids: Vec<uuid::Uuid>,
}

impl DrawMultiplePointsCommand {
    pub fn new(positions: Vec<Point2D>, style: LineStyle, layer: String) -> Self {
        Self {
            positions,
            style,
            layer,
            entity_ids: Vec::new(),
        }
    }
}

impl Command for DrawMultiplePointsCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        for position in &self.positions {
            let entity_id = Uuid::new_v4();
            let entity = Entity::Point {
                id: entity_id,
                position: *position,
                style: self.style.clone(),
                layer: self.layer.clone(),
            };
            delta.add_entity(entity);
        }

        Ok(delta)
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();
        for entity_id in &self.entity_ids {
            delta.remove_entity(*entity_id);
        }
        Ok(delta)
    }

    fn description(&self) -> String {
        format!("Draw {} points", self.positions.len())
    }

    fn command_type(&self) -> &'static str {
        "draw_multiple_points"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.positions.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Must have at least one point".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a construction line (XLINE - infinite line)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawConstructionLineCommand {
    pub position: Point2D,
    pub direction: Point2D,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawConstructionLineCommand {
    pub fn new(position: Point2D, direction: Point2D, style: LineStyle, layer: String) -> Self {
        Self {
            position,
            direction,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create construction line from two points
    pub fn from_two_points(
        p1: Point2D,
        p2: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Result<Self, CommandError> {
        if p1 == p2 {
            return Err(CommandError::InvalidParameters(
                "Points must be different".to_string(),
            ));
        }
        let direction = Point2D::new(p2.x - p1.x, p2.y - p1.y);
        Ok(Self::new(p1, direction, style, layer))
    }
}

impl Command for DrawConstructionLineCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let entity = Entity::ConstructionLine {
            id: entity_id,
            position: self.position,
            direction: self.direction,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw construction line at ({:.2}, {:.2})",
            self.position.x, self.position.y
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_construction_line"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        let dir_len =
            (self.direction.x * self.direction.x + self.direction.y * self.direction.y).sqrt();
        if dir_len < 1e-10 {
            return Err(CommandError::ValidationFailed(
                "Direction vector cannot be zero".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a ray (semi-infinite line)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawRayCommand {
    pub start: Point2D,
    pub direction: Point2D,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawRayCommand {
    pub fn new(start: Point2D, direction: Point2D, style: LineStyle, layer: String) -> Self {
        Self {
            start,
            direction,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create ray from start point and through point
    pub fn from_two_points(
        start: Point2D,
        through: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Result<Self, CommandError> {
        if start == through {
            return Err(CommandError::InvalidParameters(
                "Points must be different".to_string(),
            ));
        }
        let direction = Point2D::new(through.x - start.x, through.y - start.y);
        Ok(Self::new(start, direction, style, layer))
    }
}

impl Command for DrawRayCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let entity = Entity::Ray {
            id: entity_id,
            start: self.start,
            direction: self.direction,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!("Draw ray from ({:.2}, {:.2})", self.start.x, self.start.y)
    }

    fn command_type(&self) -> &'static str {
        "draw_ray"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        let dir_len =
            (self.direction.x * self.direction.x + self.direction.y * self.direction.y).sqrt();
        if dir_len < 1e-10 {
            return Err(CommandError::ValidationFailed(
                "Direction vector cannot be zero".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a polyline (connected line segments with optional arcs)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawPolylineCommand {
    pub points: Vec<Point2D>,
    pub closed: bool,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawPolylineCommand {
    pub fn new(points: Vec<Point2D>, closed: bool, style: LineStyle, layer: String) -> Self {
        Self {
            points,
            closed,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create a closed polyline (polygon)
    pub fn closed(points: Vec<Point2D>, style: LineStyle, layer: String) -> Self {
        Self::new(points, true, style, layer)
    }

    /// Create an open polyline
    pub fn open(points: Vec<Point2D>, style: LineStyle, layer: String) -> Self {
        Self::new(points, false, style, layer)
    }
}

impl Command for DrawPolylineCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        // Create bulges array (all zeros for straight segments)
        let bulges = vec![0.0; self.points.len()];

        let entity = Entity::Polyline {
            id: entity_id,
            points: self.points.clone(),
            bulges,
            closed: self.closed,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        let closed_str = if self.closed { "closed" } else { "open" };
        format!(
            "Draw {} polyline with {} vertices",
            closed_str,
            self.points.len()
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_polyline"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.points.len() < 2 {
            return Err(CommandError::ValidationFailed(
                "Polyline must have at least 2 points".to_string(),
            ));
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for drawing a hatch (pattern fill)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrawHatchCommand {
    pub boundary_paths: Vec<Vec<Point2D>>,
    pub pattern_name: String,
    pub solid: bool,
    pub style: LineStyle,
    pub layer: String,
    entity_id: Option<uuid::Uuid>,
}

impl DrawHatchCommand {
    pub fn new(
        boundary_paths: Vec<Vec<Point2D>>,
        pattern_name: String,
        solid: bool,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            boundary_paths,
            pattern_name,
            solid,
            style,
            layer,
            entity_id: None,
        }
    }

    /// Create solid hatch
    pub fn solid(boundary_paths: Vec<Vec<Point2D>>, style: LineStyle, layer: String) -> Self {
        Self::new(boundary_paths, "SOLID".to_string(), true, style, layer)
    }

    fn normalize_loop(points: &[Point2D]) -> Option<Vec<Point2D>> {
        if points.len() < 3 {
            return None;
        }

        let mut normalized = points.to_vec();
        if normalized.len() >= 2 {
            let first = normalized[0];
            let last = normalized[normalized.len() - 1];
            if (first.x - last.x).abs() <= 1.0e-9 && (first.y - last.y).abs() <= 1.0e-9 {
                normalized.pop();
            }
        }

        if normalized.len() < 3 {
            return None;
        }

        Some(normalized)
    }

    fn ring_area(points: &[Point2D]) -> f64 {
        if points.len() < 3 {
            return 0.0;
        }

        let mut area = 0.0;
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            area += points[index].x * points[next].y - points[next].x * points[index].y;
        }
        area * 0.5
    }

    fn point_on_segment(point: Point2D, start: Point2D, end: Point2D) -> bool {
        let cross =
            (point.y - start.y) * (end.x - start.x) - (point.x - start.x) * (end.y - start.y);
        if cross.abs() > 1.0e-8 {
            return false;
        }

        let dot = (point.x - start.x) * (end.x - start.x) + (point.y - start.y) * (end.y - start.y);
        if dot < -1.0e-8 {
            return false;
        }

        let segment_len_sq = (end.x - start.x).powi(2) + (end.y - start.y).powi(2);
        dot <= segment_len_sq + 1.0e-8
    }

    fn point_in_polygon_with_boundary(
        point: Point2D,
        polygon: &[Point2D],
        include_boundary: bool,
    ) -> bool {
        if polygon.len() < 3 {
            return false;
        }

        let mut inside = false;
        let mut previous = polygon[polygon.len() - 1];

        for current in polygon {
            if Self::point_on_segment(point, previous, *current) {
                return include_boundary;
            }

            let dy = previous.y - current.y;
            if dy.abs() <= 1.0e-12 {
                previous = *current;
                continue;
            }

            let intersects = ((current.y > point.y) != (previous.y > point.y))
                && (point.x < (previous.x - current.x) * (point.y - current.y) / dy + current.x);

            if intersects {
                inside = !inside;
            }

            previous = *current;
        }

        inside
    }

    fn point_in_polygon_strict(point: Point2D, polygon: &[Point2D]) -> bool {
        Self::point_in_polygon_with_boundary(point, polygon, false)
    }

    fn classify_path_semantics(paths: &[Vec<Point2D>]) -> Vec<HatchPathSemantic> {
        let mut semantics = Vec::with_capacity(paths.len());

        for (index, path) in paths.iter().enumerate() {
            let probe = path.first().copied().unwrap_or_else(Point2D::origin);
            let mut nesting_depth = 0usize;

            for (other_index, other_path) in paths.iter().enumerate() {
                if index == other_index {
                    continue;
                }

                if Self::point_in_polygon_strict(probe, other_path) {
                    nesting_depth += 1;
                }
            }

            let is_outer = nesting_depth % 2 == 0;
            let is_island = !is_outer;

            semantics.push(HatchPathSemantic {
                path_flags: if is_outer { 1 } else { 0 },
                is_outer,
                is_island,
            });
        }

        semantics
    }
}

impl Command for DrawHatchCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let entity_id = Uuid::new_v4();

        let mut normalized_loops: Vec<Vec<Point2D>> = self
            .boundary_paths
            .iter()
            .filter_map(|points| Self::normalize_loop(points))
            .collect();

        if normalized_loops.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Hatch must have at least one valid boundary loop".to_string(),
            ));
        }

        normalized_loops.sort_by(|left, right| {
            Self::ring_area(right)
                .abs()
                .partial_cmp(&Self::ring_area(left).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let semantics = Self::classify_path_semantics(&normalized_loops);

        // Convert Vec<Vec<Point2D>> to Vec<HatchBoundaryPath>
        let boundary_paths: Vec<HatchBoundaryPath> = normalized_loops
            .iter()
            .map(|points| HatchBoundaryPath::Polyline {
                vertices: points.clone(),
                bulges: vec![0.0; points.len()],
                closed: true,
            })
            .collect();

        let entity = Entity::Hatch {
            id: entity_id,
            boundary_paths,
            boundary_semantics: semantics,
            fill_rule: HatchFillRule::EvenOdd,
            pattern_name: self.pattern_name.clone(),
            solid_fill: self.solid,
            associative: false,
            pattern_type: if self.solid {
                HatchPatternType::Solid
            } else {
                HatchPatternType::Predefined
            },
            pattern_angle: 0.0,
            pattern_scale: 1.0,
            pattern_double: false,
            style: self.style.clone(),
            layer: self.layer.clone(),
        };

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
            Err(CommandError::UndoFailed(
                "No entity ID stored for undo".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        format!(
            "Draw hatch with {} boundary paths",
            self.boundary_paths.len()
        )
    }

    fn command_type(&self) -> &'static str {
        "draw_hatch"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.boundary_paths.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Hatch must have at least one boundary path".to_string(),
            ));
        }
        for path in &self.boundary_paths {
            if path.len() < 3 {
                return Err(CommandError::ValidationFailed(
                    "Boundary path must have at least 3 points".to_string(),
                ));
            }
        }
        if self.layer.is_empty() {
            return Err(CommandError::ValidationFailed(
                "Layer name cannot be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command for detecting closed boundaries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectBoundaryCommand {
    pub pick_point: Point2D,
    pub tolerance: f64,
}

impl DetectBoundaryCommand {
    pub fn new(pick_point: Point2D, tolerance: f64) -> Self {
        Self {
            pick_point,
            tolerance,
        }
    }
}

impl Command for DetectBoundaryCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        // This is a query command that doesn't modify geometry
        // In a full implementation, this would analyze the geometry to find closed boundaries
        // For now, return an empty delta
        Ok(GeometryDelta::new())
    }

    fn undo(&self) -> Result<GeometryDelta, CommandError> {
        Ok(GeometryDelta::new())
    }

    fn description(&self) -> String {
        format!(
            "Detect boundary at ({:.2}, {:.2})",
            self.pick_point.x, self.pick_point.y
        )
    }

    fn command_type(&self) -> &'static str {
        "detect_boundary"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn validate(&self) -> Result<(), CommandError> {
        if self.tolerance <= 0.0 {
            return Err(CommandError::ValidationFailed(
                "Tolerance must be positive".to_string(),
            ));
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Factory for creating drawing commands from serialized data
pub struct DrawingCommandFactory;

impl CommandFactory for DrawingCommandFactory {
    fn create_command(
        &self,
        serializable: &SerializableCommand,
    ) -> Result<Box<dyn Command>, CommandError> {
        match serializable.command_type.as_str() {
            "draw_line" => {
                let cmd: DrawLineCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_circle" => {
                let cmd: DrawCircleCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_rectangle" => {
                let cmd: DrawRectangleCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_polygon" => {
                let cmd: DrawPolygonCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_arc" => {
                let cmd: DrawArcCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_ellipse" => {
                let cmd: DrawEllipseCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_spline" => {
                let cmd: DrawSplineCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_point" => {
                let cmd: DrawPointCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_multiple_points" => {
                let cmd: DrawMultiplePointsCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_construction_line" => {
                let cmd: DrawConstructionLineCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_ray" => {
                let cmd: DrawRayCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_hatch" => {
                let cmd: DrawHatchCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "draw_polyline" => {
                let cmd: DrawPolylineCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            "detect_boundary" => {
                let cmd: DetectBoundaryCommand = serde_json::from_str(&serializable.data)?;
                Ok(Box::new(cmd))
            }
            _ => Err(CommandError::SerializationError(serde_json::Error::io(
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Unknown command type: {}", serializable.command_type),
                ),
            ))),
        }
    }

    fn supported_types(&self) -> Vec<&'static str> {
        vec![
            "draw_line",
            "draw_circle",
            "draw_rectangle",
            "draw_polygon",
            "draw_arc",
            "draw_ellipse",
            "draw_spline",
            "draw_point",
            "draw_multiple_points",
            "draw_construction_line",
            "draw_ray",
            "draw_hatch",
            "draw_polyline",
            "detect_boundary",
        ]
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

        if let Entity::Line {
            start: line_start,
            end: line_end,
            ..
        } = &delta.added[0]
        {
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

        if let Entity::Circle {
            center: circle_center,
            radius: circle_radius,
            ..
        } = &delta.added[0]
        {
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
            "test".to_string(),
        );
        assert!(invalid_line.validate().is_err());

        // Test invalid circle (negative radius)
        let invalid_circle = DrawCircleCommand::new(
            Point2D::new(0.0, 0.0),
            -1.0,
            LineStyle::default(),
            "test".to_string(),
        );
        assert!(invalid_circle.validate().is_err());
    }

    #[test]
    fn test_parameter_collector() {
        let mut collector = CommandParameterCollector::new_line_command();

        assert!(!collector.is_complete());
        assert!(collector.current_prompt().is_some());

        collector
            .add_parameter(CommandParameter::Point(Point2D::new(0.0, 0.0)))
            .unwrap();
        collector
            .add_parameter(CommandParameter::Point(Point2D::new(10.0, 10.0)))
            .unwrap();

        assert!(collector.is_complete());

        let command = collector
            .create_command(LineStyle::default(), "test".to_string())
            .unwrap();
        assert_eq!(command.command_type(), "draw_line");
    }

    #[test]
    fn test_command_serialization() {
        let cmd = DrawLineCommand::new(
            Point2D::new(1.0, 2.0),
            Point2D::new(3.0, 4.0),
            LineStyle::default(),
            "test".to_string(),
        );

        let _serialized = Command::serialize(&cmd).unwrap();
        let factory = DrawingCommandFactory;
        let serializable = SerializableCommand::new(&cmd).unwrap();
        let deserialized = factory.create_command(&serializable).unwrap();

        assert_eq!(cmd.command_type(), deserialized.command_type());
        assert_eq!(cmd.description(), deserialized.description());
    }

    #[test]
    fn test_hatch_semantics_detects_island_loop() {
        let outer = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
            Point2D::new(0.0, 10.0),
        ];
        let inner = vec![
            Point2D::new(3.0, 3.0),
            Point2D::new(7.0, 3.0),
            Point2D::new(7.0, 7.0),
            Point2D::new(3.0, 7.0),
        ];

        let command =
            DrawHatchCommand::solid(vec![outer, inner], LineStyle::default(), "0".to_string());
        let delta = command.execute().expect("hatch command should succeed");

        let hatch = match &delta.added[0] {
            Entity::Hatch {
                boundary_semantics, ..
            } => boundary_semantics,
            _ => panic!("expected hatch entity"),
        };

        let outer_count = hatch.iter().filter(|semantic| semantic.is_outer).count();
        let island_count = hatch.iter().filter(|semantic| semantic.is_island).count();

        assert_eq!(outer_count, 1, "expected one outer ring");
        assert_eq!(island_count, 1, "expected one island ring");
    }

    #[test]
    fn test_hatch_semantics_disjoint_loops_are_outers() {
        let left = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(2.0, 0.0),
            Point2D::new(2.0, 2.0),
            Point2D::new(0.0, 2.0),
        ];
        let right = vec![
            Point2D::new(5.0, 0.0),
            Point2D::new(7.0, 0.0),
            Point2D::new(7.0, 2.0),
            Point2D::new(5.0, 2.0),
        ];

        let command =
            DrawHatchCommand::solid(vec![left, right], LineStyle::default(), "0".to_string());
        let delta = command.execute().expect("hatch command should succeed");

        let hatch = match &delta.added[0] {
            Entity::Hatch {
                boundary_semantics, ..
            } => boundary_semantics,
            _ => panic!("expected hatch entity"),
        };

        assert_eq!(hatch.len(), 2);
        assert!(hatch.iter().all(|semantic| semantic.is_outer));
        assert!(hatch.iter().all(|semantic| !semantic.is_island));
    }
}
