//! NURBS (Non-Uniform Rational B-Spline) curve evaluator
//!
//! This module provides a complete implementation of NURBS curve evaluation
//! using De Boor's algorithm for numerical stability.

use hycad_core_types::{Entity, Point2D};
use thiserror::Error;

/// Errors that can occur during NURBS operations
#[derive(Debug, Error)]
pub enum NurbsError {
    #[error("Invalid knot vector: must be non-decreasing")]
    InvalidKnotVector,
    #[error("Knot vector length mismatch: expected {expected}, got {actual}")]
    KnotVectorLengthMismatch { expected: usize, actual: usize },
    #[error("Weight count mismatch: expected {expected}, got {actual}")]
    WeightCountMismatch { expected: usize, actual: usize },
    #[error("Invalid degree: {0} (must be >= 1)")]
    InvalidDegree(i32),
    #[error("Insufficient control points: need at least {min} for degree {degree}")]
    InsufficientControlPoints { min: usize, degree: i32 },
    #[error("Parameter out of range: {0} (must be in [0, 1])")]
    ParameterOutOfRange(f64),
    #[error("Entity is not a spline")]
    NotASpline,
}

/// NURBS curve evaluator using De Boor's algorithm
///
/// Supports both rational (weighted) and non-rational B-splines.
/// Uses f64 precision for all calculations.
#[derive(Debug, Clone)]
pub struct NurbsEvaluator {
    /// Control points in 2D
    control_points: Vec<Point2D>,
    /// Knot vector (non-decreasing)
    knots: Vec<f64>,
    /// Weights for rational B-splines (None for non-rational)
    weights: Option<Vec<f64>>,
    /// Curve degree
    degree: usize,
}

impl NurbsEvaluator {
    /// Create a new NURBS evaluator from spline entity data
    pub fn from_spline(entity: &Entity) -> Result<Self, NurbsError> {
        match entity {
            Entity::Spline {
                control_points,
                degree,
                knots,
                weights,
                ..
            } => Self::new(
                control_points.clone(),
                knots.clone(),
                weights.clone(),
                *degree,
            ),
            _ => Err(NurbsError::NotASpline),
        }
    }

    /// Create a new NURBS evaluator with validation
    pub fn new(
        control_points: Vec<Point2D>,
        knots: Vec<f64>,
        weights: Vec<f64>,
        degree: i32,
    ) -> Result<Self, NurbsError> {
        // Validate degree
        if degree < 1 {
            return Err(NurbsError::InvalidDegree(degree));
        }
        let degree = degree as usize;

        // Validate control points count
        let n = control_points.len();
        if n < degree + 1 {
            return Err(NurbsError::InsufficientControlPoints {
                min: degree + 1,
                degree: degree as i32,
            });
        }

        // Validate knot vector length: m = n + p + 1
        let expected_knots = n + degree + 1;
        if !knots.is_empty() && knots.len() != expected_knots {
            return Err(NurbsError::KnotVectorLengthMismatch {
                expected: expected_knots,
                actual: knots.len(),
            });
        }

        // Validate knot vector is non-decreasing
        for i in 1..knots.len() {
            if knots[i] < knots[i - 1] {
                return Err(NurbsError::InvalidKnotVector);
            }
        }

        // Validate weights if provided
        let weights = if weights.is_empty() {
            None
        } else {
            if weights.len() != n {
                return Err(NurbsError::WeightCountMismatch {
                    expected: n,
                    actual: weights.len(),
                });
            }
            Some(weights)
        };

        // Generate uniform knot vector if not provided
        let knots = if knots.is_empty() {
            Self::generate_uniform_knots(n, degree)
        } else {
            knots
        };

        Ok(Self {
            control_points,
            knots,
            weights,
            degree,
        })
    }

    /// Generate a uniform clamped knot vector
    fn generate_uniform_knots(n: usize, degree: usize) -> Vec<f64> {
        let m = n + degree + 1;
        let mut knots = Vec::with_capacity(m);

        for i in 0..m {
            if i <= degree {
                knots.push(0.0);
            } else if i >= m - degree - 1 {
                knots.push(1.0);
            } else {
                knots.push((i - degree) as f64 / (m - 2 * degree - 1) as f64);
            }
        }

        knots
    }

    /// Find the knot span index containing parameter u
    /// Returns i such that knots[i] <= u < knots[i+1]
    pub fn find_span(&self, u: f64) -> usize {
        let n = self.control_points.len() - 1;
        let p = self.degree;

        // Special case: u at the end
        if u >= self.knots[n + 1] {
            return n;
        }

        // Binary search
        let mut low = p;
        let mut high = n + 1;
        let mut mid = (low + high) / 2;

        while u < self.knots[mid] || u >= self.knots[mid + 1] {
            if u < self.knots[mid] {
                high = mid;
            } else {
                low = mid;
            }
            mid = (low + high) / 2;
        }

        mid
    }

    /// Compute the non-zero basis functions at parameter u
    /// Returns a vector of p+1 basis function values
    pub fn basis_functions(&self, span: usize, u: f64) -> Vec<f64> {
        let p = self.degree;
        let mut n = vec![0.0; p + 1];
        let mut left = vec![0.0; p + 1];
        let mut right = vec![0.0; p + 1];

        n[0] = 1.0;

        for j in 1..=p {
            left[j] = u - self.knots[span + 1 - j];
            right[j] = self.knots[span + j] - u;
            let mut saved = 0.0;

            for r in 0..j {
                let temp = n[r] / (right[r + 1] + left[j - r]);
                n[r] = saved + right[r + 1] * temp;
                saved = left[j - r] * temp;
            }
            n[j] = saved;
        }

        n
    }

    /// Evaluate the curve point at parameter u using De Boor's algorithm
    pub fn evaluate(&self, u: f64) -> Point2D {
        // Clamp u to valid range
        let u = u.clamp(0.0, 1.0);

        // Map u from [0,1] to actual knot range
        let u_min = self.knots[self.degree];
        let u_max = self.knots[self.control_points.len()];
        let u_mapped = u_min + u * (u_max - u_min);

        let span = self.find_span(u_mapped);
        let basis = self.basis_functions(span, u_mapped);

        if let Some(ref weights) = self.weights {
            // Rational B-spline (NURBS)
            self.evaluate_rational(span, &basis, weights)
        } else {
            // Non-rational B-spline
            self.evaluate_non_rational(span, &basis)
        }
    }

    /// Evaluate non-rational B-spline
    fn evaluate_non_rational(&self, span: usize, basis: &[f64]) -> Point2D {
        let p = self.degree;
        let mut x = 0.0;
        let mut y = 0.0;

        for i in 0..=p {
            let idx = span - p + i;
            x += basis[i] * self.control_points[idx].x;
            y += basis[i] * self.control_points[idx].y;
        }

        Point2D::new(x, y)
    }

    /// Evaluate rational B-spline (NURBS)
    fn evaluate_rational(&self, span: usize, basis: &[f64], weights: &[f64]) -> Point2D {
        let p = self.degree;
        let mut x = 0.0;
        let mut y = 0.0;
        let mut w = 0.0;

        for i in 0..=p {
            let idx = span - p + i;
            let weighted_basis = basis[i] * weights[idx];
            x += weighted_basis * self.control_points[idx].x;
            y += weighted_basis * self.control_points[idx].y;
            w += weighted_basis;
        }

        if w.abs() < 1e-10 {
            // Fallback to avoid division by zero
            Point2D::new(x, y)
        } else {
            Point2D::new(x / w, y / w)
        }
    }

    /// Get the degree of the curve
    pub fn degree(&self) -> usize {
        self.degree
    }

    /// Get the control points
    pub fn control_points(&self) -> &[Point2D] {
        &self.control_points
    }

    /// Get the knot vector
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// Check if this is a rational B-spline
    pub fn is_rational(&self) -> bool {
        self.weights.is_some()
    }
}

impl NurbsEvaluator {
    /// Compute basis function derivatives
    /// Returns a 2D array where ders[k][j] is the k-th derivative of N_{span-p+j,p}
    fn basis_function_derivatives(&self, span: usize, u: f64, n_derivs: usize) -> Vec<Vec<f64>> {
        let p = self.degree;
        let mut ndu = vec![vec![0.0; p + 1]; p + 1];
        let mut left = vec![0.0; p + 1];
        let mut right = vec![0.0; p + 1];
        let mut a = vec![vec![0.0; p + 1]; 2];
        let mut ders = vec![vec![0.0; p + 1]; n_derivs + 1];

        ndu[0][0] = 1.0;

        for j in 1..=p {
            left[j] = u - self.knots[span + 1 - j];
            right[j] = self.knots[span + j] - u;
            let mut saved = 0.0;

            for r in 0..j {
                // Lower triangle
                ndu[j][r] = right[r + 1] + left[j - r];
                let temp = ndu[r][j - 1] / ndu[j][r];
                // Upper triangle
                ndu[r][j] = saved + right[r + 1] * temp;
                saved = left[j - r] * temp;
            }
            ndu[j][j] = saved;
        }

        // Load basis functions
        for j in 0..=p {
            ders[0][j] = ndu[j][p];
        }

        // Compute derivatives
        for r in 0..=p {
            let mut s1 = 0;
            let mut s2 = 1;
            a[0][0] = 1.0;

            for k in 1..=n_derivs.min(p) {
                let mut d = 0.0;
                let rk = r as i32 - k as i32;
                let pk = (p as i32 - k as i32) as usize;

                if rk >= 0 {
                    a[s2][0] = a[s1][0] / ndu[pk + 1][rk as usize];
                    d = a[s2][0] * ndu[rk as usize][pk];
                }

                let j1 = if rk >= -1 { 1 } else { (-rk) as usize };
                let j2 = if (r as i32 - 1) <= pk as i32 {
                    k - 1
                } else {
                    p - r
                };

                for j in j1..=j2 {
                    a[s2][j] = (a[s1][j] - a[s1][j - 1]) / ndu[pk + 1][(rk + j as i32) as usize];
                    d += a[s2][j] * ndu[(rk + j as i32) as usize][pk];
                }

                if r <= pk {
                    a[s2][k] = -a[s1][k - 1] / ndu[pk + 1][r];
                    d += a[s2][k] * ndu[r][pk];
                }

                ders[k][r] = d;
                std::mem::swap(&mut s1, &mut s2);
            }
        }

        // Multiply by correct factors
        let mut r = p as f64;
        for k in 1..=n_derivs.min(p) {
            for j in 0..=p {
                ders[k][j] *= r;
            }
            r *= (p - k) as f64;
        }

        ders
    }

    /// Evaluate first derivative (tangent) at parameter u
    pub fn evaluate_derivative(&self, u: f64) -> Point2D {
        let derivs = self.evaluate_derivatives(u, 1);
        derivs[1]
    }

    /// Evaluate second derivative at parameter u
    pub fn evaluate_second_derivative(&self, u: f64) -> Point2D {
        let derivs = self.evaluate_derivatives(u, 2);
        derivs[2]
    }

    /// Evaluate curve and derivatives up to order n
    pub fn evaluate_derivatives(&self, u: f64, n: usize) -> Vec<Point2D> {
        let u = u.clamp(0.0, 1.0);
        let u_min = self.knots[self.degree];
        let u_max = self.knots[self.control_points.len()];
        let u_mapped = u_min + u * (u_max - u_min);
        let du = u_max - u_min; // Scale factor for derivatives

        let span = self.find_span(u_mapped);
        let ders = self.basis_function_derivatives(span, u_mapped, n);

        if let Some(ref weights) = self.weights {
            self.evaluate_rational_derivatives(span, &ders, weights, n, du)
        } else {
            self.evaluate_non_rational_derivatives(span, &ders, n, du)
        }
    }

    fn evaluate_non_rational_derivatives(
        &self,
        span: usize,
        ders: &[Vec<f64>],
        n: usize,
        du: f64,
    ) -> Vec<Point2D> {
        let p = self.degree;
        let mut result = vec![Point2D::new(0.0, 0.0); n + 1];

        for k in 0..=n.min(p) {
            let mut x = 0.0;
            let mut y = 0.0;
            for j in 0..=p {
                let idx = span - p + j;
                x += ders[k][j] * self.control_points[idx].x;
                y += ders[k][j] * self.control_points[idx].y;
            }
            // Scale derivatives by du^k
            let scale = du.powi(-(k as i32));
            result[k] = Point2D::new(x * scale, y * scale);
        }

        result
    }

    fn evaluate_rational_derivatives(
        &self,
        span: usize,
        ders: &[Vec<f64>],
        weights: &[f64],
        n: usize,
        du: f64,
    ) -> Vec<Point2D> {
        let p = self.degree;
        let n = n.min(p);

        // First compute Aders (weighted point derivatives) and wders (weight derivatives)
        let mut aders = vec![Point2D::new(0.0, 0.0); n + 1];
        let mut wders = vec![0.0; n + 1];

        for k in 0..=n.min(p) {
            let mut ax = 0.0;
            let mut ay = 0.0;
            let mut w = 0.0;
            for j in 0..=p {
                let idx = span - p + j;
                let wj = weights[idx];
                ax += ders[k][j] * wj * self.control_points[idx].x;
                ay += ders[k][j] * wj * self.control_points[idx].y;
                w += ders[k][j] * wj;
            }
            aders[k] = Point2D::new(ax, ay);
            wders[k] = w;
        }

        // Apply quotient rule for rational derivatives
        let mut result = vec![Point2D::new(0.0, 0.0); n + 1];

        for k in 0..=n {
            let mut vx = aders[k].x;
            let mut vy = aders[k].y;

            for i in 1..=k {
                let bin = binomial(k, i) as f64;
                vx -= bin * wders[i] * result[k - i].x;
                vy -= bin * wders[i] * result[k - i].y;
            }

            let scale = du.powi(-(k as i32));
            result[k] = Point2D::new(vx / wders[0] * scale, vy / wders[0] * scale);
        }

        result
    }

    /// Calculate curvature at parameter u
    pub fn curvature(&self, u: f64) -> f64 {
        let derivs = self.evaluate_derivatives(u, 2);
        let d1 = derivs[1];
        let d2 = derivs[2];

        // Curvature = |d1 x d2| / |d1|^3
        let cross = d1.x * d2.y - d1.y * d2.x;
        let d1_len = (d1.x * d1.x + d1.y * d1.y).sqrt();

        if d1_len < 1e-10 {
            0.0
        } else {
            cross.abs() / (d1_len * d1_len * d1_len)
        }
    }
}

/// Compute binomial coefficient C(n, k)
fn binomial(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    if k == 0 || k == n {
        return 1;
    }

    let k = k.min(n - k);
    let mut result = 1;
    for i in 0..k {
        result = result * (n - i) / (i + 1);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_spline() {
        // A degree-1 spline through two points is a line
        let points = vec![Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0)];
        let knots = vec![0.0, 0.0, 1.0, 1.0];
        let evaluator = NurbsEvaluator::new(points, knots, vec![], 1).unwrap();

        let mid = evaluator.evaluate(0.5);
        assert!((mid.x - 5.0).abs() < 1e-10);
        assert!((mid.y - 5.0).abs() < 1e-10);
    }

    #[test]
    fn test_quadratic_spline() {
        // Quadratic B-spline
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(5.0, 10.0),
            Point2D::new(10.0, 0.0),
        ];
        let evaluator = NurbsEvaluator::new(points, vec![], vec![], 2).unwrap();

        // Endpoints should be at control points for clamped spline
        let start = evaluator.evaluate(0.0);
        let end = evaluator.evaluate(1.0);

        assert!((start.x - 0.0).abs() < 1e-10);
        assert!((start.y - 0.0).abs() < 1e-10);
        assert!((end.x - 10.0).abs() < 1e-10);
        assert!((end.y - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_rational_circle() {
        // A rational B-spline can represent a perfect circle
        // Using 9-point construction for a full circle
        let r = 1.0;
        let w = std::f64::consts::FRAC_1_SQRT_2; // 1/sqrt(2)

        let points = vec![
            Point2D::new(r, 0.0),
            Point2D::new(r, r),
            Point2D::new(0.0, r),
            Point2D::new(-r, r),
            Point2D::new(-r, 0.0),
            Point2D::new(-r, -r),
            Point2D::new(0.0, -r),
            Point2D::new(r, -r),
            Point2D::new(r, 0.0),
        ];

        let weights = vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0];
        let knots = vec![
            0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0,
        ];

        let evaluator = NurbsEvaluator::new(points, knots, weights, 2).unwrap();

        // Check that points lie on the circle
        for i in 0..=10 {
            let u = i as f64 / 10.0;
            let p = evaluator.evaluate(u);
            let dist = (p.x * p.x + p.y * p.y).sqrt();
            assert!(
                (dist - r).abs() < 1e-10,
                "Point at u={} has distance {} from origin",
                u,
                dist
            );
        }
    }
}

/// Adaptive tessellation for NURBS curves
///
/// Uses recursive subdivision based on curvature and screen-space error tolerance.
#[derive(Debug, Clone)]
pub struct AdaptiveTessellator {
    /// Maximum screen-space error tolerance (in pixels)
    tolerance: f64,
    /// Maximum recursion depth
    max_depth: u32,
    /// Minimum segment length (to prevent infinite recursion)
    min_segment_length: f64,
}

impl Default for AdaptiveTessellator {
    fn default() -> Self {
        Self {
            tolerance: 0.5, // Half pixel tolerance
            max_depth: 10,  // Maximum 10 levels of subdivision
            min_segment_length: 1e-6,
        }
    }
}

impl AdaptiveTessellator {
    /// Create a new adaptive tessellator with specified tolerance
    pub fn new(tolerance: f64) -> Self {
        Self {
            tolerance,
            ..Default::default()
        }
    }

    /// Set the maximum recursion depth
    pub fn with_max_depth(mut self, depth: u32) -> Self {
        self.max_depth = depth;
        self
    }

    /// Tessellate a NURBS curve adaptively based on view scale
    ///
    /// # Arguments
    /// * `evaluator` - The NURBS curve evaluator
    /// * `view_scale` - Pixels per drawing unit (zoom level)
    ///
    /// # Returns
    /// A vector of points approximating the curve
    pub fn tessellate(&self, evaluator: &NurbsEvaluator, view_scale: f64) -> Vec<Point2D> {
        let mut points = Vec::new();

        // Start with the first point
        let start = evaluator.evaluate(0.0);
        points.push(start);

        // Recursively subdivide
        self.subdivide(
            evaluator,
            0.0,
            1.0,
            &start,
            &evaluator.evaluate(1.0),
            view_scale,
            0,
            &mut points,
        );

        points
    }

    /// Recursive subdivision based on midpoint deviation
    fn subdivide(
        &self,
        evaluator: &NurbsEvaluator,
        u0: f64,
        u1: f64,
        p0: &Point2D,
        p1: &Point2D,
        view_scale: f64,
        depth: u32,
        points: &mut Vec<Point2D>,
    ) {
        // Check termination conditions
        if depth >= self.max_depth {
            points.push(*p1);
            return;
        }

        let segment_length = ((p1.x - p0.x).powi(2) + (p1.y - p0.y).powi(2)).sqrt();
        if segment_length < self.min_segment_length {
            points.push(*p1);
            return;
        }

        // Evaluate midpoint
        let u_mid = (u0 + u1) / 2.0;
        let p_mid = evaluator.evaluate(u_mid);

        // Calculate deviation from linear interpolation
        let linear_mid = Point2D::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);

        let deviation =
            ((p_mid.x - linear_mid.x).powi(2) + (p_mid.y - linear_mid.y).powi(2)).sqrt();

        // Convert to screen space
        let screen_deviation = deviation * view_scale;

        if screen_deviation > self.tolerance {
            // Subdivide further
            self.subdivide(
                evaluator,
                u0,
                u_mid,
                p0,
                &p_mid,
                view_scale,
                depth + 1,
                points,
            );
            self.subdivide(
                evaluator,
                u_mid,
                u1,
                &p_mid,
                p1,
                view_scale,
                depth + 1,
                points,
            );
        } else {
            // Accept this segment
            points.push(*p1);
        }
    }

    /// Tessellate with a fixed number of segments (for comparison/fallback)
    pub fn tessellate_uniform(&self, evaluator: &NurbsEvaluator, segments: usize) -> Vec<Point2D> {
        let mut points = Vec::with_capacity(segments + 1);

        for i in 0..=segments {
            let u = i as f64 / segments as f64;
            points.push(evaluator.evaluate(u));
        }

        points
    }

    /// Get the tolerance value
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// Get the maximum depth
    pub fn max_depth(&self) -> u32 {
        self.max_depth
    }
}

#[cfg(test)]
mod tessellation_tests {
    use super::*;

    #[test]
    fn test_adaptive_tessellation_line() {
        // A degree-1 spline (line) should need minimal tessellation
        let points = vec![Point2D::new(0.0, 0.0), Point2D::new(100.0, 100.0)];
        let evaluator = NurbsEvaluator::new(points, vec![], vec![], 1).unwrap();

        let tessellator = AdaptiveTessellator::new(0.5);
        let result = tessellator.tessellate(&evaluator, 1.0);

        // Should have exactly 2 points (start and end)
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_adaptive_tessellation_curve() {
        // A curved spline should produce more points
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(25.0, 100.0),
            Point2D::new(75.0, 100.0),
            Point2D::new(100.0, 0.0),
        ];
        let evaluator = NurbsEvaluator::new(points, vec![], vec![], 3).unwrap();

        let tessellator = AdaptiveTessellator::new(0.5);
        let result = tessellator.tessellate(&evaluator, 1.0);

        // Should have more than 2 points due to curvature
        assert!(result.len() > 2);

        // First and last points should match control points
        assert!((result[0].x - 0.0).abs() < 1e-6);
        assert!((result[0].y - 0.0).abs() < 1e-6);
        assert!((result.last().unwrap().x - 100.0).abs() < 1e-6);
        assert!((result.last().unwrap().y - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_higher_zoom_more_points() {
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(25.0, 100.0),
            Point2D::new(75.0, 100.0),
            Point2D::new(100.0, 0.0),
        ];
        let evaluator = NurbsEvaluator::new(points, vec![], vec![], 3).unwrap();

        let tessellator = AdaptiveTessellator::new(0.5);

        let result_low_zoom = tessellator.tessellate(&evaluator, 0.1);
        let result_high_zoom = tessellator.tessellate(&evaluator, 10.0);

        // Higher zoom should produce more points
        assert!(result_high_zoom.len() >= result_low_zoom.len());
    }
}
