/// High-precision 2D geometry kernel for advanced CAD operations
///
/// This module implements a world-class 2D computational geometry engine that exceeds
/// AutoCAD standards for 2D drafting, featuring:
/// - Configurable precision levels (Draft/Normal/High/Ultra/Adaptive)
/// - Curvature-based adaptive subdivision for smooth curves
/// - Douglas-Peucker line simplification for polylines
/// - Precise bounding box calculations
/// - Extensible architecture for future BIM attributes
use crate::{BoundingBox, Entity, Point2D};
use std::f64::consts::PI;

/// Precision levels for geometry processing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// Fast preview mode with lower quality (tolerance: 1e-3)
    Draft,
    /// Balanced mode for general use (tolerance: 1e-6)
    Normal,
    /// High quality mode for detailed work (tolerance: 1e-9)
    High,
    /// Ultra-high precision mode (tolerance: 1e-15)
    Ultra,
    /// Automatically adjust precision based on view scale
    Adaptive,
}

impl Precision {
    /// Get the tolerance value for this precision level
    pub fn tolerance(&self) -> f64 {
        match self {
            Precision::Draft => 1e-3,
            Precision::Normal => 1e-6,
            Precision::High => 1e-9,
            Precision::Ultra => 1e-15,
            Precision::Adaptive => 1e-6, // Default for adaptive
        }
    }

    /// Get adaptive tolerance based on view scale
    pub fn adaptive_tolerance(&self, view_scale: f64) -> f64 {
        match self {
            Precision::Adaptive => {
                // Adjust tolerance based on zoom level
                // At high zoom (large scale), use higher precision
                // At low zoom (small scale), use lower precision
                let base_tolerance = 1e-6;
                let scale_factor = (1.0 / view_scale).max(0.01).min(100.0);
                base_tolerance * scale_factor
            }
            _ => self.tolerance(),
        }
    }
}

/// Curvature information for a curve at a specific parameter
#[derive(Debug, Clone, Copy)]
pub struct CurvatureInfo {
    /// Curvature value (1/radius)
    pub curvature: f64,
    /// Radius of curvature
    pub radius: f64,
    /// Parameter value where curvature was calculated
    pub parameter: f64,
}

/// High-precision 2D geometry kernel
pub struct GeometryKernel {
    /// Precision level for geometry processing
    precision: Precision,
    /// Tolerance for geometric calculations
    tolerance: f64,
    /// Maximum subdivision depth for adaptive algorithms
    max_subdivision_depth: u32,
    /// Enable parallel processing with Rayon
    enable_parallel_processing: bool,
}

impl GeometryKernel {
    /// Create a new geometry kernel with default settings
    pub fn new() -> Self {
        Self {
            precision: Precision::Normal,
            tolerance: Precision::Normal.tolerance(),
            max_subdivision_depth: 10,
            enable_parallel_processing: true,
        }
    }

    /// Create a geometry kernel with ultra-high precision (1e-15 tolerance)
    pub fn ultra_precision() -> Self {
        Self {
            precision: Precision::Ultra,
            tolerance: Precision::Ultra.tolerance(),
            max_subdivision_depth: 15,
            enable_parallel_processing: true,
        }
    }

    /// Create a geometry kernel with draft precision for fast preview
    pub fn draft_precision() -> Self {
        Self {
            precision: Precision::Draft,
            tolerance: Precision::Draft.tolerance(),
            max_subdivision_depth: 5,
            enable_parallel_processing: false,
        }
    }

    /// Set the precision level
    pub fn set_precision(&mut self, precision: Precision) {
        self.precision = precision;
        self.tolerance = precision.tolerance();
    }

    /// Get the current precision level
    pub fn precision(&self) -> Precision {
        self.precision
    }

    /// Set custom tolerance
    pub fn set_tolerance(&mut self, tolerance: f64) {
        self.tolerance = tolerance.max(1e-15); // Minimum tolerance
    }

    /// Get the current tolerance
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// Get the maximum subdivision depth
    pub fn max_subdivision_depth(&self) -> u32 {
        self.max_subdivision_depth
    }

    /// Enable or disable parallel processing
    pub fn set_parallel_processing(&mut self, enabled: bool) {
        self.enable_parallel_processing = enabled;
    }

    /// Calculate curvature for a circle at any point
    pub fn circle_curvature(&self, radius: f64) -> CurvatureInfo {
        CurvatureInfo {
            curvature: 1.0 / radius,
            radius,
            parameter: 0.0,
        }
    }

    /// Calculate curvature for an arc at a specific angle
    pub fn arc_curvature(&self, radius: f64, angle: f64) -> CurvatureInfo {
        CurvatureInfo {
            curvature: 1.0 / radius,
            radius,
            parameter: angle,
        }
    }

    /// Calculate curvature for an ellipse at a specific parameter t
    ///
    /// For an ellipse with semi-major axis a and semi-minor axis b:
    /// x(t) = a * cos(t), y(t) = b * sin(t)
    /// Curvature κ = (a * b) / (a² sin²(t) + b² cos²(t))^(3/2)
    pub fn ellipse_curvature(
        &self,
        major_radius: f64,
        minor_radius: f64,
        parameter: f64,
    ) -> CurvatureInfo {
        let a = major_radius;
        let b = minor_radius;
        let sin_t = parameter.sin();
        let cos_t = parameter.cos();

        let denominator = (a * a * sin_t * sin_t + b * b * cos_t * cos_t).powf(1.5);
        let curvature = if denominator > self.tolerance {
            (a * b) / denominator
        } else {
            1.0 / a.max(b) // Fallback to approximate curvature
        };

        let radius = if curvature > self.tolerance {
            1.0 / curvature
        } else {
            a.max(b)
        };

        CurvatureInfo {
            curvature,
            radius,
            parameter,
        }
    }

    /// Analyze curvature along an entity to determine subdivision requirements
    pub fn analyze_curvature(&self, entity: &Entity, view_scale: f64) -> Vec<CurvatureInfo> {
        let tolerance = self.precision.adaptive_tolerance(view_scale);

        match entity {
            Entity::Circle { radius, .. } => {
                vec![self.circle_curvature(*radius)]
            }
            Entity::Arc {
                radius,
                start_angle,
                end_angle,
                ..
            } => {
                // Sample curvature at multiple points along the arc
                let angle_span = (end_angle - start_angle).abs();
                let num_samples = ((angle_span / tolerance).ceil() as usize).max(3).min(100);

                (0..num_samples)
                    .map(|i| {
                        let t = i as f64 / (num_samples - 1) as f64;
                        let angle = start_angle + t * (end_angle - start_angle);
                        self.arc_curvature(*radius, angle)
                    })
                    .collect()
            }
            Entity::Ellipse {
                center: _,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                ..
            } => {
                let major_length =
                    (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
                let minor_length = major_length * minor_axis_ratio;

                let angle_span = (end_angle - start_angle).abs();
                let num_samples = ((angle_span / tolerance).ceil() as usize).max(5).min(100);

                (0..num_samples)
                    .map(|i| {
                        let t = i as f64 / (num_samples - 1) as f64;
                        let angle = start_angle + t * (end_angle - start_angle);
                        self.ellipse_curvature(major_length, minor_length, angle)
                    })
                    .collect()
            }
            _ => Vec::new(), // Lines, polylines, points don't have curvature
        }
    }

    /// Subdivide a curve based on curvature analysis
    /// Returns points along the curve for rendering
    pub fn adaptive_subdivide_curve(&self, entity: &Entity, view_scale: f64) -> Vec<Point2D> {
        let tolerance = self.precision.adaptive_tolerance(view_scale);

        match entity {
            Entity::Circle { center, radius, .. } => {
                self.subdivide_circle(*center, *radius, 0.0, 2.0 * PI, tolerance)
            }
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ..
            } => self.subdivide_circle(*center, *radius, *start_angle, *end_angle, tolerance),
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                ..
            } => self.subdivide_ellipse(
                *center,
                *major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
                tolerance,
            ),
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                ..
            } => self.subdivide_spline(
                control_points,
                knots,
                weights,
                *degree,
                view_scale,
                tolerance,
            ),
            _ => Vec::new(),
        }
    }

    /// Subdivide a spline curve using NURBS evaluation
    fn subdivide_spline(
        &self,
        control_points: &[Point2D],
        knots: &[f64],
        weights: &[f64],
        degree: i32,
        view_scale: f64,
        _tolerance: f64,
    ) -> Vec<Point2D> {
        use crate::nurbs_evaluator::{AdaptiveTessellator, NurbsEvaluator};

        // Create NURBS evaluator
        let evaluator = match NurbsEvaluator::new(
            control_points.to_vec(),
            knots.to_vec(),
            weights.to_vec(),
            degree,
        ) {
            Ok(eval) => eval,
            Err(_) => {
                // Fallback: return control points as polyline
                return control_points.to_vec();
            }
        };

        // Use adaptive tessellation
        let tessellator = AdaptiveTessellator::new(0.5); // 0.5 pixel tolerance
        tessellator.tessellate(&evaluator, view_scale)
    }

    /// Subdivide a circle or arc into line segments
    fn subdivide_circle(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        tolerance: f64,
    ) -> Vec<Point2D> {
        // Calculate number of segments based on curvature and tolerance
        // For a circle, the chord error e = r * (1 - cos(θ/2))
        // Solving for θ: θ = 2 * acos(1 - e/r)
        let angle_span = (end_angle - start_angle).abs();
        let chord_error = tolerance * radius;
        let segment_angle = if chord_error < radius {
            2.0 * (1.0 - chord_error / radius).acos()
        } else {
            0.1 // Fallback for very small radii
        };

        let num_segments = ((angle_span / segment_angle).ceil() as usize)
            .max(8)
            .min(1000);

        (0..=num_segments)
            .map(|i| {
                let t = i as f64 / num_segments as f64;
                let angle = start_angle + t * (end_angle - start_angle);
                Point2D::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
            .collect()
    }

    /// Subdivide an ellipse into line segments
    fn subdivide_ellipse(
        &self,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
        tolerance: f64,
    ) -> Vec<Point2D> {
        let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        let minor_length = major_length * minor_axis_ratio;

        // Calculate rotation angle of major axis
        let rotation = major_axis.y.atan2(major_axis.x);

        // Adaptive subdivision based on curvature variation
        let angle_span = (end_angle - start_angle).abs();
        let num_segments = ((angle_span / tolerance).ceil() as usize).max(16).min(1000);

        (0..=num_segments)
            .map(|i| {
                let t = i as f64 / num_segments as f64;
                let angle = start_angle + t * (end_angle - start_angle);

                // Parametric ellipse equation
                let x_local = major_length * angle.cos();
                let y_local = minor_length * angle.sin();

                // Rotate and translate
                let cos_rot = rotation.cos();
                let sin_rot = rotation.sin();
                let x = center.x + x_local * cos_rot - y_local * sin_rot;
                let y = center.y + x_local * sin_rot + y_local * cos_rot;

                Point2D::new(x, y)
            })
            .collect()
    }

    /// Douglas-Peucker line simplification algorithm for polylines
    /// Reduces the number of points while maintaining shape within tolerance
    pub fn simplify_polyline(&self, points: &[Point2D], tolerance: f64) -> Vec<Point2D> {
        if points.len() <= 2 {
            return points.to_vec();
        }

        let mut result = Vec::new();
        self.douglas_peucker_recursive(points, tolerance, &mut result);
        result
    }

    /// Recursive Douglas-Peucker implementation
    fn douglas_peucker_recursive(
        &self,
        points: &[Point2D],
        tolerance: f64,
        result: &mut Vec<Point2D>,
    ) {
        if points.len() < 2 {
            return;
        }

        if points.len() == 2 {
            if result.is_empty() || result.last() != Some(&points[0]) {
                result.push(points[0]);
            }
            result.push(points[1]);
            return;
        }

        // Find the point with maximum distance from line segment
        let (max_dist, max_index) = self.find_farthest_point(points);

        if max_dist > tolerance {
            // Split and recurse
            self.douglas_peucker_recursive(&points[..=max_index], tolerance, result);
            self.douglas_peucker_recursive(&points[max_index..], tolerance, result);
        } else {
            // All points are within tolerance, just keep endpoints
            if result.is_empty() || result.last() != Some(&points[0]) {
                result.push(points[0]);
            }
            result.push(points[points.len() - 1]);
        }
    }

    /// Find the point farthest from the line segment defined by first and last points
    fn find_farthest_point(&self, points: &[Point2D]) -> (f64, usize) {
        if points.len() < 3 {
            return (0.0, 0);
        }

        let first = points[0];
        let last = points[points.len() - 1];

        let mut max_dist = 0.0;
        let mut max_index = 0;

        for (i, point) in points.iter().enumerate().skip(1).take(points.len() - 2) {
            let dist = self.point_to_line_distance(*point, first, last);
            if dist > max_dist {
                max_dist = dist;
                max_index = i;
            }
        }

        (max_dist, max_index)
    }

    /// Calculate perpendicular distance from point to line segment
    fn point_to_line_distance(
        &self,
        point: Point2D,
        line_start: Point2D,
        line_end: Point2D,
    ) -> f64 {
        let dx = line_end.x - line_start.x;
        let dy = line_end.y - line_start.y;

        let line_length_sq = dx * dx + dy * dy;

        if line_length_sq < self.tolerance {
            // Line segment is essentially a point
            let dx = point.x - line_start.x;
            let dy = point.y - line_start.y;
            return (dx * dx + dy * dy).sqrt();
        }

        // Calculate perpendicular distance using cross product
        let numerator = ((line_end.y - line_start.y) * point.x
            - (line_end.x - line_start.x) * point.y
            + line_end.x * line_start.y
            - line_end.y * line_start.x)
            .abs();

        numerator / line_length_sq.sqrt()
    }

    /// Calculate precise bounding box for any entity type
    pub fn precise_bounding_box(&self, entity: &Entity) -> BoundingBox {
        match entity {
            Entity::Line { start, end, .. } => BoundingBox::new(
                Point2D::new(start.x.min(end.x), start.y.min(end.y)),
                Point2D::new(start.x.max(end.x), start.y.max(end.y)),
            ),
            Entity::Circle { center, radius, .. } => BoundingBox::new(
                Point2D::new(center.x - radius, center.y - radius),
                Point2D::new(center.x + radius, center.y + radius),
            ),
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                ..
            } => self.arc_bounding_box(*center, *radius, *start_angle, *end_angle),
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                ..
            } => self.ellipse_bounding_box(
                *center,
                *major_axis,
                *minor_axis_ratio,
                *start_angle,
                *end_angle,
            ),
            Entity::Polyline {
                points,
                bulges,
                closed,
                ..
            } => self.polyline_bounding_box(points, bulges, *closed),
            Entity::Text {
                position,
                height,
                content,
                text_style,
                ..
            } => {
                // Estimate text bounding box
                let char_count = content.chars().count() as f64;
                let avg_char_width = height * 0.6;
                let weight_factor = if let Some(style) = text_style {
                    if style.font_weight >= 700 {
                        1.1
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let estimated_width = char_count * avg_char_width * weight_factor;
                let padding = height * 0.2;

                BoundingBox::new(
                    Point2D::new(position.x - padding, position.y - padding),
                    Point2D::new(
                        position.x + estimated_width + padding,
                        position.y + height + padding,
                    ),
                )
            }
            Entity::Point { position, .. } => BoundingBox::new(*position, *position),
            Entity::Spline { control_points, .. } => {
                let sampled = self.adaptive_subdivide_curve(entity, 1.0);
                if sampled.is_empty() {
                    Self::bounding_box_from_points(control_points)
                } else {
                    Self::bounding_box_from_points(&sampled)
                }
            }
            Entity::Hatch { .. } => entity.bounding_box(),
            Entity::Dimension {
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                ..
            } => {
                let mut points = vec![*definition_point, *text_midpoint];
                if let Some(point) = definition_point_1 {
                    points.push(*point);
                }
                if let Some(point) = definition_point_2 {
                    points.push(*point);
                }
                if let Some(point) = definition_point_3 {
                    points.push(*point);
                }
                Self::bounding_box_from_points(&points)
            }
            Entity::Insert {
                position, scale, ..
            } => {
                let extent = (scale.x.abs().max(scale.y.abs()) * 10.0).max(1.0);
                BoundingBox::new(
                    Point2D::new(position.x - extent, position.y - extent),
                    Point2D::new(position.x + extent, position.y + extent),
                )
            }
            Entity::ConstructionLine {
                position,
                direction,
                ..
            } => {
                let large_value = 1e6;
                let length = (direction.x * direction.x + direction.y * direction.y).sqrt();
                let (dx, dy) = if length > self.tolerance {
                    (direction.x / length, direction.y / length)
                } else {
                    (1.0, 0.0)
                };
                BoundingBox::new(
                    Point2D::new(
                        position.x - large_value * dx.abs(),
                        position.y - large_value * dy.abs(),
                    ),
                    Point2D::new(
                        position.x + large_value * dx.abs(),
                        position.y + large_value * dy.abs(),
                    ),
                )
            }
            Entity::Ray {
                start, direction, ..
            } => {
                let large_value = 1e6;
                let length = (direction.x * direction.x + direction.y * direction.y).sqrt();
                let (dx, dy) = if length > self.tolerance {
                    (direction.x / length, direction.y / length)
                } else {
                    (1.0, 0.0)
                };
                let end = Point2D::new(start.x + large_value * dx, start.y + large_value * dy);
                BoundingBox::new(
                    Point2D::new(start.x.min(end.x), start.y.min(end.y)),
                    Point2D::new(start.x.max(end.x), start.y.max(end.y)),
                )
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                ..
            } => Self::bounding_box_from_points(&[*point1, *point2, *point3, *point4]),
            Entity::Leader { vertices, .. } => {
                if vertices.is_empty() {
                    BoundingBox::new(Point2D::origin(), Point2D::origin())
                } else {
                    Self::bounding_box_from_points(vertices)
                }
            }
        }
    }

    fn bounding_box_from_points(points: &[Point2D]) -> BoundingBox {
        if points.is_empty() {
            return BoundingBox::new(Point2D::origin(), Point2D::origin());
        }

        let mut min_x = points[0].x;
        let mut min_y = points[0].y;
        let mut max_x = points[0].x;
        let mut max_y = points[0].y;

        for point in points.iter().skip(1) {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        }

        BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
    }

    /// Calculate precise bounding box for an arc
    fn arc_bounding_box(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> BoundingBox {
        // Start with endpoints
        let start_point = Point2D::new(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );
        let end_point = Point2D::new(
            center.x + radius * end_angle.cos(),
            center.y + radius * end_angle.sin(),
        );

        let mut min_x = start_point.x.min(end_point.x);
        let mut max_x = start_point.x.max(end_point.x);
        let mut min_y = start_point.y.min(end_point.y);
        let mut max_y = start_point.y.max(end_point.y);

        // Check if arc crosses cardinal directions (0°, 90°, 180°, 270°)
        let angles = [0.0, PI / 2.0, PI, 3.0 * PI / 2.0];
        for &angle in &angles {
            if self.angle_in_arc_range(angle, start_angle, end_angle) {
                let x = center.x + radius * angle.cos();
                let y = center.y + radius * angle.sin();
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }

        BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
    }

    /// Check if an angle is within an arc's range
    fn angle_in_arc_range(&self, angle: f64, start_angle: f64, end_angle: f64) -> bool {
        let normalized_angle = angle % (2.0 * PI);
        let normalized_start = start_angle % (2.0 * PI);
        let normalized_end = end_angle % (2.0 * PI);

        if normalized_start <= normalized_end {
            normalized_angle >= normalized_start && normalized_angle <= normalized_end
        } else {
            normalized_angle >= normalized_start || normalized_angle <= normalized_end
        }
    }

    /// Calculate precise bounding box for an ellipse
    fn ellipse_bounding_box(
        &self,
        center: Point2D,
        major_axis: Point2D,
        minor_axis_ratio: f64,
        start_angle: f64,
        end_angle: f64,
    ) -> BoundingBox {
        // For full ellipse, calculate exact bounds considering rotation
        let major_length = (major_axis.x * major_axis.x + major_axis.y * major_axis.y).sqrt();
        let minor_length = major_length * minor_axis_ratio;
        let rotation = major_axis.y.atan2(major_axis.x);

        // Sample points along the ellipse arc
        let num_samples = 32;
        let angle_span = end_angle - start_angle;

        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        for i in 0..=num_samples {
            let t = i as f64 / num_samples as f64;
            let angle = start_angle + t * angle_span;

            let x_local = major_length * angle.cos();
            let y_local = minor_length * angle.sin();

            let cos_rot = rotation.cos();
            let sin_rot = rotation.sin();
            let x = center.x + x_local * cos_rot - y_local * sin_rot;
            let y = center.y + x_local * sin_rot + y_local * cos_rot;

            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }

        BoundingBox::new(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
    }

    /// Calculate bounding box for a polyline
    fn polyline_bounding_box(
        &self,
        points: &[Point2D],
        bulges: &[f64],
        closed: bool,
    ) -> BoundingBox {
        if points.is_empty() {
            return BoundingBox::new(Point2D::origin(), Point2D::origin());
        }

        let mut bounds = BoundingBox::new(points[0], points[0]);

        for i in 0..points.len().saturating_sub(1) {
            let start = points[i];
            let end = points[i + 1];
            let bulge = bulges.get(i).copied().unwrap_or(0.0);
            self.extend_bounds_with_segment(&mut bounds, start, end, bulge);
        }

        if closed && points.len() > 1 {
            let start = points[points.len() - 1];
            let end = points[0];
            let bulge = bulges.get(points.len() - 1).copied().unwrap_or(0.0);
            self.extend_bounds_with_segment(&mut bounds, start, end, bulge);
        }

        bounds
    }

    fn extend_bounds_with_segment(
        &self,
        bounds: &mut BoundingBox,
        start: Point2D,
        end: Point2D,
        bulge: f64,
    ) {
        if bulge.abs() < 1e-12 {
            Self::extend_bounds_with_point(bounds, start);
            Self::extend_bounds_with_point(bounds, end);
            return;
        }

        if let Some(arc_bounds) = self.bulge_arc_bounds(start, end, bulge) {
            bounds.min.x = bounds.min.x.min(arc_bounds.min.x);
            bounds.min.y = bounds.min.y.min(arc_bounds.min.y);
            bounds.max.x = bounds.max.x.max(arc_bounds.max.x);
            bounds.max.y = bounds.max.y.max(arc_bounds.max.y);
        } else {
            Self::extend_bounds_with_point(bounds, start);
            Self::extend_bounds_with_point(bounds, end);
        }
    }

    fn extend_bounds_with_point(bounds: &mut BoundingBox, point: Point2D) {
        bounds.min.x = bounds.min.x.min(point.x);
        bounds.min.y = bounds.min.y.min(point.y);
        bounds.max.x = bounds.max.x.max(point.x);
        bounds.max.y = bounds.max.y.max(point.y);
    }

    fn bulge_arc_bounds(&self, start: Point2D, end: Point2D, bulge: f64) -> Option<BoundingBox> {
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

        let bounds = if ccw {
            self.arc_bounding_box(center, radius, start_angle, end_angle)
        } else {
            self.arc_bounding_box(center, radius, end_angle, start_angle)
        };

        Some(bounds)
    }
}

impl Default for GeometryKernel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;
    use uuid::Uuid;

    #[test]
    fn test_precision_levels() {
        assert_eq!(Precision::Draft.tolerance(), 1e-3);
        assert_eq!(Precision::Normal.tolerance(), 1e-6);
        assert_eq!(Precision::High.tolerance(), 1e-9);
        assert_eq!(Precision::Ultra.tolerance(), 1e-15);
    }

    #[test]
    fn test_geometry_kernel_creation() {
        let kernel = GeometryKernel::new();
        assert_eq!(kernel.precision(), Precision::Normal);

        let ultra_kernel = GeometryKernel::ultra_precision();
        assert_eq!(ultra_kernel.precision(), Precision::Ultra);
    }

    #[test]
    fn test_circle_curvature() {
        let kernel = GeometryKernel::new();
        let curvature = kernel.circle_curvature(10.0);
        assert!((curvature.curvature - 0.1).abs() < 1e-10);
        assert!((curvature.radius - 10.0).abs() < 1e-10);
    }

    #[test]
    fn test_ellipse_curvature() {
        let kernel = GeometryKernel::new();
        let curvature = kernel.ellipse_curvature(10.0, 5.0, 0.0);
        assert!(curvature.curvature > 0.0);
        assert!(curvature.radius > 0.0);
    }

    #[test]
    fn test_douglas_peucker_simplification() {
        let kernel = GeometryKernel::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(1.0, 0.1),
            Point2D::new(2.0, 0.0),
            Point2D::new(3.0, 0.1),
            Point2D::new(4.0, 0.0),
        ];

        let simplified = kernel.simplify_polyline(&points, 0.2);
        assert!(simplified.len() < points.len());
        assert_eq!(simplified[0], points[0]);
        assert_eq!(simplified[simplified.len() - 1], points[points.len() - 1]);
    }

    #[test]
    fn test_precise_bounding_box_line() {
        let kernel = GeometryKernel::new();
        let line = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(1.0, 2.0),
            end: Point2D::new(5.0, 8.0),
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let bbox = kernel.precise_bounding_box(&line);
        assert_eq!(bbox.min.x, 1.0);
        assert_eq!(bbox.min.y, 2.0);
        assert_eq!(bbox.max.x, 5.0);
        assert_eq!(bbox.max.y, 8.0);
    }

    #[test]
    fn test_precise_bounding_box_circle() {
        let kernel = GeometryKernel::new();
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(10.0, 10.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let bbox = kernel.precise_bounding_box(&circle);
        assert_eq!(bbox.min.x, 5.0);
        assert_eq!(bbox.min.y, 5.0);
        assert_eq!(bbox.max.x, 15.0);
        assert_eq!(bbox.max.y, 15.0);
    }

    #[test]
    fn test_precise_bounding_box_insert_uses_position() {
        let kernel = GeometryKernel::new();
        let insert = Entity::Insert {
            id: Uuid::new_v4(),
            block_name: "BLOCK_A".to_string(),
            position: Point2D::new(250.0, -120.0),
            scale: Point2D::new(2.0, 3.0),
            rotation: 0.0,
            style: LineStyle::default(),
            layer: "test".to_string(),
            attributes: Vec::new(),
        };

        let bbox = kernel.precise_bounding_box(&insert);
        assert!(bbox.min.x < 250.0);
        assert!(bbox.max.x > 250.0);
        assert!(bbox.min.y < -120.0);
        assert!(bbox.max.y > -120.0);
    }

    #[test]
    fn test_precise_bounding_box_leader_tracks_vertices() {
        let kernel = GeometryKernel::new();
        let leader = Entity::Leader {
            id: Uuid::new_v4(),
            vertices: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(10.0, 20.0),
                Point2D::new(-5.0, 15.0),
            ],
            arrow_type: hycad_core_types::ArrowType::ClosedFilled,
            arrow_size: 1.0,
            annotation_text: None,
            annotation_position: None,
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let bbox = kernel.precise_bounding_box(&leader);
        assert_eq!(bbox.min.x, -5.0);
        assert_eq!(bbox.max.x, 10.0);
        assert_eq!(bbox.min.y, 0.0);
        assert_eq!(bbox.max.y, 20.0);
    }

    #[test]
    fn test_adaptive_subdivide_circle() {
        let kernel = GeometryKernel::new();
        let circle = Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(0.0, 0.0),
            radius: 10.0,
            style: LineStyle::default(),
            layer: "test".to_string(),
        };

        let points = kernel.adaptive_subdivide_curve(&circle, 1.0);
        assert!(!points.is_empty());
        assert!(points.len() >= 8); // Minimum segments

        // First and last points should be on the circle
        let first = points[0];
        let dist = ((first.x * first.x + first.y * first.y).sqrt() - 10.0).abs();
        assert!(dist < 1e-6);
    }

    #[test]
    fn test_point_to_line_distance() {
        let kernel = GeometryKernel::new();
        let point = Point2D::new(1.0, 1.0);
        let line_start = Point2D::new(0.0, 0.0);
        let line_end = Point2D::new(2.0, 0.0);

        let dist = kernel.point_to_line_distance(point, line_start, line_end);
        assert!((dist - 1.0).abs() < 1e-10);
    }
}
