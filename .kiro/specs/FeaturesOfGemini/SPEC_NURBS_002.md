# Feature Specification: NURBS & Spline Support

## 1. Overview

This feature brings **Non-Uniform Rational B-Splines (NURBS)** support to the `zcad` geometry kernel. This is a requirement for Level 2 DXF compliance (Spline entities) and advanced modeling capabilities.

## 2. Mathematical Foundation

A NURBS curve $C(u)$ is defined by:
*   $P_i$: Control points (3D/2D).
*   $w_i$: Weights for each control point.
*   $N_{i,p}(u)$: B-spline basis functions of degree $p$.
*   $U$: Knot vector.

$$ C(u) = \frac{\sum_{i=0}^{n} N_{i,p}(u) w_i P_i}{\sum_{i=0}^{n} N_{i,p}(u) w_i} $$

## 3. System Architecture

### 3.1 Data Structures (`hycad-core-types`)
The `Entity::Spline` enum variant already exists but needs validation against standard NURBS definitions.

```rust
// Existing
Spline {
    control_points: Vec<Point2D>, // Need to verify if these are weighted?
    degree: i32,
    knots: Vec<f64>,
    // ...
}
```

*Correction:* We might need a separate field for `weights`. Standard DXF splines can be rational (weighted) or non-rational. If `weights` are missing, default to 1.0.

### 3.2 Kernel Implementation (`hycad-core`)

#### New Module: `src/geometry_kernel/nurbs.rs`
We will implement a struct `NurbsEvaluator` or extensions to `GeometryKernel`.

**Key Methods:**
1.  `basis_functions(span_index, u, p, knots) -> [f64]`
    *   Computes non-zero basis functions.
2.  `evaluate_point(u) -> Point2D`
    *   Core evaluation logic using De Boor.
3.  `evaluate_derivatives(u, num_derivs) -> Vec<Vec2>`
    *   Returns point, 1st derivative (tangent), 2nd derivative (curvature).

### 3.3 Adaptive Tessellation
Unlike lines, Splines are continuous. We cannot render "infinite" points. We must discretize them into a `LineStrip`.

**Algorithm:**
1.  **Recursive Subdivision:**
    *   Evaluate points at $u_{start}$, $u_{mid}$, $u_{end}$.
    *   Check "flatness": distance from $P_{mid}$ to the chord $P_{start}-P_{end}$.
    *   If distance > `tolerance / view_scale`: Recurse.
    *   Else: Add segment.

**Note:** `view_scale` is crucial. When zoomed out, a circle looks like a hexagon (acceptable). When zoomed in, it needs 100 segments.

## 4. Integration Tasks

### Task 1: Math Kernel
*   **File:** `hycad-core/src/geometry_kernel.rs` (or new submodule)
*   **Goal:** Implement the `evaluate` function using `glam::DVec4` (homogeneous coordinates for easy weight handling).

### Task 2: Spline Rendering
*   **File:** `hycad-core/src/geometry_kernel.rs` -> `adaptive_subdivide_curve`
*   **Logic:** Add the match arm for `Entity::Spline`. Call the tessellator.

### Task 3: DXF Import Validation
*   **File:** `hycad-parser/src/lib.rs`
*   **Goal:** Ensure `dxf` crate's Spline output (knots, weights, degree) maps 1:1 to our internal structure.
    *   *Watch out:* DXF knots often have multiplicity at ends. Ensure our evaluator handles standard "clamped" knot vectors.

## 5. Future Extensions (Post-MVP)
*   **NURBS Surface:** For 3D modeling features.
*   **Trimmed Surfaces:** Boolean operations on surfaces.
*   **Curve Fitting:** Convert a set of points (e.g., freehand sketch) into a Spline.
