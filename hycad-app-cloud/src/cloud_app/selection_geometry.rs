use hycad_core_types::{BoundingBox, Entity, GeometryData, Point2D};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionModifier {
    Replace,
    Add,
    Toggle,
}

impl SelectionModifier {
    pub(crate) fn from_str(modifier: &str) -> Self {
        match modifier.to_lowercase().as_str() {
            "add" | "shift" => SelectionModifier::Add,
            "toggle" | "ctrl" | "control" => SelectionModifier::Toggle,
            "replace" | "set" | "" => SelectionModifier::Replace,
            _ => SelectionModifier::Replace,
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SelectionModifier::Replace => "replace",
            SelectionModifier::Add => "add",
            SelectionModifier::Toggle => "toggle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxSelectionMode {
    Window,
    Crossing,
}

impl BoxSelectionMode {
    pub(crate) fn from_mode(mode: &str, start_x: f64, end_x: f64) -> Self {
        match mode.to_lowercase().as_str() {
            "window" => BoxSelectionMode::Window,
            "crossing" => BoxSelectionMode::Crossing,
            _ => {
                if end_x >= start_x {
                    BoxSelectionMode::Window
                } else {
                    BoxSelectionMode::Crossing
                }
            }
        }
    }

    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            BoxSelectionMode::Window => "window",
            BoxSelectionMode::Crossing => "crossing",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SelectionRect {
    pub(crate) min_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_x: f64,
    pub(crate) max_y: f64,
}

impl SelectionRect {
    pub(crate) fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self {
            min_x: x1.min(x2),
            min_y: y1.min(y2),
            max_x: x1.max(x2),
            max_y: y1.max(y2),
        }
    }

    pub(crate) fn contains_point(&self, point: Point2D) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }

    pub(crate) fn contains_bounds(&self, bounds: &BoundingBox) -> bool {
        bounds.min.x >= self.min_x
            && bounds.max.x <= self.max_x
            && bounds.min.y >= self.min_y
            && bounds.max.y <= self.max_y
    }

    pub(crate) fn intersects_bounds(&self, bounds: &BoundingBox) -> bool {
        !(bounds.max.x < self.min_x
            || bounds.min.x > self.max_x
            || bounds.max.y < self.min_y
            || bounds.min.y > self.max_y)
    }

    pub(crate) fn corners(&self) -> [Point2D; 4] {
        [
            Point2D::new(self.min_x, self.min_y),
            Point2D::new(self.max_x, self.min_y),
            Point2D::new(self.max_x, self.max_y),
            Point2D::new(self.min_x, self.max_y),
        ]
    }
}

pub(crate) fn is_layer_selectable(geometry: &GeometryData, entity: &Entity) -> bool {
    if let Some(layer) = geometry.layers.get(entity.layer()) {
        if !layer.visible || layer.locked {
            return false;
        }
    }
    true
}

pub(crate) fn entity_window_selected(entity: &Entity, rect: &SelectionRect) -> bool {
    match entity {
        Entity::Line { start, end, .. } => rect.contains_point(*start) && rect.contains_point(*end),
        Entity::Circle { center, radius, .. } => {
            center.x - radius >= rect.min_x
                && center.x + radius <= rect.max_x
                && center.y - radius >= rect.min_y
                && center.y + radius <= rect.max_y
        }
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => {
            let bounds = arc_bounds(*center, *radius, *start_angle, *end_angle, true);
            rect.contains_bounds(&bounds)
        }
        Entity::Ellipse {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle,
            end_angle,
            ..
        } => {
            let bounds = ellipse_arc_bounds(
                *center,
                *major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
            );
            rect.contains_bounds(&bounds)
        }
        Entity::Polyline {
            points,
            bulges,
            closed,
            ..
        } => polyline_within_rect(points, bulges, *closed, rect),
        Entity::Point { position, .. } => rect.contains_point(*position),
        Entity::Text { .. } => rect.contains_bounds(&entity.bounding_box()),
        Entity::ConstructionLine { .. } | Entity::Ray { .. } => false,
        Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } => [*point1, *point2, *point3, *point4]
            .iter()
            .all(|point| rect.contains_point(*point)),
        Entity::Leader { vertices, .. } => vertices.iter().all(|point| rect.contains_point(*point)),
        _ => rect.contains_bounds(&entity.bounding_box()),
    }
}

pub(crate) fn entity_crossing_selected(entity: &Entity, rect: &SelectionRect) -> bool {
    match entity {
        Entity::Line { start, end, .. } => segment_intersects_rect(*start, *end, rect),
        Entity::Circle { center, radius, .. } => circle_intersects_rect(*center, *radius, rect),
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => arc_intersects_rect(*center, *radius, *start_angle, *end_angle, true, rect),
        Entity::Ellipse {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle,
            end_angle,
            ..
        } => ellipse_intersects_rect(
            *center,
            *major_axis,
            *minor_axis_ratio,
            *start_angle,
            *end_angle,
            rect,
        ),
        Entity::Polyline {
            points,
            bulges,
            closed,
            ..
        } => polyline_intersects_rect(points, bulges, *closed, rect),
        Entity::Point { position, .. } => rect.contains_point(*position),
        Entity::Text { .. } => rect.intersects_bounds(&entity.bounding_box()),
        Entity::ConstructionLine {
            position,
            direction,
            ..
        } => infinite_line_intersects_rect(*position, *direction, rect),
        Entity::Ray {
            start, direction, ..
        } => ray_intersects_rect(*start, *direction, rect),
        Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } => polygon_intersects_rect(&[*point1, *point2, *point3, *point4], rect),
        Entity::Leader { vertices, .. } => polyline_intersects_rect(vertices, &[], false, rect),
        _ => rect.intersects_bounds(&entity.bounding_box()),
    }
}

fn segment_intersects_rect(p1: Point2D, p2: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(p1) || rect.contains_point(p2) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| segments_intersect(p1, p2, *a, *b))
}

fn segments_intersect(p1: Point2D, p2: Point2D, p3: Point2D, p4: Point2D) -> bool {
    let d1 = cross_product(p3, p4, p1);
    let d2 = cross_product(p3, p4, p2);
    let d3 = cross_product(p1, p2, p3);
    let d4 = cross_product(p1, p2, p4);

    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }

    let eps = 1e-10;
    if d1.abs() < eps && point_on_segment(p3, p4, p1) {
        return true;
    }
    if d2.abs() < eps && point_on_segment(p3, p4, p2) {
        return true;
    }
    if d3.abs() < eps && point_on_segment(p1, p2, p3) {
        return true;
    }
    if d4.abs() < eps && point_on_segment(p1, p2, p4) {
        return true;
    }

    false
}

fn cross_product(p1: Point2D, p2: Point2D, p3: Point2D) -> f64 {
    (p2.x - p1.x) * (p3.y - p1.y) - (p2.y - p1.y) * (p3.x - p1.x)
}

fn point_on_segment(p1: Point2D, p2: Point2D, point: Point2D) -> bool {
    let eps = 1e-10;
    point.x >= p1.x.min(p2.x) - eps
        && point.x <= p1.x.max(p2.x) + eps
        && point.y >= p1.y.min(p2.y) - eps
        && point.y <= p1.y.max(p2.y) + eps
}

fn circle_intersects_rect(center: Point2D, radius: f64, rect: &SelectionRect) -> bool {
    let closest_x = center.x.clamp(rect.min_x, rect.max_x);
    let closest_y = center.y.clamp(rect.min_y, rect.max_y);
    let dx = center.x - closest_x;
    let dy = center.y - closest_y;
    dx * dx + dy * dy <= radius * radius
}

fn arc_intersects_rect(
    center: Point2D,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    ccw: bool,
    rect: &SelectionRect,
) -> bool {
    if radius <= 0.0 {
        return false;
    }

    let (start, end) = normalize_ccw_arc(start_angle, end_angle, ccw);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 64);

    let mut prev = arc_point(center, radius, start);
    if rect.contains_point(prev) {
        return true;
    }

    for index in 1..=segments {
        let t = index as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        let point = arc_point(center, radius, angle);
        if rect.contains_point(point) || segment_intersects_rect(prev, point, rect) {
            return true;
        }
        prev = point;
    }

    false
}

fn arc_bounds(
    center: Point2D,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    ccw: bool,
) -> BoundingBox {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, ccw);
    let sweep = arc_sweep_ccw(start, end);
    if sweep >= std::f64::consts::TAU - 1e-9 {
        return BoundingBox::new(
            Point2D::new(center.x - radius, center.y - radius),
            Point2D::new(center.x + radius, center.y + radius),
        );
    }

    let mut points = Vec::with_capacity(6);
    points.push(arc_point(center, radius, start));
    points.push(arc_point(center, radius, end));

    let cardinal_angles = [
        0.0,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    ];
    for angle in cardinal_angles {
        if angle_in_range(angle, start, end) {
            points.push(arc_point(center, radius, angle));
        }
    }

    bounds_from_points(&points)
}

fn arc_point(center: Point2D, radius: f64, angle: f64) -> Point2D {
    Point2D::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

fn normalize_ccw_arc(start_angle: f64, end_angle: f64, ccw: bool) -> (f64, f64) {
    let start = normalize_angle(start_angle);
    let end = normalize_angle(end_angle);
    if ccw {
        (start, end)
    } else {
        (end, start)
    }
}

fn normalize_angle(angle: f64) -> f64 {
    let mut normalized = angle % std::f64::consts::TAU;
    if normalized < 0.0 {
        normalized += std::f64::consts::TAU;
    }
    normalized
}

fn angle_in_range(angle: f64, start: f64, end: f64) -> bool {
    if start <= end {
        angle >= start && angle <= end
    } else {
        angle >= start || angle <= end
    }
}

fn arc_sweep_ccw(start: f64, end: f64) -> f64 {
    let sweep = if end >= start {
        end - start
    } else {
        (std::f64::consts::TAU - start) + end
    };

    if sweep.abs() < 1e-9 {
        std::f64::consts::TAU
    } else {
        sweep
    }
}

fn ellipse_point(center: Point2D, major_axis: Point2D, minor_ratio: f64, angle: f64) -> Point2D {
    let minor_axis = Point2D::new(-major_axis.y * minor_ratio, major_axis.x * minor_ratio);
    Point2D::new(
        center.x + major_axis.x * angle.cos() + minor_axis.x * angle.sin(),
        center.y + major_axis.y * angle.cos() + minor_axis.y * angle.sin(),
    )
}

fn ellipse_arc_bounds(
    center: Point2D,
    major_axis: Point2D,
    minor_ratio: f64,
    start_angle: f64,
    end_angle: f64,
) -> BoundingBox {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, true);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 72);

    let mut points = Vec::with_capacity(segments + 1);
    for index in 0..=segments {
        let t = index as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        points.push(ellipse_point(center, major_axis, minor_ratio, angle));
    }

    bounds_from_points(&points)
}

fn ellipse_intersects_rect(
    center: Point2D,
    major_axis: Point2D,
    minor_ratio: f64,
    start_angle: f64,
    end_angle: f64,
    rect: &SelectionRect,
) -> bool {
    let (start, end) = normalize_ccw_arc(start_angle, end_angle, true);
    let sweep = arc_sweep_ccw(start, end);
    let segments = ((sweep / (std::f64::consts::PI / 8.0)).ceil() as usize).clamp(8, 72);

    let mut prev = ellipse_point(center, major_axis, minor_ratio, start);
    if rect.contains_point(prev) {
        return true;
    }

    for index in 1..=segments {
        let t = index as f64 / segments as f64;
        let mut angle = start + sweep * t;
        if angle >= std::f64::consts::TAU {
            angle -= std::f64::consts::TAU;
        }
        let point = ellipse_point(center, major_axis, minor_ratio, angle);
        if rect.contains_point(point) || segment_intersects_rect(prev, point, rect) {
            return true;
        }
        prev = point;
    }

    false
}

fn polyline_within_rect(
    points: &[Point2D],
    bulges: &[f64],
    closed: bool,
    rect: &SelectionRect,
) -> bool {
    if points.is_empty() {
        return false;
    }

    if !points.iter().all(|point| rect.contains_point(*point)) {
        return false;
    }

    for index in 0..points.len().saturating_sub(1) {
        let bulge = bulges.get(index).copied().unwrap_or(0.0);
        if !segment_with_bulge_within_rect(points[index], points[index + 1], bulge, rect) {
            return false;
        }
    }

    if closed && points.len() > 1 {
        let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
        if !segment_with_bulge_within_rect(points[points.len() - 1], points[0], bulge, rect) {
            return false;
        }
    }

    true
}

fn polyline_intersects_rect(
    points: &[Point2D],
    bulges: &[f64],
    closed: bool,
    rect: &SelectionRect,
) -> bool {
    if points.is_empty() {
        return false;
    }

    if points.iter().any(|point| rect.contains_point(*point)) {
        return true;
    }

    for index in 0..points.len().saturating_sub(1) {
        let bulge = bulges.get(index).copied().unwrap_or(0.0);
        if segment_with_bulge_intersects_rect(points[index], points[index + 1], bulge, rect) {
            return true;
        }
    }

    if closed && points.len() > 1 {
        let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
        if segment_with_bulge_intersects_rect(points[points.len() - 1], points[0], bulge, rect) {
            return true;
        }
    }

    if closed {
        for corner in rect.corners() {
            if polygon_contains_point(points, corner) {
                return true;
            }
        }
    }

    false
}

fn segment_with_bulge_within_rect(
    start: Point2D,
    end: Point2D,
    bulge: f64,
    rect: &SelectionRect,
) -> bool {
    if bulge.abs() < 1e-12 {
        let bounds = bounds_from_points(&[start, end]);
        return rect.contains_bounds(&bounds);
    }

    if let Some((center, radius, start_angle, end_angle, ccw)) = bulge_to_arc(start, end, bulge) {
        let bounds = arc_bounds(center, radius, start_angle, end_angle, ccw);
        rect.contains_bounds(&bounds)
    } else {
        let bounds = bounds_from_points(&[start, end]);
        rect.contains_bounds(&bounds)
    }
}

fn segment_with_bulge_intersects_rect(
    start: Point2D,
    end: Point2D,
    bulge: f64,
    rect: &SelectionRect,
) -> bool {
    if bulge.abs() < 1e-12 {
        return segment_intersects_rect(start, end, rect);
    }

    if let Some((center, radius, start_angle, end_angle, ccw)) = bulge_to_arc(start, end, bulge) {
        arc_intersects_rect(center, radius, start_angle, end_angle, ccw, rect)
    } else {
        segment_intersects_rect(start, end, rect)
    }
}

fn bulge_to_arc(
    start: Point2D,
    end: Point2D,
    bulge: f64,
) -> Option<(Point2D, f64, f64, f64, bool)> {
    let chord_x = end.x - start.x;
    let chord_y = end.y - start.y;
    let chord_length = (chord_x * chord_x + chord_y * chord_y).sqrt();
    if chord_length < 1e-12 {
        return None;
    }

    let theta = 4.0 * bulge.atan();
    let half_theta = theta / 2.0;
    let sin_half = half_theta.sin();
    if sin_half.abs() < 1e-12 {
        return None;
    }

    let radius = chord_length / (2.0 * sin_half.abs());
    let sagitta = radius * (1.0 - half_theta.cos());
    let mid = Point2D::new((start.x + end.x) * 0.5, (start.y + end.y) * 0.5);

    let chord_dir_x = chord_x / chord_length;
    let chord_dir_y = chord_y / chord_length;
    let (perp_x, perp_y) = if bulge > 0.0 {
        (-chord_dir_y, chord_dir_x)
    } else {
        (chord_dir_y, -chord_dir_x)
    };

    let center = Point2D::new(
        mid.x + perp_x * (radius - sagitta),
        mid.y + perp_y * (radius - sagitta),
    );

    let start_angle = (start.y - center.y).atan2(start.x - center.x);
    let end_angle = (end.y - center.y).atan2(end.x - center.x);
    let ccw = bulge > 0.0;

    Some((center, radius, start_angle, end_angle, ccw))
}

fn bounds_from_points(points: &[Point2D]) -> BoundingBox {
    let mut min_x = points[0].x;
    let mut max_x = points[0].x;
    let mut min_y = points[0].y;
    let mut max_y = points[0].y;

    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }

    BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
}

fn polygon_intersects_rect(points: &[Point2D], rect: &SelectionRect) -> bool {
    if points.is_empty() {
        return false;
    }

    if points.iter().any(|point| rect.contains_point(*point)) {
        return true;
    }

    for corner in rect.corners() {
        if polygon_contains_point(points, corner) {
            return true;
        }
    }

    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        if segment_intersects_rect(a, b, rect) {
            return true;
        }
    }

    false
}

fn polygon_contains_point(points: &[Point2D], point: Point2D) -> bool {
    if points.len() < 3 {
        return false;
    }

    let mut inside = false;
    let mut j = points.len() - 1;
    for index in 0..points.len() {
        let pi = points[index];
        let pj = points[j];
        if ((pi.y > point.y) != (pj.y > point.y))
            && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y) + pi.x)
        {
            inside = !inside;
        }
        j = index;
    }

    inside
}

fn infinite_line_intersects_rect(point: Point2D, direction: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(point) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| line_intersects_segment(point, direction, *a, *b, None))
}

fn ray_intersects_rect(start: Point2D, direction: Point2D, rect: &SelectionRect) -> bool {
    if rect.contains_point(start) {
        return true;
    }

    let corners = rect.corners();
    let edges = [
        (corners[0], corners[1]),
        (corners[1], corners[2]),
        (corners[2], corners[3]),
        (corners[3], corners[0]),
    ];

    edges
        .iter()
        .any(|(a, b)| line_intersects_segment(start, direction, *a, *b, Some(0.0)))
}

fn line_intersects_segment(
    line_point: Point2D,
    line_dir: Point2D,
    seg_a: Point2D,
    seg_b: Point2D,
    min_t: Option<f64>,
) -> bool {
    let r = line_dir;
    let eps = 1e-10;
    if r.x.abs() < eps && r.y.abs() < eps {
        return false;
    }

    let s = Point2D::new(seg_b.x - seg_a.x, seg_b.y - seg_a.y);
    let rxs = r.x * s.y - r.y * s.x;
    let q_p = Point2D::new(seg_a.x - line_point.x, seg_a.y - line_point.y);
    let qpxr = q_p.x * r.y - q_p.y * r.x;
    if rxs.abs() < eps {
        if qpxr.abs() >= eps {
            return false;
        }

        let t0 = if r.x.abs() >= r.y.abs() {
            (seg_a.x - line_point.x) / r.x
        } else {
            (seg_a.y - line_point.y) / r.y
        };
        let t1 = if r.x.abs() >= r.y.abs() {
            (seg_b.x - line_point.x) / r.x
        } else {
            (seg_b.y - line_point.y) / r.y
        };

        if let Some(min_t) = min_t {
            return t0 >= min_t - eps || t1 >= min_t - eps;
        }
        return true;
    }

    let t = (q_p.x * s.y - q_p.y * s.x) / rxs;
    let u = (q_p.x * r.y - q_p.y * r.x) / rxs;
    if u < -eps || u > 1.0 + eps {
        return false;
    }

    if let Some(min_t) = min_t {
        t >= min_t - eps
    } else {
        true
    }
}
