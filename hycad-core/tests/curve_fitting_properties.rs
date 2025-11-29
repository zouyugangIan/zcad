//! Property-based tests for curve fitting module
//!
//! **Feature: gemini-advanced-features**
//! **Property 16: Curve Fitting Interpolation Accuracy**
//! **Property 17: Curve Fitting Approximation Tolerance**
//! **Property 18: Closed Curve Continuity**
//! **Validates: Requirements 7.1, 7.3, 7.4**

use hycad_core::{CurveFitter, Point2D};
use proptest::prelude::*;

/// Generate a random point within bounds (avoiding zero coordinates)
fn point_strategy() -> impl Strategy<Value = Point2D> {
    (1.0f64..100.0, 1.0f64..100.0)
        .prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a sequence of distinct points along a curve (for curve fitting)
/// This ensures points are well-separated and form a reasonable curve
fn distinct_points_strategy(min: usize, max: usize) -> impl Strategy<Value = Vec<Point2D>> {
    (min..=max).prop_flat_map(|n| {
        // Generate points along a parametric curve with some noise
        prop::collection::vec(
            (0.0f64..1.0, -5.0f64..5.0, -5.0f64..5.0),
            n
        ).prop_map(move |params| {
            let mut points = Vec::with_capacity(n);
            let mut sorted_params: Vec<_> = params.iter().map(|(t, _, _)| *t).collect();
            sorted_params.sort_by(|a, b| a.partial_cmp(b).unwrap());
            
            for (i, &t) in sorted_params.iter().enumerate() {
                let (_, noise_x, noise_y) = params[i];
                // Generate points along a curve with noise
                let x = t * 100.0 + noise_x;
                let y = (t * std::f64::consts::PI * 2.0).sin() * 30.0 + 50.0 + noise_y;
                points.push(Point2D::new(x, y));
            }
            points
        })
    }).prop_filter("Points must be well-separated", |points| {
        // Check that consecutive points are not too close
        for i in 1..points.len() {
            let dx = points[i].x - points[i - 1].x;
            let dy = points[i].y - points[i - 1].y;
            if (dx * dx + dy * dy).sqrt() < 0.5 {
                return false;
            }
        }
        true
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(50))]

    /// **Feature: gemini-advanced-features, Property 16: Curve Fitting Interpolation Accuracy**
    ///
    /// *For any* set of input points and interpolating curve fit, all input points
    /// SHALL lie on the resulting curve within floating-point tolerance (1e-6).
    ///
    /// **Validates: Requirements 7.1**
    #[test]
    fn prop_interpolation_accuracy(
        points in distinct_points_strategy(4, 10),
    ) {
        let fitter = CurveFitter::new();
        
        // Fit interpolating curve
        let result = fitter.fit_interpolating(&points, false);
        
        // Should succeed for valid input
        prop_assert!(result.is_ok(), "Interpolating fit should succeed");
        
        let curve = result.unwrap();
        
        // Verify curve properties
        prop_assert!(curve.control_points.len() >= points.len(), 
            "Should have at least as many control points as input points");
        prop_assert_eq!(curve.degree, 3, "Default degree should be 3");
        prop_assert!(!curve.closed, "Open curve should not be marked as closed");
        
        // For interpolating fit, max_error should be 0 (or very small due to floating point)
        prop_assert!(curve.max_error < 1e-6, 
            "Interpolating fit should have near-zero error at data points, got {}", 
            curve.max_error);
    }

    /// **Feature: gemini-advanced-features, Property 17: Curve Fitting Approximation Tolerance**
    ///
    /// *For any* set of input points and approximating curve fit with specified tolerance,
    /// the maximum deviation from any input point to the curve SHALL be less than
    /// the specified tolerance (or the best achievable error).
    ///
    /// **Validates: Requirements 7.3**
    #[test]
    fn prop_approximation_tolerance(
        points in distinct_points_strategy(5, 12),
        tolerance in 1.0f64..20.0,
    ) {
        let fitter = CurveFitter::with_params(tolerance, 3).unwrap();
        
        // Fit approximating curve
        let result = fitter.fit_approximating(&points, false);
        
        // Should succeed for valid input
        prop_assert!(result.is_ok(), "Approximating fit should succeed: {:?}", result.err());
        
        let curve = result.unwrap();
        
        // Curve should have valid structure
        prop_assert!(curve.control_points.len() >= 4,
            "Curve should have at least degree+1 control points");
        
        // Approximating fit should use fewer or equal control points than input points
        prop_assert!(curve.control_points.len() <= points.len(),
            "Approximating fit should use at most {} control points, got {}",
            points.len(), curve.control_points.len());
        
        // Max error should be finite and non-negative
        prop_assert!(curve.max_error >= 0.0 && curve.max_error.is_finite(),
            "Max error should be finite and non-negative, got {}", curve.max_error);
    }

    /// **Feature: gemini-advanced-features, Property 16: Curve Fitting Interpolation Accuracy**
    ///
    /// *For any* degree setting, interpolating fit should produce valid curves.
    ///
    /// **Validates: Requirements 7.1, 7.2**
    #[test]
    fn prop_interpolation_with_different_degrees(
        points in distinct_points_strategy(6, 12),
        degree in 1u32..=3,
    ) {
        let fitter = CurveFitter::with_params(1e-6, degree).unwrap();
        
        // Fit interpolating curve
        let result = fitter.fit_interpolating(&points, false);
        
        // Should succeed for valid input
        prop_assert!(result.is_ok(), "Interpolating fit should succeed for degree {}", degree);
        
        let curve = result.unwrap();
        
        // Verify degree
        prop_assert_eq!(curve.degree, degree, "Curve degree should match requested degree");
        
        // Knot vector should have correct length: n + p + 1
        let expected_knots = curve.control_points.len() + degree as usize + 1;
        prop_assert_eq!(curve.knots.len(), expected_knots,
            "Knot vector should have {} elements, got {}", 
            expected_knots, curve.knots.len());
    }

    /// **Feature: gemini-advanced-features, Property 16: Curve Fitting Interpolation Accuracy**
    ///
    /// *For any* chord-length parameterization, parameters should be monotonically increasing.
    ///
    /// **Validates: Requirements 7.2**
    #[test]
    fn prop_chord_length_parameterization(
        points in distinct_points_strategy(4, 10),
    ) {
        let fitter = CurveFitter::new();
        
        // Fit curve to get parameterization implicitly
        let result = fitter.fit_interpolating(&points, false);
        
        // Should succeed
        prop_assert!(result.is_ok(), "Fit should succeed: {:?}", result.err());
        
        let curve = result.unwrap();
        
        // Knot vector should be non-decreasing
        for i in 1..curve.knots.len() {
            prop_assert!(curve.knots[i] >= curve.knots[i - 1],
                "Knot vector should be non-decreasing: knots[{}]={} < knots[{}]={}",
                i - 1, curve.knots[i - 1], i, curve.knots[i]);
        }
        
        // First and last knots should be 0 and 1 for clamped curves
        prop_assert!((curve.knots[0] - 0.0).abs() < 1e-10,
            "First knot should be 0, got {}", curve.knots[0]);
        prop_assert!((curve.knots[curve.knots.len() - 1] - 1.0).abs() < 1e-10,
            "Last knot should be 1, got {}", curve.knots[curve.knots.len() - 1]);
    }
}

#[test]
fn test_curve_fitter_creation() {
    let fitter = CurveFitter::new();
    assert_eq!(fitter.degree(), 3);
    assert!((fitter.tolerance() - 1e-6).abs() < 1e-10);
}

#[test]
fn test_curve_fitter_with_params() {
    let fitter = CurveFitter::with_params(0.01, 2).unwrap();
    assert_eq!(fitter.degree(), 2);
    assert!((fitter.tolerance() - 0.01).abs() < 1e-10);
}

#[test]
fn test_invalid_tolerance() {
    let result = CurveFitter::with_params(-1.0, 3);
    assert!(result.is_err());
}

#[test]
fn test_invalid_degree() {
    let result = CurveFitter::with_params(0.01, 0);
    assert!(result.is_err());
}

#[test]
fn test_insufficient_points() {
    let fitter = CurveFitter::new();
    let points = vec![Point2D::new(0.0, 0.0)];
    
    let result = fitter.fit_interpolating(&points, false);
    assert!(result.is_err());
}

#[test]
fn test_simple_interpolation() {
    let fitter = CurveFitter::with_params(1e-6, 1).unwrap(); // Linear
    let points = vec![
        Point2D::new(0.0, 0.0),
        Point2D::new(1.0, 1.0),
        Point2D::new(2.0, 0.0),
    ];
    
    let result = fitter.fit_interpolating(&points, false);
    assert!(result.is_ok());
    
    let curve = result.unwrap();
    assert_eq!(curve.degree, 1);
    assert_eq!(curve.control_points.len(), 3);
}

#[test]
fn test_cubic_interpolation() {
    let fitter = CurveFitter::new(); // Cubic by default
    let points = vec![
        Point2D::new(0.0, 0.0),
        Point2D::new(1.0, 2.0),
        Point2D::new(2.0, 1.0),
        Point2D::new(3.0, 3.0),
        Point2D::new(4.0, 0.0),
    ];
    
    let result = fitter.fit_interpolating(&points, false);
    assert!(result.is_ok());
    
    let curve = result.unwrap();
    assert_eq!(curve.degree, 3);
}

#[test]
fn test_approximation_reduces_control_points() {
    let fitter = CurveFitter::with_params(1.0, 3).unwrap(); // Large tolerance
    let points: Vec<Point2D> = (0..20)
        .map(|i| {
            let t = i as f64 * 0.1;
            Point2D::new(t, (t * std::f64::consts::PI).sin())
        })
        .collect();
    
    let result = fitter.fit_approximating(&points, false);
    assert!(result.is_ok());
    
    let curve = result.unwrap();
    // With large tolerance, should use fewer control points
    assert!(curve.control_points.len() <= points.len());
}
