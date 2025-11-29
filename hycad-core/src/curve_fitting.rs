//! Curve Fitting Module
//!
//! This module provides functionality for fitting B-spline curves to point sets.
//! It supports both interpolating (passing through all points) and approximating
//! (within tolerance) curve fits.
//!
//! **Requirements: 7.1, 7.2, 7.3, 7.4**

use crate::Point2D;

/// Error types for curve fitting operations
#[derive(Debug, Clone, thiserror::Error)]
pub enum FittingError {
    #[error("Insufficient points: need at least {min} points, got {actual}")]
    InsufficientPoints { min: usize, actual: usize },
    #[error("Invalid degree: {0} (must be >= 1 and <= points - 1)")]
    InvalidDegree(u32),
    #[error("Tolerance must be positive: {0}")]
    InvalidTolerance(f64),
    #[error("Linear system solve failed")]
    SolveFailed,
    #[error("Parameterization failed: points may be coincident")]
    ParameterizationFailed,
}

/// Result of a curve fitting operation
#[derive(Debug, Clone)]
pub struct FittedCurve {
    /// Control points of the fitted B-spline
    pub control_points: Vec<Point2D>,
    /// Knot vector
    pub knots: Vec<f64>,
    /// Weights (empty for non-rational B-splines)
    pub weights: Vec<f64>,
    /// Curve degree
    pub degree: u32,
    /// Whether the curve is closed (periodic)
    pub closed: bool,
    /// Maximum fitting error (for approximating fits)
    pub max_error: f64,
}

/// Curve fitting algorithm for converting point sets to B-splines
///
/// **Requirements: 7.1, 7.2**
pub struct CurveFitter {
    /// Fitting tolerance (maximum deviation from input points)
    tolerance: f64,
    /// Target curve degree
    degree: u32,
}

impl CurveFitter {
    /// Create a new curve fitter with default parameters
    pub fn new() -> Self {
        Self {
            tolerance: 1e-6,
            degree: 3, // Cubic B-spline by default
        }
    }

    /// Create a curve fitter with specified tolerance and degree
    pub fn with_params(tolerance: f64, degree: u32) -> Result<Self, FittingError> {
        if tolerance <= 0.0 {
            return Err(FittingError::InvalidTolerance(tolerance));
        }
        if degree < 1 {
            return Err(FittingError::InvalidDegree(degree));
        }
        Ok(Self { tolerance, degree })
    }

    /// Set the fitting tolerance
    pub fn set_tolerance(&mut self, tolerance: f64) -> Result<(), FittingError> {
        if tolerance <= 0.0 {
            return Err(FittingError::InvalidTolerance(tolerance));
        }
        self.tolerance = tolerance;
        Ok(())
    }

    /// Set the target degree
    pub fn set_degree(&mut self, degree: u32) -> Result<(), FittingError> {
        if degree < 1 {
            return Err(FittingError::InvalidDegree(degree));
        }
        self.degree = degree;
        Ok(())
    }

    /// Get the current tolerance
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    /// Get the current degree
    pub fn degree(&self) -> u32 {
        self.degree
    }

    /// Fit an interpolating B-spline curve through a set of points
    ///
    /// The resulting curve passes exactly through all input points.
    ///
    /// **Requirements: 7.1**
    pub fn fit_interpolating(
        &self,
        points: &[Point2D],
        closed: bool,
    ) -> Result<FittedCurve, FittingError> {
        let n = points.len();
        let p = self.degree as usize;

        // Validate input
        if n < 2 {
            return Err(FittingError::InsufficientPoints { min: 2, actual: n });
        }
        if p >= n {
            return Err(FittingError::InvalidDegree(self.degree));
        }

        // Compute parameterization using chord-length method
        let params = self.compute_chord_length_params(points)?;

        // Generate knot vector
        let knots = self.generate_interpolation_knots(&params, p, closed);

        // For interpolating fit, control points = input points for degree 1
        // For higher degrees, we need to solve a linear system
        let control_points = if p == 1 {
            points.to_vec()
        } else {
            self.solve_interpolation_system(points, &params, &knots, p, closed)?
        };

        Ok(FittedCurve {
            control_points,
            knots,
            weights: Vec::new(), // Non-rational B-spline
            degree: self.degree,
            closed,
            max_error: 0.0, // Interpolating fit has zero error at data points
        })
    }

    /// Fit an approximating B-spline curve within the specified tolerance
    ///
    /// The resulting curve approximates the input points within the tolerance.
    /// Uses fewer control points than interpolating fit when possible.
    ///
    /// **Requirements: 7.3**
    pub fn fit_approximating(
        &self,
        points: &[Point2D],
        closed: bool,
    ) -> Result<FittedCurve, FittingError> {
        let n = points.len();
        let p = self.degree as usize;

        // Validate input
        if n < 2 {
            return Err(FittingError::InsufficientPoints { min: 2, actual: n });
        }

        // Start with minimum control points and increase until tolerance is met
        let min_control_points = p + 1;
        let max_control_points = n;

        // Compute parameterization
        let params = self.compute_chord_length_params(points)?;

        // Try increasing number of control points until tolerance is met
        let mut best_result: Option<FittedCurve> = None;
        let mut best_error = f64::MAX;

        for num_cp in min_control_points..=max_control_points {
            match self.fit_with_control_point_count(points, &params, num_cp, p, closed) {
                Ok(curve) => {
                    if curve.max_error < best_error {
                        best_error = curve.max_error;
                        best_result = Some(curve.clone());
                    }
                    
                    // If we meet tolerance, we're done
                    if curve.max_error <= self.tolerance {
                        return Ok(curve);
                    }
                }
                Err(_) => {
                    // Continue trying with more control points
                }
            }
        }

        // Return best result even if it doesn't meet tolerance
        best_result.ok_or(FittingError::SolveFailed)
    }

    /// Compute chord-length parameterization for input points
    ///
    /// **Requirements: 7.2**
    fn compute_chord_length_params(&self, points: &[Point2D]) -> Result<Vec<f64>, FittingError> {
        let n = points.len();
        if n < 2 {
            return Err(FittingError::InsufficientPoints { min: 2, actual: n });
        }

        // Compute cumulative chord lengths
        let mut chord_lengths = vec![0.0];
        for i in 1..n {
            let dx = points[i].x - points[i - 1].x;
            let dy = points[i].y - points[i - 1].y;
            let chord = (dx * dx + dy * dy).sqrt();
            chord_lengths.push(chord_lengths[i - 1] + chord);
        }

        let total_length = chord_lengths[n - 1];
        if total_length < 1e-10 {
            return Err(FittingError::ParameterizationFailed);
        }

        // Normalize to [0, 1]
        let params: Vec<f64> = chord_lengths.iter().map(|&l| l / total_length).collect();
        Ok(params)
    }

    /// Generate knot vector for interpolation
    fn generate_interpolation_knots(&self, params: &[f64], degree: usize, closed: bool) -> Vec<f64> {
        let n = params.len();
        let p = degree;

        if closed {
            // Periodic knot vector for closed curves
            self.generate_periodic_knots(n, p)
        } else {
            // Clamped knot vector for open curves
            let mut knots = Vec::with_capacity(n + p + 1);

            // p+1 zeros at start
            for _ in 0..=p {
                knots.push(0.0);
            }

            // Interior knots using averaging
            for j in 1..(n - p) {
                let mut sum = 0.0;
                for i in j..(j + p) {
                    sum += params[i];
                }
                knots.push(sum / p as f64);
            }

            // p+1 ones at end
            for _ in 0..=p {
                knots.push(1.0);
            }

            knots
        }
    }

    /// Generate periodic knot vector for closed curves
    fn generate_periodic_knots(&self, n: usize, degree: usize) -> Vec<f64> {
        let total_knots = n + degree + 1;
        let mut knots = Vec::with_capacity(total_knots);

        for i in 0..total_knots {
            knots.push(i as f64 / (total_knots - 1) as f64);
        }

        knots
    }

    /// Solve the linear system for interpolating B-spline control points
    fn solve_interpolation_system(
        &self,
        points: &[Point2D],
        params: &[f64],
        knots: &[f64],
        degree: usize,
        _closed: bool,
    ) -> Result<Vec<Point2D>, FittingError> {
        let n = points.len();

        // Build coefficient matrix using B-spline basis functions
        let mut matrix = vec![vec![0.0; n]; n];
        
        for i in 0..n {
            let u = params[i];
            let basis = self.compute_basis_functions(u, knots, degree, n);
            for j in 0..n {
                matrix[i][j] = basis[j];
            }
        }

        // Solve for x and y coordinates separately
        let x_coords: Vec<f64> = points.iter().map(|p| p.x).collect();
        let y_coords: Vec<f64> = points.iter().map(|p| p.y).collect();

        let control_x = self.solve_linear_system(&matrix, &x_coords)?;
        let control_y = self.solve_linear_system(&matrix, &y_coords)?;

        // Combine into control points
        let control_points: Vec<Point2D> = control_x
            .iter()
            .zip(control_y.iter())
            .map(|(&x, &y)| Point2D::new(x, y))
            .collect();

        Ok(control_points)
    }

    /// Compute B-spline basis functions at parameter u
    fn compute_basis_functions(&self, u: f64, knots: &[f64], degree: usize, n: usize) -> Vec<f64> {
        let mut basis = vec![0.0; n];
        
        // Find knot span
        let span = self.find_span(u, knots, degree, n);
        
        // Compute non-zero basis functions using Cox-de Boor recursion
        let mut n_basis = vec![0.0; degree + 1];
        n_basis[0] = 1.0;

        for j in 1..=degree {
            let mut saved = 0.0;
            for r in 0..j {
                let left = u - knots[span + 1 - j + r];
                let right = knots[span + 1 + r] - u;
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

    /// Find the knot span containing parameter u
    fn find_span(&self, u: f64, knots: &[f64], degree: usize, n: usize) -> usize {
        // Handle boundary cases
        if u >= knots[n] {
            return n - 1;
        }
        if u <= knots[degree] {
            return degree;
        }

        // Binary search
        let mut low = degree;
        let mut high = n;
        let mut mid = (low + high) / 2;

        while u < knots[mid] || u >= knots[mid + 1] {
            if u < knots[mid] {
                high = mid;
            } else {
                low = mid;
            }
            mid = (low + high) / 2;
        }

        mid
    }

    /// Solve a linear system Ax = b using Gaussian elimination with partial pivoting
    fn solve_linear_system(&self, a: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, FittingError> {
        let n = b.len();
        
        // Create augmented matrix
        let mut aug: Vec<Vec<f64>> = a.iter()
            .zip(b.iter())
            .map(|(row, &bi)| {
                let mut new_row = row.clone();
                new_row.push(bi);
                new_row
            })
            .collect();

        // Forward elimination with partial pivoting
        for i in 0..n {
            // Find pivot
            let mut max_row = i;
            for k in (i + 1)..n {
                if aug[k][i].abs() > aug[max_row][i].abs() {
                    max_row = k;
                }
            }
            aug.swap(i, max_row);

            // Check for singular matrix
            if aug[i][i].abs() < 1e-10 {
                return Err(FittingError::SolveFailed);
            }

            // Eliminate column
            for k in (i + 1)..n {
                let factor = aug[k][i] / aug[i][i];
                for j in i..=n {
                    aug[k][j] -= factor * aug[i][j];
                }
            }
        }

        // Back substitution
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            x[i] = aug[i][n];
            for j in (i + 1)..n {
                x[i] -= aug[i][j] * x[j];
            }
            x[i] /= aug[i][i];
        }

        Ok(x)
    }

    /// Fit curve with a specific number of control points (for approximation)
    fn fit_with_control_point_count(
        &self,
        points: &[Point2D],
        params: &[f64],
        num_control_points: usize,
        degree: usize,
        closed: bool,
    ) -> Result<FittedCurve, FittingError> {
        // Generate knot vector for the specified number of control points
        let knots = self.generate_approximation_knots(num_control_points, degree, closed);

        // Build least-squares system
        let n = points.len();
        let m = num_control_points;

        // Build N matrix (n x m)
        let mut n_matrix = vec![vec![0.0; m]; n];
        for i in 0..n {
            let u = params[i];
            let basis = self.compute_basis_functions(u, &knots, degree, m);
            for j in 0..m {
                n_matrix[i][j] = basis[j];
            }
        }

        // Compute N^T * N (m x m)
        let mut ntn = vec![vec![0.0; m]; m];
        for i in 0..m {
            for j in 0..m {
                for k in 0..n {
                    ntn[i][j] += n_matrix[k][i] * n_matrix[k][j];
                }
            }
        }

        // Compute N^T * points
        let mut ntx = vec![0.0; m];
        let mut nty = vec![0.0; m];
        for i in 0..m {
            for k in 0..n {
                ntx[i] += n_matrix[k][i] * points[k].x;
                nty[i] += n_matrix[k][i] * points[k].y;
            }
        }

        // Solve for control points
        let control_x = self.solve_linear_system(&ntn, &ntx)?;
        let control_y = self.solve_linear_system(&ntn, &nty)?;

        let control_points: Vec<Point2D> = control_x
            .iter()
            .zip(control_y.iter())
            .map(|(&x, &y)| Point2D::new(x, y))
            .collect();

        // Compute maximum error
        let max_error = self.compute_max_error(points, &control_points, &knots, degree);

        Ok(FittedCurve {
            control_points,
            knots,
            weights: Vec::new(),
            degree: degree as u32,
            closed,
            max_error,
        })
    }

    /// Generate knot vector for approximation with specified control point count
    fn generate_approximation_knots(&self, num_control_points: usize, degree: usize, _closed: bool) -> Vec<f64> {
        let n = num_control_points;
        let p = degree;
        let num_knots = n + p + 1;

        let mut knots = Vec::with_capacity(num_knots);

        // Clamped knot vector
        for _ in 0..=p {
            knots.push(0.0);
        }

        let num_interior = num_knots - 2 * (p + 1);
        for i in 1..=num_interior {
            knots.push(i as f64 / (num_interior + 1) as f64);
        }

        for _ in 0..=p {
            knots.push(1.0);
        }

        knots
    }

    /// Compute maximum error between fitted curve and input points
    fn compute_max_error(
        &self,
        points: &[Point2D],
        control_points: &[Point2D],
        knots: &[f64],
        degree: usize,
    ) -> f64 {
        let n = control_points.len();
        let mut max_error: f64 = 0.0;

        for point in points {
            // Find closest point on curve (simplified: evaluate at corresponding parameter)
            // For a more accurate error, we'd need to find the actual closest point
            let u = self.find_closest_parameter(point, control_points, knots, degree, n);
            let curve_point = self.evaluate_curve(u, control_points, knots, degree);
            
            let dx = point.x - curve_point.x;
            let dy = point.y - curve_point.y;
            let error = (dx * dx + dy * dy).sqrt();
            
            max_error = max_error.max(error);
        }

        max_error
    }

    /// Find parameter value for closest point on curve (simplified)
    fn find_closest_parameter(
        &self,
        point: &Point2D,
        control_points: &[Point2D],
        knots: &[f64],
        degree: usize,
        _n: usize,
    ) -> f64 {
        // Simple approach: sample curve and find closest
        let num_samples = 100;
        let mut best_u = 0.0;
        let mut best_dist = f64::MAX;

        for i in 0..=num_samples {
            let u = i as f64 / num_samples as f64;
            let curve_point = self.evaluate_curve(u, control_points, knots, degree);
            
            let dx = point.x - curve_point.x;
            let dy = point.y - curve_point.y;
            let dist = dx * dx + dy * dy;
            
            if dist < best_dist {
                best_dist = dist;
                best_u = u;
            }
        }

        best_u
    }

    /// Evaluate B-spline curve at parameter u
    fn evaluate_curve(
        &self,
        u: f64,
        control_points: &[Point2D],
        knots: &[f64],
        degree: usize,
    ) -> Point2D {
        let n = control_points.len();
        let basis = self.compute_basis_functions(u, knots, degree, n);

        let mut x = 0.0;
        let mut y = 0.0;
        for i in 0..n {
            x += basis[i] * control_points[i].x;
            y += basis[i] * control_points[i].y;
        }

        Point2D::new(x, y)
    }
}

impl Default for CurveFitter {
    fn default() -> Self {
        Self::new()
    }
}
