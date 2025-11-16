use crate::{Point2D, Entity};
use std::f64::consts::PI;

/// Object snap types supported by the system
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OSnapMode {
    /// Snap to endpoints of lines, arcs, polylines
    Endpoint,
    /// Snap to midpoint of lines, arcs
    Midpoint,
    /// Snap to center of circles, arcs, ellipses
    Center,
    /// Snap to intersection points between entities
    Intersection,
    /// Snap to perpendicular point on entity
    Perpendicular,
    /// Snap to tangent point on curves
    Tangent,
    /// Snap to nearest point on entity
    Nearest,
    /// Snap to point entities
    Node,
}

/// Result of a snap operation
#[derive(Debug, Clone)]
pub struct SnapResult {
    pub point: Point2D,
    pub mode: OSnapMode,
    pub entity_id: uuid::Uuid,
    pub distance: f64,
}

/// Object snap system for precise point selection
pub struct OSnapSystem {
    /// Active snap modes
    active_modes: Vec<OSnapMode>,
    /// Snap aperture size (in screen pixels)
    aperture_size: f64,
    /// Whether osnap is enabled
    enabled: bool,
}

impl OSnapSystem {
    /// Create a new object snap system with default settings
    pub fn new() -> Self {
        Self {
            active_modes: vec![
                OSnapMode::Endpoint,
                OSnapMode::Midpoint,
                OSnapMode::Center,
                OSnapMode::Intersection,
            ],
            aperture_size: 10.0,
            enabled: true,
        }
    }
    
    /// Enable or disable object snap
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    
    /// Check if object snap is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    
    /// Set active snap modes
    pub fn set_active_modes(&mut self, modes: Vec<OSnapMode>) {
        self.active_modes = modes;
    }
    
    /// Get active snap modes
    pub fn active_modes(&self) -> &[OSnapMode] {
        &self.active_modes
    }
    
    /// Set aperture size
    pub fn set_aperture_size(&mut self, size: f64) {
        self.aperture_size = size;
    }
    
    /// Find the best snap point near the cursor position
    pub fn find_snap_point(
        &self,
        cursor: Point2D,
        entities: &[Entity],
        scale: f64,
    ) -> Option<SnapResult> {
        if !self.enabled || self.active_modes.is_empty() {
            return None;
        }
        
        let aperture_world = self.aperture_size / scale;
        let mut best_snap: Option<SnapResult> = None;
        
        for entity in entities {
            for mode in &self.active_modes {
                if let Some(snap) = self.snap_to_entity(cursor, entity, *mode, aperture_world) {
                    if best_snap.is_none() || snap.distance < best_snap.as_ref().unwrap().distance {
                        best_snap = Some(snap);
                    }
                }
            }
        }
        
        best_snap
    }
    
    /// Snap to a specific entity with a given mode
    fn snap_to_entity(
        &self,
        cursor: Point2D,
        entity: &Entity,
        mode: OSnapMode,
        aperture: f64,
    ) -> Option<SnapResult> {
        match mode {
            OSnapMode::Endpoint => self.snap_endpoint(cursor, entity, aperture),
            OSnapMode::Midpoint => self.snap_midpoint(cursor, entity, aperture),
            OSnapMode::Center => self.snap_center(cursor, entity, aperture),
            OSnapMode::Intersection => None, // Requires multiple entities
            OSnapMode::Perpendicular => self.snap_perpendicular(cursor, entity, aperture),
            OSnapMode::Tangent => self.snap_tangent(cursor, entity, aperture),
            OSnapMode::Nearest => self.snap_nearest(cursor, entity, aperture),
            OSnapMode::Node => self.snap_node(cursor, entity, aperture),
        }
    }
    
    /// Snap to endpoint of entity
    fn snap_endpoint(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        let candidates = match entity {
            Entity::Line { start, end, .. } => vec![*start, *end],
            Entity::Arc { center, radius, start_angle, end_angle, .. } => {
                vec![
                    Point2D::new(
                        center.x + radius * start_angle.cos(),
                        center.y + radius * start_angle.sin(),
                    ),
                    Point2D::new(
                        center.x + radius * end_angle.cos(),
                        center.y + radius * end_angle.sin(),
                    ),
                ]
            }
            Entity::Polyline { points, .. } => {
                if points.is_empty() {
                    return None;
                }
                vec![points[0], points[points.len() - 1]]
            }
            Entity::Spline { control_points, .. } => {
                if control_points.is_empty() {
                    return None;
                }
                vec![control_points[0], control_points[control_points.len() - 1]]
            }
            Entity::Ray { start, .. } => vec![*start],
            _ => return None,
        };
        
        self.find_closest_point(cursor, &candidates, entity.id(), OSnapMode::Endpoint, aperture)
    }
    
    /// Snap to midpoint of entity
    fn snap_midpoint(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        let midpoint = match entity {
            Entity::Line { start, end, .. } => {
                Point2D::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0)
            }
            Entity::Arc { center, radius, start_angle, end_angle, .. } => {
                let mid_angle = (start_angle + end_angle) / 2.0;
                Point2D::new(
                    center.x + radius * mid_angle.cos(),
                    center.y + radius * mid_angle.sin(),
                )
            }
            Entity::Polyline { points, .. } => {
                if points.len() < 2 {
                    return None;
                }
                // Midpoint of first segment
                Point2D::new(
                    (points[0].x + points[1].x) / 2.0,
                    (points[0].y + points[1].y) / 2.0,
                )
            }
            _ => return None,
        };
        
        let distance = cursor.distance_to(&midpoint);
        if distance <= aperture {
            Some(SnapResult {
                point: midpoint,
                mode: OSnapMode::Midpoint,
                entity_id: entity.id(),
                distance,
            })
        } else {
            None
        }
    }
    
    /// Snap to center of circular entities
    fn snap_center(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        let center = match entity {
            Entity::Circle { center, .. } => *center,
            Entity::Arc { center, .. } => *center,
            Entity::Ellipse { center, .. } => *center,
            _ => return None,
        };
        
        let distance = cursor.distance_to(&center);
        if distance <= aperture {
            Some(SnapResult {
                point: center,
                mode: OSnapMode::Center,
                entity_id: entity.id(),
                distance,
            })
        } else {
            None
        }
    }
    
    /// Snap to perpendicular point on entity
    fn snap_perpendicular(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        match entity {
            Entity::Line { start, end, .. } => {
                let perp_point = Self::perpendicular_point_on_line(cursor, *start, *end);
                let distance = cursor.distance_to(&perp_point);
                if distance <= aperture {
                    Some(SnapResult {
                        point: perp_point,
                        mode: OSnapMode::Perpendicular,
                        entity_id: entity.id(),
                        distance,
                    })
                } else {
                    None
                }
            }
            Entity::Circle { center, radius, .. } => {
                // Perpendicular to circle is along the radius
                let dx = cursor.x - center.x;
                let dy = cursor.y - center.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 1e-10 {
                    return None;
                }
                let perp_point = Point2D::new(
                    center.x + (dx / dist) * radius,
                    center.y + (dy / dist) * radius,
                );
                let distance = cursor.distance_to(&perp_point);
                if distance <= aperture {
                    Some(SnapResult {
                        point: perp_point,
                        mode: OSnapMode::Perpendicular,
                        entity_id: entity.id(),
                        distance,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    
    /// Snap to tangent point on curves
    fn snap_tangent(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        match entity {
            Entity::Circle { center, radius, .. } | Entity::Arc { center, radius, .. } => {
                // Tangent point is perpendicular to radius at cursor direction
                let dx = cursor.x - center.x;
                let dy = cursor.y - center.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 1e-10 {
                    return None;
                }
                
                // Two tangent points from external point
                let d = dist;
                if d < *radius {
                    return None; // Inside circle, no tangent
                }
                
                let angle_to_cursor = dy.atan2(dx);
                let tangent_angle = (radius / d).asin();
                
                // Two possible tangent points
                let angle1 = angle_to_cursor + tangent_angle;
                let angle2 = angle_to_cursor - tangent_angle;
                
                let tangent1 = Point2D::new(
                    center.x + radius * angle1.cos(),
                    center.y + radius * angle1.sin(),
                );
                let tangent2 = Point2D::new(
                    center.x + radius * angle2.cos(),
                    center.y + radius * angle2.sin(),
                );
                
                let dist1 = cursor.distance_to(&tangent1);
                let dist2 = cursor.distance_to(&tangent2);
                
                let (point, distance) = if dist1 < dist2 {
                    (tangent1, dist1)
                } else {
                    (tangent2, dist2)
                };
                
                if distance <= aperture {
                    Some(SnapResult {
                        point,
                        mode: OSnapMode::Tangent,
                        entity_id: entity.id(),
                        distance,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    
    /// Snap to nearest point on entity
    fn snap_nearest(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        let nearest = match entity {
            Entity::Line { start, end, .. } => {
                Self::nearest_point_on_line(cursor, *start, *end)
            }
            Entity::Circle { center, radius, .. } => {
                let dx = cursor.x - center.x;
                let dy = cursor.y - center.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < 1e-10 {
                    *center
                } else {
                    Point2D::new(
                        center.x + (dx / dist) * radius,
                        center.y + (dy / dist) * radius,
                    )
                }
            }
            Entity::Arc { center, radius, start_angle, end_angle, .. } => {
                let dx = cursor.x - center.x;
                let dy = cursor.y - center.y;
                let angle = dy.atan2(dx);
                
                // Normalize angle to arc range
                let normalized_angle = Self::normalize_angle_to_arc(angle, *start_angle, *end_angle);
                
                Point2D::new(
                    center.x + radius * normalized_angle.cos(),
                    center.y + radius * normalized_angle.sin(),
                )
            }
            Entity::Polyline { points, .. } => {
                if points.is_empty() {
                    return None;
                }
                let mut nearest = points[0];
                let mut min_dist = cursor.distance_to(&points[0]);
                
                for i in 0..points.len() - 1 {
                    let point_on_segment = Self::nearest_point_on_line(cursor, points[i], points[i + 1]);
                    let dist = cursor.distance_to(&point_on_segment);
                    if dist < min_dist {
                        min_dist = dist;
                        nearest = point_on_segment;
                    }
                }
                nearest
            }
            _ => return None,
        };
        
        let distance = cursor.distance_to(&nearest);
        if distance <= aperture {
            Some(SnapResult {
                point: nearest,
                mode: OSnapMode::Nearest,
                entity_id: entity.id(),
                distance,
            })
        } else {
            None
        }
    }
    
    /// Snap to point entities
    fn snap_node(&self, cursor: Point2D, entity: &Entity, aperture: f64) -> Option<SnapResult> {
        match entity {
            Entity::Point { position, .. } => {
                let distance = cursor.distance_to(position);
                if distance <= aperture {
                    Some(SnapResult {
                        point: *position,
                        mode: OSnapMode::Node,
                        entity_id: entity.id(),
                        distance,
                    })
                } else {
                    None
                }
            }
            _ => None,
        }
    }
    
    /// Find intersection points between two entities
    pub fn find_intersections(
        &self,
        entity1: &Entity,
        entity2: &Entity,
        _aperture: f64,
    ) -> Vec<Point2D> {
        match (entity1, entity2) {
            (Entity::Line { start: s1, end: e1, .. }, Entity::Line { start: s2, end: e2, .. }) => {
                if let Some(point) = Self::line_line_intersection(*s1, *e1, *s2, *e2) {
                    vec![point]
                } else {
                    vec![]
                }
            }
            (Entity::Line { start, end, .. }, Entity::Circle { center, radius, .. }) |
            (Entity::Circle { center, radius, .. }, Entity::Line { start, end, .. }) => {
                Self::line_circle_intersection(*start, *end, *center, *radius)
            }
            (Entity::Circle { center: c1, radius: r1, .. }, Entity::Circle { center: c2, radius: r2, .. }) => {
                Self::circle_circle_intersection(*c1, *r1, *c2, *r2)
            }
            _ => vec![],
        }
    }
    
    // Helper methods
    
    fn find_closest_point(
        &self,
        cursor: Point2D,
        candidates: &[Point2D],
        entity_id: uuid::Uuid,
        mode: OSnapMode,
        aperture: f64,
    ) -> Option<SnapResult> {
        let mut best: Option<SnapResult> = None;
        
        for point in candidates {
            let distance = cursor.distance_to(point);
            if distance <= aperture {
                if best.is_none() || distance < best.as_ref().unwrap().distance {
                    best = Some(SnapResult {
                        point: *point,
                        mode,
                        entity_id,
                        distance,
                    });
                }
            }
        }
        
        best
    }
    
    fn perpendicular_point_on_line(point: Point2D, line_start: Point2D, line_end: Point2D) -> Point2D {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;
        let len_sq = dx * dx + dy * dy;
        
        if len_sq < 1e-10 {
            return line_start;
        }
        
        let t = ((point.x - line_start.x) * dx + (point.y - line_start.y) * dy) / len_sq;
        let t = t.max(0.0).min(1.0); // Clamp to line segment
        
        Point2D::new(
            line_start.x + t * dx,
            line_start.y + t * dy,
        )
    }
    
    fn nearest_point_on_line(point: Point2D, line_start: Point2D, line_end: Point2D) -> Point2D {
        Self::perpendicular_point_on_line(point, line_start, line_end)
    }
    
    fn normalize_angle_to_arc(angle: f64, start_angle: f64, end_angle: f64) -> f64 {
        let mut a = angle;
        while a < start_angle {
            a += 2.0 * PI;
        }
        while a > end_angle {
            a -= 2.0 * PI;
        }
        
        if a >= start_angle && a <= end_angle {
            a
        } else {
            // Choose closest endpoint
            let dist_start = (a - start_angle).abs();
            let dist_end = (a - end_angle).abs();
            if dist_start < dist_end {
                start_angle
            } else {
                end_angle
            }
        }
    }
    
    fn line_line_intersection(
        p1: Point2D,
        p2: Point2D,
        p3: Point2D,
        p4: Point2D,
    ) -> Option<Point2D> {
        let x1 = p1.x;
        let y1 = p1.y;
        let x2 = p2.x;
        let y2 = p2.y;
        let x3 = p3.x;
        let y3 = p3.y;
        let x4 = p4.x;
        let y4 = p4.y;
        
        let denom = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
        if denom.abs() < 1e-10 {
            return None; // Parallel lines
        }
        
        let t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denom;
        let u = -((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / denom;
        
        if t >= 0.0 && t <= 1.0 && u >= 0.0 && u <= 1.0 {
            Some(Point2D::new(
                x1 + t * (x2 - x1),
                y1 + t * (y2 - y1),
            ))
        } else {
            None
        }
    }
    
    fn line_circle_intersection(
        line_start: Point2D,
        line_end: Point2D,
        center: Point2D,
        radius: f64,
    ) -> Vec<Point2D> {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;
        let fx = line_start.x - center.x;
        let fy = line_start.y - center.y;
        
        let a = dx * dx + dy * dy;
        let b = 2.0 * (fx * dx + fy * dy);
        let c = fx * fx + fy * fy - radius * radius;
        
        let discriminant = b * b - 4.0 * a * c;
        
        if discriminant < 0.0 {
            return vec![];
        }
        
        let sqrt_disc = discriminant.sqrt();
        let t1 = (-b - sqrt_disc) / (2.0 * a);
        let t2 = (-b + sqrt_disc) / (2.0 * a);
        
        let mut intersections = vec![];
        
        if t1 >= 0.0 && t1 <= 1.0 {
            intersections.push(Point2D::new(
                line_start.x + t1 * dx,
                line_start.y + t1 * dy,
            ));
        }
        
        if t2 >= 0.0 && t2 <= 1.0 && (discriminant > 1e-10) {
            intersections.push(Point2D::new(
                line_start.x + t2 * dx,
                line_start.y + t2 * dy,
            ));
        }
        
        intersections
    }
    
    fn circle_circle_intersection(
        center1: Point2D,
        radius1: f64,
        center2: Point2D,
        radius2: f64,
    ) -> Vec<Point2D> {
        let dx = center2.x - center1.x;
        let dy = center2.y - center1.y;
        let dist = (dx * dx + dy * dy).sqrt();
        
        if dist < 1e-10 || dist > radius1 + radius2 || dist < (radius1 - radius2).abs() {
            return vec![];
        }
        
        let a = (radius1 * radius1 - radius2 * radius2 + dist * dist) / (2.0 * dist);
        let h = (radius1 * radius1 - a * a).sqrt();
        
        let px = center1.x + a * dx / dist;
        let py = center1.y + a * dy / dist;
        
        let intersections = vec![
            Point2D::new(px + h * dy / dist, py - h * dx / dist),
            Point2D::new(px - h * dy / dist, py + h * dx / dist),
        ];
        
        intersections
    }
}

impl Default for OSnapSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    use crate::LineStyle;

    #[test]
    fn test_osnap_creation() {
        let osnap = OSnapSystem::new();
        assert!(osnap.is_enabled());
        assert!(!osnap.active_modes().is_empty());
    }

    #[test]
    fn test_endpoint_snap() {
        let osnap = OSnapSystem::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        let cursor = Point2D::new(0.1, 0.1);
        let result = osnap.snap_endpoint(cursor, &line, 1.0);
        
        assert!(result.is_some());
        let snap = result.unwrap();
        assert_eq!(snap.mode, OSnapMode::Endpoint);
        assert!((snap.point.x - 0.0).abs() < 1e-6);
        assert!((snap.point.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_midpoint_snap() {
        let osnap = OSnapSystem::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        let cursor = Point2D::new(5.0, 0.1);
        let result = osnap.snap_midpoint(cursor, &line, 1.0);
        
        assert!(result.is_some());
        let snap = result.unwrap();
        assert_eq!(snap.mode, OSnapMode::Midpoint);
        assert!((snap.point.x - 5.0).abs() < 1e-6);
        assert!((snap.point.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_center_snap() {
        let osnap = OSnapSystem::new();
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(5.0, 5.0),
            radius: 3.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        
        let cursor = Point2D::new(5.1, 5.1);
        let result = osnap.snap_center(cursor, &circle, 1.0);
        
        assert!(result.is_some());
        let snap = result.unwrap();
        assert_eq!(snap.mode, OSnapMode::Center);
        assert!((snap.point.x - 5.0).abs() < 1e-6);
        assert!((snap.point.y - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_line_line_intersection() {
        let p1 = Point2D::new(0.0, 0.0);
        let p2 = Point2D::new(10.0, 10.0);
        let p3 = Point2D::new(0.0, 10.0);
        let p4 = Point2D::new(10.0, 0.0);
        
        let intersection = OSnapSystem::line_line_intersection(p1, p2, p3, p4);
        assert!(intersection.is_some());
        
        let point = intersection.unwrap();
        assert!((point.x - 5.0).abs() < 1e-6);
        assert!((point.y - 5.0).abs() < 1e-6);
    }
}
