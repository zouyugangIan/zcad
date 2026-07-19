use crate::*;
use serde::{Deserialize, Serialize};
use std::any::Any;
use uuid::Uuid;

/// Command to create a linear dimension (horizontal, vertical, or aligned)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearDimensionCommand {
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub dimension_line_point: Point2D,
    pub dimension_type: LinearDimensionType,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinearDimensionType {
    Horizontal,
    Vertical,
    Aligned,
}

impl LinearDimensionCommand {
    pub fn new(
        start_point: Point2D,
        end_point: Point2D,
        dimension_line_point: Point2D,
        dimension_type: LinearDimensionType,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            start_point,
            end_point,
            dimension_line_point,
            dimension_type,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for LinearDimensionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let measurement = match self.dimension_type {
            LinearDimensionType::Horizontal => (self.end_point.x - self.start_point.x).abs(),
            LinearDimensionType::Vertical => (self.end_point.y - self.start_point.y).abs(),
            LinearDimensionType::Aligned => {
                let dx = self.end_point.x - self.start_point.x;
                let dy = self.end_point.y - self.start_point.y;
                (dx * dx + dy * dy).sqrt()
            }
        };

        let (definition_point, text_midpoint, dimension_type, rotation) = match self.dimension_type
        {
            LinearDimensionType::Horizontal => {
                let mid_x = (self.start_point.x + self.end_point.x) / 2.0;
                (
                    self.dimension_line_point,
                    Point2D::new(mid_x, self.dimension_line_point.y),
                    DimensionType::Linear,
                    0.0,
                )
            }
            LinearDimensionType::Vertical => {
                let mid_y = (self.start_point.y + self.end_point.y) / 2.0;
                (
                    self.dimension_line_point,
                    Point2D::new(self.dimension_line_point.x, mid_y),
                    DimensionType::Linear,
                    std::f64::consts::FRAC_PI_2,
                )
            }
            LinearDimensionType::Aligned => {
                let axis = Point2D::new(
                    self.end_point.x - self.start_point.x,
                    self.end_point.y - self.start_point.y,
                );
                let length = axis.x.hypot(axis.y);
                let unit = if length > 1.0e-12 {
                    Point2D::new(axis.x / length, axis.y / length)
                } else {
                    Point2D::new(1.0, 0.0)
                };
                let normal = Point2D::new(-unit.y, unit.x);
                let requested_offset = Point2D::new(
                    self.dimension_line_point.x - self.start_point.x,
                    self.dimension_line_point.y - self.start_point.y,
                );
                let offset = requested_offset.x * normal.x + requested_offset.y * normal.y;
                let line_anchor = Point2D::new(
                    self.start_point.x + normal.x * offset,
                    self.start_point.y + normal.y * offset,
                );
                let measured_midpoint = Point2D::new(
                    (self.start_point.x + self.end_point.x) * 0.5,
                    (self.start_point.y + self.end_point.y) * 0.5,
                );
                (
                    line_anchor,
                    Point2D::new(
                        measured_midpoint.x + normal.x * offset,
                        measured_midpoint.y + normal.y * offset,
                    ),
                    DimensionType::Aligned,
                    unit.y.atan2(unit.x),
                )
            }
        };

        let entity = Entity::Dimension {
            id: Uuid::new_v4(),
            dimension_type,
            geometry_block: None,
            definition_point,
            text_midpoint,
            definition_point_1: Some(self.start_point),
            definition_point_2: Some(self.end_point),
            definition_point_3: None,
            text: "<>".to_string(),
            text_rotation: rotation,
            dimension_style: "STANDARD".to_string(),
            measurement,
            style: self.style.clone(),
            layer: self.layer.clone(),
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
        format!("Create {:?} dimension", self.dimension_type)
    }

    fn command_type(&self) -> &'static str {
        "linear_dimension"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create an angular dimension
///
/// AutoCAD DXF Angular Dimension uses:
/// - vertex: The angle vertex (center point)
/// - first_point: First extension line endpoint (Group 13,23,33)
/// - second_point: Second extension line endpoint (Group 14,24,34)
/// - arc_point: Point on the dimension arc (Group 15,25,35)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AngularDimensionCommand {
    pub vertex: Point2D,
    pub first_point: Point2D,
    pub second_point: Point2D,
    pub arc_point: Point2D,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

impl AngularDimensionCommand {
    pub fn new(
        vertex: Point2D,
        first_point: Point2D,
        second_point: Point2D,
        arc_point: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            vertex,
            first_point,
            second_point,
            arc_point,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for AngularDimensionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let dx1 = self.first_point.x - self.vertex.x;
        let dy1 = self.first_point.y - self.vertex.y;
        let dx2 = self.second_point.x - self.vertex.x;
        let dy2 = self.second_point.y - self.vertex.y;

        let angle1 = dy1.atan2(dx1);
        let angle2 = dy2.atan2(dx2);
        let mut angle_diff = (angle2 - angle1).abs();

        if angle_diff > std::f64::consts::PI {
            angle_diff = 2.0 * std::f64::consts::PI - angle_diff;
        }

        let angle_degrees = angle_diff.to_degrees();

        let entity = Entity::Dimension {
            id: Uuid::new_v4(),
            dimension_type: DimensionType::Angular,
            geometry_block: None,
            definition_point: self.vertex,
            text_midpoint: self.arc_point,
            definition_point_1: Some(self.first_point), // First extension line endpoint
            definition_point_2: Some(self.second_point), // Second extension line endpoint
            definition_point_3: Some(self.arc_point),   // Point on dimension arc
            text: "<>".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement: angle_degrees,
            style: self.style.clone(),
            layer: self.layer.clone(),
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
        "Create angular dimension".to_string()
    }

    fn command_type(&self) -> &'static str {
        "angular_dimension"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create a radial dimension (radius or diameter)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadialDimensionCommand {
    pub center: Point2D,
    pub point_on_circle: Point2D,
    pub text_position: Point2D,
    pub is_diameter: bool,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

impl RadialDimensionCommand {
    pub fn new(
        center: Point2D,
        point_on_circle: Point2D,
        text_position: Point2D,
        is_diameter: bool,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            center,
            point_on_circle,
            text_position,
            is_diameter,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for RadialDimensionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let dx = self.point_on_circle.x - self.center.x;
        let dy = self.point_on_circle.y - self.center.y;
        let radius = (dx * dx + dy * dy).sqrt();

        let measurement = if self.is_diameter {
            radius * 2.0
        } else {
            radius
        };
        let dimension_type = if self.is_diameter {
            DimensionType::Diameter
        } else {
            DimensionType::Radial
        };

        let entity = Entity::Dimension {
            id: Uuid::new_v4(),
            dimension_type,
            geometry_block: None,
            definition_point: self.center,
            text_midpoint: self.text_position,
            definition_point_1: Some(self.point_on_circle),
            definition_point_2: None,
            definition_point_3: None,
            text: "<>".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement,
            style: self.style.clone(),
            layer: self.layer.clone(),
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
        if self.is_diameter {
            "Create diameter dimension".to_string()
        } else {
            "Create radius dimension".to_string()
        }
    }

    fn command_type(&self) -> &'static str {
        if self.is_diameter {
            "diameter_dimension"
        } else {
            "radius_dimension"
        }
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create an arc length dimension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcLengthDimensionCommand {
    pub center: Point2D,
    pub start_point: Point2D,
    pub end_point: Point2D,
    pub text_position: Point2D,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

impl ArcLengthDimensionCommand {
    pub fn new(
        center: Point2D,
        start_point: Point2D,
        end_point: Point2D,
        text_position: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            center,
            start_point,
            end_point,
            text_position,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for ArcLengthDimensionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let dx1 = self.start_point.x - self.center.x;
        let dy1 = self.start_point.y - self.center.y;
        let radius = (dx1 * dx1 + dy1 * dy1).sqrt();

        let start_angle = dy1.atan2(dx1);
        let dx2 = self.end_point.x - self.center.x;
        let dy2 = self.end_point.y - self.center.y;
        let end_angle = dy2.atan2(dx2);

        let mut arc_angle = (end_angle - start_angle).abs();
        if arc_angle > std::f64::consts::PI {
            arc_angle = 2.0 * std::f64::consts::PI - arc_angle;
        }

        let arc_length = radius * arc_angle;
        let entity = Entity::Dimension {
            id: Uuid::new_v4(),
            dimension_type: DimensionType::ArcLength,
            geometry_block: None,
            definition_point: self.center,
            text_midpoint: self.text_position,
            definition_point_1: Some(self.start_point),
            definition_point_2: Some(self.end_point),
            definition_point_3: Some(self.text_position),
            text: "<>".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement: arc_length,
            style: self.style.clone(),
            layer: self.layer.clone(),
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
        "Create arc length dimension".to_string()
    }

    fn command_type(&self) -> &'static str {
        "arc_length_dimension"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Command to create an ordinate dimension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrdinateDimensionCommand {
    pub feature_point: Point2D,
    pub leader_endpoint: Point2D,
    pub is_x_ordinate: bool,
    pub datum_point: Point2D,
    pub style: LineStyle,
    pub layer: String,
    created_entity_id: Option<EntityId>,
}

impl OrdinateDimensionCommand {
    pub fn new(
        feature_point: Point2D,
        leader_endpoint: Point2D,
        is_x_ordinate: bool,
        datum_point: Point2D,
        style: LineStyle,
        layer: String,
    ) -> Self {
        Self {
            feature_point,
            leader_endpoint,
            is_x_ordinate,
            datum_point,
            style,
            layer,
            created_entity_id: None,
        }
    }
}

impl Command for OrdinateDimensionCommand {
    fn execute(&self) -> Result<GeometryDelta, CommandError> {
        let mut delta = GeometryDelta::new();

        let measurement = if self.is_x_ordinate {
            self.feature_point.x - self.datum_point.x
        } else {
            self.feature_point.y - self.datum_point.y
        };

        let entity = Entity::Dimension {
            id: Uuid::new_v4(),
            dimension_type: DimensionType::Ordinate,
            geometry_block: None,
            definition_point: self.feature_point,
            text_midpoint: self.leader_endpoint,
            definition_point_1: Some(self.datum_point),
            definition_point_2: None,
            definition_point_3: None,
            text: "<>".to_string(),
            text_rotation: 0.0,
            dimension_style: "STANDARD".to_string(),
            measurement,
            style: self.style.clone(),
            layer: self.layer.clone(),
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
        if self.is_x_ordinate {
            "Create X ordinate dimension".to_string()
        } else {
            "Create Y ordinate dimension".to_string()
        }
    }

    fn command_type(&self) -> &'static str {
        "ordinate_dimension"
    }

    fn serialize(&self) -> Result<String, CommandError> {
        serde_json::to_string(self).map_err(CommandError::from)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

// Note: DimensionStyle is re-exported from hycad_core_types
// Use hycad_core_types::DimensionStyle for dimension styling configuration

#[cfg(test)]
mod tests {
    use super::*;

    fn created_dimension(command: &LinearDimensionCommand) -> Entity {
        let delta = command.execute().expect("dimension command");
        assert_eq!(delta.added.len(), 1, "a dimension is one atomic entity");
        assert!(delta.modified.is_empty());
        assert!(delta.removed.is_empty());
        delta.added.into_iter().next().unwrap()
    }

    #[test]
    fn aligned_command_places_definition_and_text_on_requested_parallel_line() {
        let command = LinearDimensionCommand::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0),
            Point2D::new(0.0, 10.0),
            LinearDimensionType::Aligned,
            LineStyle::default(),
            "0".to_string(),
        );

        let Entity::Dimension {
            dimension_type,
            definition_point,
            text_midpoint,
            text,
            text_rotation,
            ..
        } = created_dimension(&command)
        else {
            panic!("expected dimension");
        };
        assert_eq!(dimension_type, DimensionType::Aligned);
        assert!((definition_point.x + 5.0).abs() < 1.0e-9);
        assert!((definition_point.y - 5.0).abs() < 1.0e-9);
        assert!(text_midpoint.x.abs() < 1.0e-9);
        assert!((text_midpoint.y - 10.0).abs() < 1.0e-9);
        assert_eq!(text, "<>");
        assert!((text_rotation - std::f64::consts::FRAC_PI_4).abs() < 1.0e-9);
    }

    #[test]
    fn vertical_command_uses_dimension_line_point_and_vertical_axis() {
        let line_point = Point2D::new(25.0, 7.0);
        let command = LinearDimensionCommand::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(0.0, 20.0),
            line_point,
            LinearDimensionType::Vertical,
            LineStyle::default(),
            "0".to_string(),
        );
        let Entity::Dimension {
            definition_point,
            text_midpoint,
            text_rotation,
            ..
        } = created_dimension(&command)
        else {
            panic!("expected dimension");
        };
        assert_eq!(definition_point, line_point);
        assert_eq!(text_midpoint, Point2D::new(25.0, 10.0));
        assert!((text_rotation - std::f64::consts::FRAC_PI_2).abs() < 1.0e-9);
    }

    #[test]
    fn arc_length_command_remains_one_associative_semantic_dimension() {
        let text_position = Point2D::new(8.0, 8.0);
        let command = ArcLengthDimensionCommand::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(0.0, 10.0),
            text_position,
            LineStyle::default(),
            "0".to_string(),
        );

        let delta = command.execute().expect("arc length dimension command");
        assert_eq!(delta.added.len(), 1, "a dimension is one atomic entity");
        assert!(delta.modified.is_empty());
        assert!(delta.removed.is_empty());

        let Entity::Dimension {
            dimension_type,
            definition_point,
            definition_point_1,
            definition_point_2,
            definition_point_3,
            text_midpoint,
            text,
            measurement,
            ..
        } = &delta.added[0]
        else {
            panic!("expected dimension");
        };
        assert_eq!(*dimension_type, DimensionType::ArcLength);
        assert_eq!(*definition_point, Point2D::new(0.0, 0.0));
        assert_eq!(*definition_point_1, Some(Point2D::new(10.0, 0.0)));
        assert_eq!(*definition_point_2, Some(Point2D::new(0.0, 10.0)));
        assert_eq!(*definition_point_3, Some(text_position));
        assert_eq!(*text_midpoint, text_position);
        assert_eq!(text, "<>");
        assert!((*measurement - 5.0 * std::f64::consts::PI).abs() < 1.0e-9);
    }
}
