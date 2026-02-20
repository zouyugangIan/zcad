//! NURBS Surface Module
//!
//! This module provides data structures and evaluation methods for NURBS surfaces.
//! It serves as a foundation for future 3D modeling extensions.
//!
//! **Requirements: 8.1, 8.2, 8.3, 8.4**

use crate::Point2D;

/// 3D point for surface evaluation
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3D {
    /// Create a new 3D point
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Create a 3D point from a 2D point (z = 0)
    pub fn from_2d(p: Point2D) -> Self {
        Self {
            x: p.x,
            y: p.y,
            z: 0.0,
        }
    }

    /// Convert to 2D point (drop z)
    pub fn to_2d(&self) -> Point2D {
        Point2D::new(self.x, self.y)
    }

    /// Compute distance to another point
    pub fn distance(&self, other: &Point3D) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

impl Default for Point3D {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

/// 3D vector for surface normals and derivatives
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3D {
    /// Create a new 3D vector
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Compute the length of the vector
    pub fn length(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// Normalize the vector
    pub fn normalize(&self) -> Self {
        let len = self.length();
        if len < 1e-10 {
            Self::new(0.0, 0.0, 1.0) // Default to Z-up
        } else {
            Self::new(self.x / len, self.y / len, self.z / len)
        }
    }

    /// Compute cross product with another vector
    pub fn cross(&self, other: &Vec3D) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Compute dot product with another vector
    pub fn dot(&self, other: &Vec3D) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
}

impl Default for Vec3D {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

/// Error types for NURBS surface operations
#[derive(Debug, Clone, thiserror::Error)]
pub enum SurfaceError {
    #[error(
        "Invalid control point grid: expected {expected_u}x{expected_v}, got {actual_u}x{actual_v}"
    )]
    InvalidControlPointGrid {
        expected_u: usize,
        expected_v: usize,
        actual_u: usize,
        actual_v: usize,
    },
    #[error("Invalid knot vector length: expected {expected}, got {actual}")]
    InvalidKnotVector { expected: usize, actual: usize },
    #[error("Invalid weight count: expected {expected}, got {actual}")]
    InvalidWeightCount { expected: usize, actual: usize },
    #[error("Parameter out of range: {param} = {value} (must be in [0, 1])")]
    ParameterOutOfRange { param: &'static str, value: f64 },
    #[error("Invalid degree: {0}")]
    InvalidDegree(u32),
}

/// NURBS Surface representation
///
/// A NURBS surface is defined by a grid of control points, two knot vectors
/// (one for each parameter direction), and optional weights for rational surfaces.
///
/// **Requirements: 8.1**
#[derive(Debug, Clone)]
pub struct NurbsSurface {
    /// Control point grid (u_count x v_count)
    /// Stored as a flat array in row-major order (u varies fastest)
    control_points: Vec<Point3D>,
    /// Number of control points in U direction
    u_count: usize,
    /// Number of control points in V direction
    v_count: usize,
    /// U-direction knot vector
    knots_u: Vec<f64>,
    /// V-direction knot vector
    knots_v: Vec<f64>,
    /// Weights for rational surfaces (empty for non-rational)
    weights: Vec<f64>,
    /// U-direction degree
    degree_u: u32,
    /// V-direction degree
    degree_v: u32,
}

impl NurbsSurface {
    /// Create a new NURBS surface
    ///
    /// **Requirements: 8.1**
    pub fn new(
        control_points: Vec<Vec<Point3D>>,
        knots_u: Vec<f64>,
        knots_v: Vec<f64>,
        weights: Option<Vec<Vec<f64>>>,
        degree_u: u32,
        degree_v: u32,
    ) -> Result<Self, SurfaceError> {
        // Validate control point grid
        if control_points.is_empty() {
            return Err(SurfaceError::InvalidControlPointGrid {
                expected_u: 1,
                expected_v: 1,
                actual_u: 0,
                actual_v: 0,
            });
        }

        let v_count = control_points.len();
        let u_count = control_points[0].len();

        // Ensure all rows have the same length
        for row in &control_points {
            if row.len() != u_count {
                return Err(SurfaceError::InvalidControlPointGrid {
                    expected_u: u_count,
                    expected_v: v_count,
                    actual_u: row.len(),
                    actual_v: v_count,
                });
            }
        }

        // Validate knot vectors
        let expected_knots_u = u_count + degree_u as usize + 1;
        let expected_knots_v = v_count + degree_v as usize + 1;

        if knots_u.len() != expected_knots_u {
            return Err(SurfaceError::InvalidKnotVector {
                expected: expected_knots_u,
                actual: knots_u.len(),
            });
        }

        if knots_v.len() != expected_knots_v {
            return Err(SurfaceError::InvalidKnotVector {
                expected: expected_knots_v,
                actual: knots_v.len(),
            });
        }

        // Flatten control points
        let flat_points: Vec<Point3D> = control_points.into_iter().flatten().collect();

        // Handle weights
        let flat_weights = if let Some(w) = weights {
            let flat: Vec<f64> = w.into_iter().flatten().collect();
            if flat.len() != u_count * v_count {
                return Err(SurfaceError::InvalidWeightCount {
                    expected: u_count * v_count,
                    actual: flat.len(),
                });
            }
            flat
        } else {
            Vec::new()
        };

        Ok(Self {
            control_points: flat_points,
            u_count,
            v_count,
            knots_u,
            knots_v,
            weights: flat_weights,
            degree_u,
            degree_v,
        })
    }

    /// Get control point at (i, j)
    fn get_control_point(&self, i: usize, j: usize) -> Point3D {
        self.control_points[j * self.u_count + i]
    }

    /// Get weight at (i, j)
    fn get_weight(&self, i: usize, j: usize) -> f64 {
        if self.weights.is_empty() {
            1.0
        } else {
            self.weights[j * self.u_count + i]
        }
    }

    /// Evaluate surface point at (u, v)
    ///
    /// Uses tensor product B-spline evaluation.
    ///
    /// **Requirements: 8.2**
    pub fn evaluate(&self, u: f64, v: f64) -> Result<Point3D, SurfaceError> {
        // Validate parameters
        if u < 0.0 || u > 1.0 {
            return Err(SurfaceError::ParameterOutOfRange {
                param: "u",
                value: u,
            });
        }
        if v < 0.0 || v > 1.0 {
            return Err(SurfaceError::ParameterOutOfRange {
                param: "v",
                value: v,
            });
        }

        // Compute basis functions in U direction
        let basis_u =
            self.compute_basis_functions(u, &self.knots_u, self.degree_u as usize, self.u_count);

        // Compute basis functions in V direction
        let basis_v =
            self.compute_basis_functions(v, &self.knots_v, self.degree_v as usize, self.v_count);

        // Evaluate using tensor product
        let mut point = Point3D::default();
        let mut weight_sum = 0.0;

        for j in 0..self.v_count {
            for i in 0..self.u_count {
                let cp = self.get_control_point(i, j);
                let w = self.get_weight(i, j);
                let basis = basis_u[i] * basis_v[j] * w;

                point.x += cp.x * basis;
                point.y += cp.y * basis;
                point.z += cp.z * basis;
                weight_sum += basis;
            }
        }

        // Normalize for rational surfaces
        if weight_sum.abs() > 1e-10 {
            point.x /= weight_sum;
            point.y /= weight_sum;
            point.z /= weight_sum;
        }

        Ok(point)
    }

    /// Evaluate surface normal at (u, v)
    ///
    /// Computes partial derivatives and returns their cross product.
    ///
    /// **Requirements: 8.3**
    pub fn normal(&self, u: f64, v: f64) -> Result<Vec3D, SurfaceError> {
        let (du, dv) = self.partial_derivatives(u, v)?;
        Ok(du.cross(&dv).normalize())
    }

    /// Evaluate partial derivatives at (u, v)
    ///
    /// Returns (∂S/∂u, ∂S/∂v).
    ///
    /// **Requirements: 8.3**
    pub fn partial_derivatives(&self, u: f64, v: f64) -> Result<(Vec3D, Vec3D), SurfaceError> {
        // Validate parameters
        if u < 0.0 || u > 1.0 {
            return Err(SurfaceError::ParameterOutOfRange {
                param: "u",
                value: u,
            });
        }
        if v < 0.0 || v > 1.0 {
            return Err(SurfaceError::ParameterOutOfRange {
                param: "v",
                value: v,
            });
        }

        // Use finite differences for simplicity
        let h = 1e-6;

        let p0 = self.evaluate(u, v)?;

        let p_u = if u + h <= 1.0 {
            self.evaluate(u + h, v)?
        } else {
            self.evaluate(u - h, v)?
        };

        let p_v = if v + h <= 1.0 {
            self.evaluate(u, v + h)?
        } else {
            self.evaluate(u, v - h)?
        };

        let du = if u + h <= 1.0 {
            Vec3D::new((p_u.x - p0.x) / h, (p_u.y - p0.y) / h, (p_u.z - p0.z) / h)
        } else {
            Vec3D::new((p0.x - p_u.x) / h, (p0.y - p_u.y) / h, (p0.z - p_u.z) / h)
        };

        let dv = if v + h <= 1.0 {
            Vec3D::new((p_v.x - p0.x) / h, (p_v.y - p0.y) / h, (p_v.z - p0.z) / h)
        } else {
            Vec3D::new((p0.x - p_v.x) / h, (p0.y - p_v.y) / h, (p0.z - p_v.z) / h)
        };

        Ok((du, dv))
    }

    /// Compute B-spline basis functions
    fn compute_basis_functions(&self, t: f64, knots: &[f64], degree: usize, n: usize) -> Vec<f64> {
        let mut basis = vec![0.0; n];

        // Find knot span
        let span = self.find_span(t, knots, degree, n);

        // Compute non-zero basis functions
        let mut n_basis = vec![0.0; degree + 1];
        n_basis[0] = 1.0;

        for j in 1..=degree {
            let mut saved = 0.0;
            for r in 0..j {
                let left = t - knots[span + 1 - j + r];
                let right = knots[span + 1 + r] - t;
                let denom = knots[span + 1 + r] - knots[span + 1 - j + r];

                let temp = if denom.abs() > 1e-10 {
                    n_basis[r] / denom
                } else {
                    0.0
                };

                n_basis[r] = saved + right * temp;
                saved = left * temp;
            }
            n_basis[j] = saved;
        }

        // Copy to output
        for i in 0..=degree {
            let idx = span - degree + i;
            if idx < n {
                basis[idx] = n_basis[i];
            }
        }

        basis
    }

    /// Find the knot span containing parameter t
    fn find_span(&self, t: f64, knots: &[f64], degree: usize, n: usize) -> usize {
        if t >= knots[n] {
            return n - 1;
        }
        if t <= knots[degree] {
            return degree;
        }

        let mut low = degree;
        let mut high = n;
        let mut mid = (low + high) / 2;

        while t < knots[mid] || t >= knots[mid + 1] {
            if t < knots[mid] {
                high = mid;
            } else {
                low = mid;
            }
            mid = (low + high) / 2;
        }

        mid
    }

    /// Get surface dimensions
    pub fn dimensions(&self) -> (usize, usize) {
        (self.u_count, self.v_count)
    }

    /// Get surface degrees
    pub fn degrees(&self) -> (u32, u32) {
        (self.degree_u, self.degree_v)
    }

    /// Check if surface is rational
    pub fn is_rational(&self) -> bool {
        !self.weights.is_empty()
    }
}

/// 2D curve in parameter space for trimming
#[derive(Debug, Clone)]
pub struct ParameterCurve {
    /// Control points in (u, v) parameter space
    pub control_points: Vec<Point2D>,
    /// Knot vector
    pub knots: Vec<f64>,
    /// Curve degree
    pub degree: u32,
}

/// Trimmed surface representation
///
/// A trimmed surface consists of a base NURBS surface with boundary curves
/// that define the valid region of the surface.
///
/// **Requirements: 8.4**
#[derive(Debug, Clone)]
pub struct TrimmedSurface {
    /// Base NURBS surface
    pub surface: NurbsSurface,
    /// Outer boundary loop (in parameter space)
    pub outer_loop: Vec<ParameterCurve>,
    /// Inner boundary loops (holes)
    pub inner_loops: Vec<Vec<ParameterCurve>>,
}

impl TrimmedSurface {
    /// Create a new trimmed surface
    pub fn new(
        surface: NurbsSurface,
        outer_loop: Vec<ParameterCurve>,
        inner_loops: Vec<Vec<ParameterCurve>>,
    ) -> Self {
        Self {
            surface,
            outer_loop,
            inner_loops,
        }
    }

    /// Create an untrimmed surface (full parameter domain)
    pub fn untrimmed(surface: NurbsSurface) -> Self {
        Self {
            surface,
            outer_loop: Vec::new(),
            inner_loops: Vec::new(),
        }
    }

    /// Check if a parameter point is inside the trimmed region
    pub fn is_inside(&self, u: f64, v: f64) -> bool {
        if self.outer_loop.is_empty() && self.inner_loops.is_empty() {
            return true;
        }

        let point = Point2D::new(u, v);

        if !self.outer_loop.is_empty() {
            let outer_polygon = Self::loop_to_polygon(&self.outer_loop);
            if outer_polygon.len() < 3 || !Self::point_in_polygon(point, &outer_polygon) {
                return false;
            }
        }

        for inner_loop in &self.inner_loops {
            let hole_polygon = Self::loop_to_polygon(inner_loop);
            if hole_polygon.len() >= 3 && Self::point_in_polygon(point, &hole_polygon) {
                return false;
            }
        }

        true
    }

    /// Evaluate surface point if inside trimmed region
    pub fn evaluate(&self, u: f64, v: f64) -> Result<Option<Point3D>, SurfaceError> {
        if self.is_inside(u, v) {
            Ok(Some(self.surface.evaluate(u, v)?))
        } else {
            Ok(None)
        }
    }

    fn loop_to_polygon(curves: &[ParameterCurve]) -> Vec<Point2D> {
        let mut polygon: Vec<Point2D> = Vec::new();

        for curve in curves {
            let sampled = Self::sample_parameter_curve(curve, 32);
            for point in sampled {
                if polygon
                    .last()
                    .map(|last| (last.x - point.x).abs() < 1e-9 && (last.y - point.y).abs() < 1e-9)
                    .unwrap_or(false)
                {
                    continue;
                }
                polygon.push(point);
            }
        }

        if polygon.len() >= 2 {
            let first = polygon[0];
            let last = polygon[polygon.len() - 1];
            if (first.x - last.x).abs() > 1e-9 || (first.y - last.y).abs() > 1e-9 {
                polygon.push(first);
            }
        }

        polygon
    }

    fn sample_parameter_curve(curve: &ParameterCurve, segments: usize) -> Vec<Point2D> {
        let control_points = &curve.control_points;
        if control_points.len() <= 1 {
            return control_points.clone();
        }
        if control_points.len() == 2 || curve.degree <= 1 {
            return control_points.clone();
        }

        let n = control_points.len();
        let degree = (curve.degree as usize).min(n - 1);
        let knots = if curve.knots.len() >= n + degree + 1 {
            curve.knots.clone()
        } else {
            let mut generated = Vec::with_capacity(n + degree + 1);
            for _ in 0..=degree {
                generated.push(0.0);
            }
            let inner = n - degree;
            for i in 1..inner {
                generated.push(i as f64 / inner as f64);
            }
            for _ in 0..=degree {
                generated.push(1.0);
            }
            generated
        };

        let t_min = knots[degree];
        let t_max = knots[n];
        let sample_count = segments.max(4);
        let mut points = Vec::with_capacity(sample_count + 1);

        for i in 0..=sample_count {
            let mut t = t_min + (t_max - t_min) * (i as f64 / sample_count as f64);
            if i == sample_count {
                t = t_max - 1e-10;
            }

            let mut x = 0.0;
            let mut y = 0.0;
            for j in 0..n {
                let basis = Self::parameter_curve_basis(j, degree, t, &knots);
                x += control_points[j].x * basis;
                y += control_points[j].y * basis;
            }
            points.push(Point2D::new(x, y));
        }

        points
    }

    fn parameter_curve_basis(i: usize, p: usize, t: f64, knots: &[f64]) -> f64 {
        if p == 0 {
            if knots[i] <= t && t < knots[i + 1] {
                1.0
            } else {
                0.0
            }
        } else {
            let mut value = 0.0;
            let left = knots[i + p] - knots[i];
            if left.abs() > 1e-12 {
                value += (t - knots[i]) / left * Self::parameter_curve_basis(i, p - 1, t, knots);
            }

            let right = knots[i + p + 1] - knots[i + 1];
            if right.abs() > 1e-12 {
                value += (knots[i + p + 1] - t) / right
                    * Self::parameter_curve_basis(i + 1, p - 1, t, knots);
            }
            value
        }
    }

    fn point_in_polygon(point: Point2D, polygon: &[Point2D]) -> bool {
        if polygon.len() < 3 {
            return false;
        }

        for pair in polygon.windows(2) {
            if Self::point_on_segment(point, pair[0], pair[1]) {
                return true;
            }
        }

        let mut inside = false;
        let mut j = polygon.len() - 1;
        for i in 0..polygon.len() {
            let pi = polygon[i];
            let pj = polygon[j];
            let intersects = ((pi.y > point.y) != (pj.y > point.y))
                && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y + 1e-12) + pi.x);
            if intersects {
                inside = !inside;
            }
            j = i;
        }

        inside
    }

    fn point_on_segment(point: Point2D, start: Point2D, end: Point2D) -> bool {
        let cross =
            (point.y - start.y) * (end.x - start.x) - (point.x - start.x) * (end.y - start.y);
        if cross.abs() > 1e-9 {
            return false;
        }
        let dot = (point.x - start.x) * (end.x - start.x) + (point.y - start.y) * (end.y - start.y);
        if dot < -1e-9 {
            return false;
        }
        let len_sq = (end.x - start.x).powi(2) + (end.y - start.y).powi(2);
        dot <= len_sq + 1e-9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point3d_operations() {
        let p1 = Point3D::new(1.0, 2.0, 3.0);
        let p2 = Point3D::new(4.0, 5.0, 6.0);

        let dist = p1.distance(&p2);
        assert!((dist - 5.196152422706632).abs() < 1e-10);
    }

    #[test]
    fn test_vec3d_cross_product() {
        let v1 = Vec3D::new(1.0, 0.0, 0.0);
        let v2 = Vec3D::new(0.0, 1.0, 0.0);
        let cross = v1.cross(&v2);

        assert!((cross.x - 0.0).abs() < 1e-10);
        assert!((cross.y - 0.0).abs() < 1e-10);
        assert!((cross.z - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_simple_bilinear_surface() {
        // Create a simple bilinear surface (degree 1 in both directions)
        let control_points = vec![
            vec![Point3D::new(0.0, 0.0, 0.0), Point3D::new(1.0, 0.0, 0.0)],
            vec![Point3D::new(0.0, 1.0, 0.0), Point3D::new(1.0, 1.0, 1.0)],
        ];

        let knots_u = vec![0.0, 0.0, 1.0, 1.0];
        let knots_v = vec![0.0, 0.0, 1.0, 1.0];

        let surface = NurbsSurface::new(control_points, knots_u, knots_v, None, 1, 1).unwrap();

        // Evaluate at corners
        let p00 = surface.evaluate(0.0, 0.0).unwrap();
        assert!((p00.x - 0.0).abs() < 1e-10);
        assert!((p00.y - 0.0).abs() < 1e-10);

        let p11 = surface.evaluate(1.0, 1.0).unwrap();
        assert!((p11.x - 1.0).abs() < 1e-10);
        assert!((p11.y - 1.0).abs() < 1e-10);
        assert!((p11.z - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_trimmed_surface_outer_and_inner_loops() {
        let control_points = vec![
            vec![Point3D::new(0.0, 0.0, 0.0), Point3D::new(1.0, 0.0, 0.0)],
            vec![Point3D::new(0.0, 1.0, 0.0), Point3D::new(1.0, 1.0, 0.0)],
        ];
        let surface = NurbsSurface::new(
            control_points,
            vec![0.0, 0.0, 1.0, 1.0],
            vec![0.0, 0.0, 1.0, 1.0],
            None,
            1,
            1,
        )
        .unwrap();

        let outer = vec![ParameterCurve {
            control_points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(1.0, 0.0),
                Point2D::new(1.0, 1.0),
                Point2D::new(0.0, 1.0),
                Point2D::new(0.0, 0.0),
            ],
            knots: Vec::new(),
            degree: 1,
        }];
        let inner = vec![vec![ParameterCurve {
            control_points: vec![
                Point2D::new(0.4, 0.4),
                Point2D::new(0.6, 0.4),
                Point2D::new(0.6, 0.6),
                Point2D::new(0.4, 0.6),
                Point2D::new(0.4, 0.4),
            ],
            knots: Vec::new(),
            degree: 1,
        }]];

        let trimmed = TrimmedSurface::new(surface, outer, inner);
        assert!(trimmed.is_inside(0.2, 0.2));
        assert!(!trimmed.is_inside(0.5, 0.5));
        assert!(!trimmed.is_inside(1.2, 0.5));
    }

    #[test]
    fn test_trimmed_surface_evaluate_respects_trim_region() {
        let control_points = vec![
            vec![Point3D::new(0.0, 0.0, 0.0), Point3D::new(1.0, 0.0, 0.0)],
            vec![Point3D::new(0.0, 1.0, 0.0), Point3D::new(1.0, 1.0, 0.0)],
        ];
        let surface = NurbsSurface::new(
            control_points,
            vec![0.0, 0.0, 1.0, 1.0],
            vec![0.0, 0.0, 1.0, 1.0],
            None,
            1,
            1,
        )
        .unwrap();

        let outer = vec![ParameterCurve {
            control_points: vec![
                Point2D::new(0.0, 0.0),
                Point2D::new(1.0, 0.0),
                Point2D::new(1.0, 1.0),
                Point2D::new(0.0, 1.0),
                Point2D::new(0.0, 0.0),
            ],
            knots: Vec::new(),
            degree: 1,
        }];

        let trimmed = TrimmedSurface::new(surface, outer, vec![]);
        assert!(trimmed.evaluate(0.8, 0.8).unwrap().is_some());
        assert!(trimmed.evaluate(1.2, 0.8).unwrap().is_none());
    }
}
