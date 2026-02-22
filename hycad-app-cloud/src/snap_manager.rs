use hycad_core_types::{Entity, GeometryData, Point2D};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct SnapManager {
    pub enabled: bool,
    pub aperture_pixels: f64,
    #[wasm_bindgen(skip)]
    pub modes: SnapModes,
}

impl SnapManager {
    pub fn new() -> Self {
        Self {
            enabled: true,
            aperture_pixels: 10.0,
            modes: SnapModes::new(),
        }
    }

    pub fn find_snap_point(
        &self,
        cursor: Point2D,
        geometry: &GeometryData,
        scale: f64,
    ) -> Option<SnapPoint> {
        if !self.enabled {
            return None;
        }

        let effective_scale = if scale.abs() > 1.0e-6 {
            scale.abs()
        } else {
            1.0
        };
        let aperture_world = self.aperture_pixels / effective_scale;

        let mut best: Option<SnapPoint> = None;

        let mut consider = |point: Point2D, snap_type: SnapType, layer: &str| {
            let distance = cursor.distance_to(&point);
            if distance > aperture_world {
                return;
            }

            let candidate = SnapPoint {
                point,
                snap_type,
                distance,
                layer: layer.to_string(),
            };

            match &best {
                None => best = Some(candidate),
                Some(current) => {
                    let priority_cmp =
                        snap_priority(candidate.snap_type).cmp(&snap_priority(current.snap_type));
                    if priority_cmp.is_gt()
                        || (priority_cmp.is_eq() && candidate.distance < current.distance)
                    {
                        best = Some(candidate);
                    }
                }
            }
        };

        let mut line_segments: Vec<(Point2D, Point2D, String)> = Vec::new();
        line_segments.reserve(geometry.entities.len().min(256));

        for entity in &geometry.entities {
            match entity {
                Entity::Line {
                    start, end, layer, ..
                } => {
                    if self.modes.endpoint {
                        consider(*start, SnapType::Endpoint, layer);
                        consider(*end, SnapType::Endpoint, layer);
                    }
                    if self.modes.midpoint {
                        consider(
                            Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5),
                            SnapType::Midpoint,
                            layer,
                        );
                    }
                    if self.modes.nearest {
                        let nearest = nearest_point_on_segment(cursor, *start, *end);
                        consider(nearest, SnapType::Nearest, layer);
                    }
                    if self.modes.intersection && line_segments.len() < 256 {
                        line_segments.push((*start, *end, layer.clone()));
                    }
                }
                Entity::Circle {
                    center,
                    radius,
                    layer,
                    ..
                } => {
                    if self.modes.center {
                        consider(*center, SnapType::Center, layer);
                    }
                    if self.modes.quadrant {
                        consider(
                            Point2D::new(center.x + radius, center.y),
                            SnapType::Quadrant,
                            layer,
                        );
                        consider(
                            Point2D::new(center.x - radius, center.y),
                            SnapType::Quadrant,
                            layer,
                        );
                        consider(
                            Point2D::new(center.x, center.y + radius),
                            SnapType::Quadrant,
                            layer,
                        );
                        consider(
                            Point2D::new(center.x, center.y - radius),
                            SnapType::Quadrant,
                            layer,
                        );
                    }
                    if self.modes.nearest {
                        let nearest = nearest_point_on_circle(cursor, *center, *radius);
                        consider(nearest, SnapType::Nearest, layer);
                    }
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    layer,
                    ..
                } => {
                    if self.modes.center {
                        consider(*center, SnapType::Center, layer);
                    }
                    if self.modes.endpoint {
                        let p0 = Point2D::new(
                            center.x + radius * start_angle.cos(),
                            center.y + radius * start_angle.sin(),
                        );
                        let p1 = Point2D::new(
                            center.x + radius * end_angle.cos(),
                            center.y + radius * end_angle.sin(),
                        );
                        consider(p0, SnapType::Endpoint, layer);
                        consider(p1, SnapType::Endpoint, layer);
                    }
                    if self.modes.nearest {
                        let nearest = nearest_point_on_circle(cursor, *center, *radius);
                        consider(nearest, SnapType::Nearest, layer);
                    }
                }
                Entity::Point {
                    position, layer, ..
                } => {
                    if self.modes.node {
                        consider(*position, SnapType::Node, layer);
                    }
                }
                Entity::Text {
                    position, layer, ..
                } => {
                    if self.modes.node {
                        consider(*position, SnapType::Node, layer);
                    }
                }
                _ => {}
            }
        }

        if self.modes.intersection {
            for i in 0..line_segments.len() {
                for j in (i + 1)..line_segments.len() {
                    let (a0, a1, la) = &line_segments[i];
                    let (b0, b1, _lb) = &line_segments[j];
                    if let Some(p) = segment_intersection(*a0, *a1, *b0, *b1) {
                        consider(p, SnapType::Intersection, la);
                    }
                }
            }
        }

        best
    }

    pub fn toggle_mode(&mut self, mode: &str) -> bool {
        let mode = mode.trim().to_lowercase();
        match mode.as_str() {
            "endpoint" | "end" => {
                self.modes.endpoint = !self.modes.endpoint;
                self.modes.endpoint
            }
            "midpoint" | "mid" => {
                self.modes.midpoint = !self.modes.midpoint;
                self.modes.midpoint
            }
            "center" | "cen" => {
                self.modes.center = !self.modes.center;
                self.modes.center
            }
            "intersection" | "int" => {
                self.modes.intersection = !self.modes.intersection;
                self.modes.intersection
            }
            "perpendicular" | "per" => {
                self.modes.perpendicular = !self.modes.perpendicular;
                self.modes.perpendicular
            }
            "tangent" | "tan" => {
                self.modes.tangent = !self.modes.tangent;
                self.modes.tangent
            }
            "nearest" | "nea" => {
                self.modes.nearest = !self.modes.nearest;
                self.modes.nearest
            }
            "quadrant" | "qua" => {
                self.modes.quadrant = !self.modes.quadrant;
                self.modes.quadrant
            }
            "node" => {
                self.modes.node = !self.modes.node;
                self.modes.node
            }
            _ => false,
        }
    }

    pub fn enable_all(&mut self) {
        self.modes = SnapModes {
            endpoint: true,
            midpoint: true,
            center: true,
            intersection: true,
            perpendicular: true,
            tangent: true,
            nearest: true,
            quadrant: true,
            node: true,
        };
    }

    pub fn disable_all(&mut self) {
        self.modes = SnapModes {
            endpoint: false,
            midpoint: false,
            center: false,
            intersection: false,
            perpendicular: false,
            tangent: false,
            nearest: false,
            quadrant: false,
            node: false,
        };
    }
}

#[wasm_bindgen]
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct SnapModes {
    pub endpoint: bool,
    pub midpoint: bool,
    pub center: bool,
    pub intersection: bool,
    pub perpendicular: bool,
    pub tangent: bool,
    pub nearest: bool,
    pub quadrant: bool,
    pub node: bool,
}

impl SnapModes {
    pub fn new() -> Self {
        Self {
            endpoint: true,
            midpoint: true,
            center: true,
            intersection: true,
            perpendicular: true,
            tangent: true,
            nearest: true,
            quadrant: true,
            node: true,
        }
    }
}

#[wasm_bindgen]
pub struct SnapPoint {
    #[wasm_bindgen(skip)]
    pub point: Point2D,
    #[wasm_bindgen(skip)]
    pub snap_type: SnapType,
    #[wasm_bindgen(skip)]
    pub distance: f64,
    #[wasm_bindgen(skip)]
    pub layer: String,
}

#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapType {
    Endpoint,
    Midpoint,
    Center,
    Intersection,
    Perpendicular,
    Tangent,
    Nearest,
    Quadrant,
    Node,
}

impl SnapType {
    pub fn display_name(&self) -> String {
        match self {
            Self::Endpoint => "Endpoint",
            Self::Midpoint => "Midpoint",
            Self::Center => "Center",
            Self::Intersection => "Intersection",
            Self::Perpendicular => "Perpendicular",
            Self::Tangent => "Tangent",
            Self::Nearest => "Nearest",
            Self::Quadrant => "Quadrant",
            Self::Node => "Node",
        }
        .to_string()
    }

    pub fn marker_symbol(&self) -> String {
        match self {
            Self::Endpoint => "square",
            Self::Midpoint => "triangle",
            Self::Center => "circle",
            Self::Intersection => "x",
            Self::Perpendicular => "perp",
            Self::Tangent => "tangent",
            Self::Nearest => "diamond",
            Self::Quadrant => "quadrant",
            Self::Node => "node",
        }
        .to_string()
    }
}

fn snap_priority(snap_type: SnapType) -> u8 {
    match snap_type {
        SnapType::Endpoint => 9,
        SnapType::Intersection => 8,
        SnapType::Midpoint => 7,
        SnapType::Center => 6,
        SnapType::Quadrant => 5,
        SnapType::Node => 4,
        SnapType::Nearest => 3,
        SnapType::Perpendicular => 2,
        SnapType::Tangent => 1,
    }
}

fn nearest_point_on_segment(cursor: Point2D, start: Point2D, end: Point2D) -> Point2D {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1.0e-12 {
        return start;
    }
    let t = ((cursor.x - start.x) * dx + (cursor.y - start.y) * dy) / len_sq;
    let t = t.clamp(0.0, 1.0);
    Point2D::new(start.x + dx * t, start.y + dy * t)
}

fn nearest_point_on_circle(cursor: Point2D, center: Point2D, radius: f64) -> Point2D {
    let dx = cursor.x - center.x;
    let dy = cursor.y - center.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len <= 1.0e-12 {
        return Point2D::new(center.x + radius, center.y);
    }
    Point2D::new(center.x + dx / len * radius, center.y + dy / len * radius)
}

fn segment_intersection(a0: Point2D, a1: Point2D, b0: Point2D, b1: Point2D) -> Option<Point2D> {
    let dax = a1.x - a0.x;
    let day = a1.y - a0.y;
    let dbx = b1.x - b0.x;
    let dby = b1.y - b0.y;
    let denom = dax * dby - day * dbx;
    if denom.abs() <= 1.0e-12 {
        return None;
    }

    let dx = b0.x - a0.x;
    let dy = b0.y - a0.y;
    let ta = (dx * dby - dy * dbx) / denom;
    let tb = (dx * day - dy * dax) / denom;
    if !(0.0..=1.0).contains(&ta) || !(0.0..=1.0).contains(&tb) {
        return None;
    }

    Some(Point2D::new(a0.x + ta * dax, a0.y + ta * day))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{EntityId, Layer, LineStyle};

    fn sample_geometry() -> GeometryData {
        let mut geo = GeometryData::new();
        geo.layers
            .insert("0".to_string(), Layer::new("0".to_string()));
        geo.entities.push(Entity::Line {
            id: EntityId::from_u128(1),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geo.entities.push(Entity::Circle {
            id: EntityId::from_u128(2),
            center: Point2D::new(5.0, 5.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geo
    }

    #[test]
    fn endpoint_snap_hits_line_start() {
        let manager = SnapManager::new();
        let geo = sample_geometry();
        let snap = manager
            .find_snap_point(Point2D::new(0.2, 0.2), &geo, 1.0)
            .expect("snap point");
        assert_eq!(snap.snap_type, SnapType::Endpoint);
        assert!((snap.point.x - 0.0).abs() < 1e-6);
        assert!((snap.point.y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn midpoint_snap_can_be_disabled() {
        let mut manager = SnapManager::new();
        manager.modes.endpoint = false;
        manager.modes.midpoint = true;
        let geo = sample_geometry();
        let snap = manager
            .find_snap_point(Point2D::new(5.0, 0.2), &geo, 1.0)
            .expect("midpoint snap");
        assert_eq!(snap.snap_type, SnapType::Midpoint);

        manager.toggle_mode("midpoint");
        let fallback = manager
            .find_snap_point(Point2D::new(5.0, 0.2), &geo, 1.0)
            .expect("nearest fallback");
        assert_ne!(fallback.snap_type, SnapType::Midpoint);
    }

    #[test]
    fn intersection_priority_beats_nearest() {
        let mut geo = GeometryData::new();
        geo.layers
            .insert("0".to_string(), Layer::new("0".to_string()));
        geo.entities.push(Entity::Line {
            id: EntityId::from_u128(3),
            start: Point2D::new(-5.0, 0.0),
            end: Point2D::new(5.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geo.entities.push(Entity::Line {
            id: EntityId::from_u128(4),
            start: Point2D::new(0.0, -5.0),
            end: Point2D::new(0.0, 5.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });

        let mut manager = SnapManager::new();
        manager.modes.endpoint = false;
        let snap = manager
            .find_snap_point(Point2D::new(0.1, 0.1), &geo, 1.0)
            .expect("intersection snap");
        assert_eq!(snap.snap_type, SnapType::Intersection);
    }

    #[test]
    fn disable_all_turns_off_snaps() {
        let mut manager = SnapManager::new();
        let geo = sample_geometry();
        manager.disable_all();
        assert!(
            manager
                .find_snap_point(Point2D::new(0.0, 0.0), &geo, 1.0)
                .is_none()
        );
    }
}
