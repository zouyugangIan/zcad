use crate::{Entity, Point2D, LineStyle};
use uuid::Uuid;
use std::f64::consts::PI;

/// Tessellates complex entities into simple primitives (lines and circles)
pub struct EntityTessellator {
    /// Number of segments to use for curves
    curve_segments: usize,
}

impl EntityTessellator {
    pub fn new() -> Self {
        Self {
            curve_segments: 32, // Default: 32 segments for smooth curves
        }
    }

    pub fn with_segments(curve_segments: usize) -> Self {
        Self {
            curve_segments: curve_segments.max(8).min(128), // Clamp between 8-128
        }
    }

    /// Tessellate an entity into simple primitives
    pub fn tessellate(&self, entity: &Entity) -> Vec<Entity> {
        match entity {
            // Simple entities pass through unchanged
            Entity::Line { .. } | Entity::Circle { .. } | Entity::Arc { .. } => {
                vec![entity.clone()]
            }

            // Polyline -> multiple lines
            Entity::Polyline {
                id,
                points,
                closed,
                style,
                layer,
            } => self.tessellate_polyline(points, *closed, style, layer),

            // Ellipse -> multiple line segments
            Entity::Ellipse {
                id,
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                layer,
            } => self.tessellate_ellipse(
                *center,
                *major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
                style,
                layer,
            ),

            // Text -> bounding box (simplified)
            Entity::Text {
                id,
                position,
                content,
                height,
                rotation,
                style,
                layer,
            } => self.tessellate_text(*position, *height, *rotation, style, layer),

            // Point -> small cross
            Entity::Point {
                id,
                position,
                style,
                layer,
            } => self.tessellate_point(*position, style, layer),
        }
    }

    /// Tessellate polyline into line segments
    fn tessellate_polyline(
        &self,
        points: &[Point2D],
        closed: bool,
        style: &LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        if points.len() < 2 {
            return vec![];
        }

        let mut lines = Vec::new();
        
        // Create lines between consecutive points
        for i in 0..points.len() - 1 {
            lines.push(Entity::Line {
                id: Uuid::new_v4(),
                start: points[i],
                end: points[i + 1],
                style: style.clone(),
                layer: layer.to_string(),
            });
        }

        // Close the polyline if needed
        if closed && points.len() > 2 {
            lines.push(Entity::Line {
                id: Uuid::new_v4(),
                start: *points.last().unwrap(),
                end: points[0],
                style: style.clone(),
                layer: layer.to_string(),
            });
        }

        lines
    }

    /// Tessellate ellipse into line segments
    fn tessellate_ellipse(
        &self,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
        style: &LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        let mut lines = Vec::new();

        // Calculate major and minor axis lengths
        let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        let minor_length = major_length * minor_axis_ratio;

        // Calculate rotation angle of major axis
        let rotation = major_axis.y.atan2(major_axis.x);

        // Determine angle range
        let mut angle_start = start_angle;
        let mut angle_end = end_angle;
        
        // Normalize angles
        if angle_end < angle_start {
            angle_end += 2.0 * PI;
        }
        
        let angle_range = angle_end - angle_start;
        let is_full_ellipse = angle_range >= 2.0 * PI - 0.001;

        // Calculate number of segments based on arc length
        let segments = if is_full_ellipse {
            self.curve_segments
        } else {
            ((angle_range / (2.0 * PI)) * self.curve_segments as f64).ceil() as usize
        }.max(8);

        let angle_step = angle_range / segments as f64;

        // Generate points along the ellipse
        let mut prev_point = None;
        for i in 0..=segments {
            let t = angle_start + angle_step * i as f64;
            
            // Parametric ellipse equation
            let x = major_length * t.cos();
            let y = minor_length * t.sin();

            // Rotate and translate
            let rotated_x = x * rotation.cos() - y * rotation.sin();
            let rotated_y = x * rotation.sin() + y * rotation.cos();

            let point = Point2D::new(center.x + rotated_x, center.y + rotated_y);

            if let Some(prev) = prev_point {
                lines.push(Entity::Line {
                    id: Uuid::new_v4(),
                    start: prev,
                    end: point,
                    style: style.clone(),
                    layer: layer.to_string(),
                });
            }

            prev_point = Some(point);
        }

        lines
    }

    /// Tessellate text into a bounding box (simplified representation)
    fn tessellate_text(
        &self,
        position: Point2D,
        height: f64,
        rotation: f64,
        style: &LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        // Create a simple box to represent text
        let width = height * 5.0; // Approximate width
        
        let corners = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(width, 0.0),
            Point2D::new(width, height),
            Point2D::new(0.0, height),
        ];

        // Rotate and translate corners
        let rotated_corners: Vec<Point2D> = corners
            .iter()
            .map(|p| {
                let x = p.x * rotation.cos() - p.y * rotation.sin();
                let y = p.x * rotation.sin() + p.y * rotation.cos();
                Point2D::new(position.x + x, position.y + y)
            })
            .collect();

        // Create box lines
        vec![
            Entity::Line {
                id: Uuid::new_v4(),
                start: rotated_corners[0],
                end: rotated_corners[1],
                style: style.clone(),
                layer: layer.to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: rotated_corners[1],
                end: rotated_corners[2],
                style: style.clone(),
                layer: layer.to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: rotated_corners[2],
                end: rotated_corners[3],
                style: style.clone(),
                layer: layer.to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: rotated_corners[3],
                end: rotated_corners[0],
                style: style.clone(),
                layer: layer.to_string(),
            },
        ]
    }

    /// Tessellate point into a small cross
    fn tessellate_point(
        &self,
        position: Point2D,
        style: &LineStyle,
        layer: &str,
    ) -> Vec<Entity> {
        let size = 0.5; // Cross size

        vec![
            // Horizontal line
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(position.x - size, position.y),
                end: Point2D::new(position.x + size, position.y),
                style: style.clone(),
                layer: layer.to_string(),
            },
            // Vertical line
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(position.x, position.y - size),
                end: Point2D::new(position.x, position.y + size),
                style: style.clone(),
                layer: layer.to_string(),
            },
        ]
    }
}

impl Default for EntityTessellator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_polyline_tessellation() {
        let tessellator = EntityTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        ];

        let polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points,
            closed: false,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        let result = tessellator.tessellate(&polyline);
        assert_eq!(result.len(), 2); // 3 points = 2 lines
    }

    #[test]
    fn test_closed_polyline_tessellation() {
        let tessellator = EntityTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 0.0),
            Point2D::new(10.0, 10.0),
        ];

        let polyline = Entity::Polyline {
            id: Uuid::new_v4(),
            points,
            closed: true,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };

        let result = tessellator.tessellate(&polyline);
        assert_eq!(result.len(), 3); // 3 points closed = 3 lines
    }
}
