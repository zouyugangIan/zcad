# Implementation Plan

## Phase 0: Data Structure Updates (Prerequisites)

- [x] 0. Update Entity::Spline to support NURBS weights


  - [x] 0.1 Add `weights: Vec<f64>` field to `Entity::Spline` in `hycad-core-types/src/geometry.rs`


    - Add weights field after knots field
    - Default to empty Vec (non-rational B-spline when empty)
    - _Requirements: 1.1, 1.6_
  - [x] 0.2 Update all Spline pattern matches across codebase


    - Update `hycad-parser/src/dxf_parser.rs` to parse weights from DXF
    - Update `hycad-parser/src/dxf_exporter.rs` to export weights
    - Update `hycad-commands/src/*.rs` pattern matches
    - Update `hycad-core/src/*.rs` pattern matches
    - _Requirements: 1.1_

  - [x] 0.3 Update HatchEdge::Spline to include weights

    - Ensure consistency with Entity::Spline
    - _Requirements: 1.1_

## Phase 1: NURBS Geometry Kernel

- [x] 1. Implement NURBS Evaluator Core


  - [x] 1.1 Create `nurbs_evaluator.rs` module with `NurbsEvaluator` struct


    - Define struct with control_points, knots, weights, degree fields
    - Implement `from_spline()` constructor with validation
    - Add `find_span()` method for knot span lookup
    - Use `glam::DVec4` for homogeneous coordinates (easy weight handling)
    - _Requirements: 1.1, 1.2_
  - [x] 1.2 Implement De Boor's algorithm for point evaluation

    - Implement `basis_functions()` method
    - Implement `evaluate(u)` method using De Boor recursion
    - Handle rational B-splines with weights
    - _Requirements: 1.2, 1.4, 1.6_
  - [x] 1.3 Write property test for De Boor algorithm correctness


    - **Property 2: De Boor Algorithm Correctness**
    - **Validates: Requirements 1.2**
  - [x] 1.4 Implement derivative calculations

    - Implement `evaluate_derivative(u)` for first derivative
    - Implement `evaluate_second_derivative(u)` for second derivative
    - Implement `curvature(u)` method
    - _Requirements: 1.5_

  - [x] 1.5 Write property test for derivative accuracy


    - **Property 4: NURBS Derivative Accuracy**

    - **Validates: Requirements 1.5**
  - [x] 1.6 Write property test for rational B-spline circle




    - **Property 5: Rational B-Spline Circle Test**
    - **Validates: Requirements 1.6**



- [x] 2. Implement Adaptive Tessellation


  - [x] 2.1 Create `AdaptiveTessellator` struct



    - Define tolerance and max_depth parameters
    - Implement recursive subdivision algorithm
    - _Requirements: 1.3_

  - [x] 2.2 Integrate with `GeometryKernel::adaptive_subdivide_curve`


    - Add match arm for `Entity::Spline`


    - Connect to NurbsEvaluator

    - _Requirements: 1.3_
  - [x] 2.3 Write property test for tessellation error bound


    - **Property 3: Adaptive Tessellation Error Bound**
    - **Validates: Requirements 1.3**

- [x] 3. NURBS Serialization
  - [x] 3.1 Update DXF parser for complete NURBS data


    - Ensure weights are parsed from DXF SPLINE entity
    - Validate knot vector format
    - _Requirements: 1.1_
  - [x] 3.2 Update DXF exporter for NURBS data


    - Export all NURBS parameters correctly
    - _Requirements: 1.7_

  - [x] 3.3 Write property test for NURBS round-trip

    - **Property 1: NURBS Round-Trip Consistency**
    - **Validates: Requirements 1.1, 1.7**

- [x] 4. Checkpoint - NURBS Phase

  - Ensure all tests pass, ask the user if questions arise.

## Phase 2: High-Quality Line Rendering

- [x] 5. Add Lyon Dependency and Core Module


  - [x] 5.1 Add `lyon` dependency to `hycad-core/Cargo.toml`


    - Add `lyon = "1.0"` to dependencies
    - _Requirements: 2.5_
  - [x] 5.2 Create `lyon_tessellator.rs` module


    - Define `RenderQuality`, `CapStyle`, `JoinStyle` enums
    - Create `LyonTessellator` struct
    - _Requirements: 2.5, 2.6_

- [x] 6. Implement Path Tessellation
  - [x] 6.1 Implement `tessellate_path()` for polylines

    - Convert points to Lyon path
    - Apply stroke options (width, cap, join)
    - Generate triangle mesh
    - _Requirements: 2.1, 2.3, 2.4_

  - [x] 6.2 Implement `tessellate_arc()` for arcs and circles


    - Build arc path using Lyon
    - Apply stroke tessellation
    - _Requirements: 2.7_
  - [x] 6.3 Write property test for line width accuracy


    - **Property 6: Line Tessellation Width Accuracy**
    - **Validates: Requirements 2.1**
  - [x] 6.4 Write property test for endpoint geometry

    - **Property 8: Line Endpoint Geometry**
    - **Validates: Requirements 2.3, 2.4**

- [x] 7. Implement Dash Pattern Support
  - [x] 7.1 Implement `apply_dash_pattern()` method

    - Walk along path and split at dash boundaries
    - Handle pattern wrapping at path end
    - _Requirements: 2.2_
  - [x] 7.2 Generate UV coordinates for shader-based dashing



    - Calculate path distance for each vertex
    - Store in UV coordinates
    - _Requirements: 4.5_

  - [x] 7.3 Write property test for dash pattern distribution


    - **Property 7: Dash Pattern Distribution**
    - **Validates: Requirements 2.2**

- [x] 8. Implement Tessellation Cache
  - [x] 8.1 Create `TessellationCache` struct


    - HashMap for cached meshes by entity ID
    - Dirty tracking for invalidation
    - _Requirements: 4.3_

  - [x] 8.2 Implement `get_or_tessellate()` method
    - Check cache first, tessellate if missing
    - Update cache on tessellation
    - _Requirements: 4.3, 4.4_
  - [x] 8.3 Write property test for cache efficiency



    - **Property 14: Tessellation Cache Efficiency**
    - **Validates: Requirements 4.3, 4.4**

- [x] 9. Integrate with Renderer


  - [x] 9.1 Add `RenderQuality` mode to `CadRenderer`


    - Add mode field and setter
    - _Requirements: 4.1, 4.2_
  - [x] 9.2 Update render pipeline for TriangleList topology


    - Create separate pipeline for tessellated lines
    - Switch based on render quality mode
    - _Requirements: 4.1, 4.2_

  - [x] 9.3 Implement cosmetic lineweight handling

    - Calculate screen-space width based on zoom
    - Re-tessellate when zoom changes significantly
    - _Requirements: 2.8_
  - [x] 9.4 Write property test for mode switching performance


    - **Property 15: Render Mode Switching Performance**
    - **Validates: Requirements 4.6**

- [x] 10. Checkpoint - Line Rendering Phase


  - Ensure all tests pass, ask the user if questions arise.

## Phase 3: Boolean Operations

- [x] 11. Add cavalier_contours Dependency


  - [x] 11.1 Add `cavalier_contours` to `hycad-commands/Cargo.toml`


    - Add dependency with appropriate version
    - _Requirements: 3.1_


- [x] 12. Implement Boolean Operations Module

  - [x] 12.1 Create `boolean_operations.rs` module

    - Define `BooleanOp` enum
    - Create `BooleanOperations` struct
    - _Requirements: 3.4, 3.5, 3.6_

  - [x] 12.2 Implement polyline conversion functions
    - `to_contour()` - Entity to cavalier_contours Polyline
    - `from_contour()` - cavalier_contours Polyline to Entity

    - _Requirements: 3.1_
  - [x] 12.3 Implement `boolean_op()` method
    - Union, Difference, Intersection operations
    - Handle multiple result polylines
    - _Requirements: 3.4, 3.5, 3.6_
  - [x] 12.4 Write property test for boolean union area


    - **Property 11: Boolean Union Area Conservation**
    - **Validates: Requirements 3.4**

  - [x] 12.5 Write property test for boolean difference area
    - **Property 12: Boolean Difference Area Conservation**
    - **Validates: Requirements 3.5**

  - [x] 12.6 Write property test for boolean intersection containment
    - **Property 13: Boolean Intersection Containment**
    - **Validates: Requirements 3.6**

- [x] 13. Implement Offset Command

  - [x] 13.1 Implement `offset()` function


    - Use cavalier_contours parallel_offset
    - Handle self-intersection cleanup
    - _Requirements: 3.1, 3.2, 3.7_

  - [x] 13.2 Create `OffsetCommand` struct

    - Implement Command trait (execute/undo)
    - Store source and result entity IDs
    - _Requirements: 3.1, 3.2_

  - [x] 13.3 Write property test for offset distance consistency
    - **Property 9: Offset Distance Consistency**
    - **Validates: Requirements 3.1**

  - [x] 13.4 Write property test for offset self-intersection cleanup

    - **Property 10: Offset Self-Intersection Cleanup**
    - **Validates: Requirements 3.2, 3.7**

- [x] 14. Implement Trim Command
  - [x] 14.1 Implement intersection finding
    - Find intersection points between two entities
    - _Requirements: 3.3_
  - [x] 14.2 Create `TrimCommand` struct
    - Implement Command trait (execute/undo)
    - Store original entity for undo
    - _Requirements: 3.3_

- [x] 15. Implement Hatch Boundary Analysis
  - [x] 15.1 Implement island detection using Boolean Difference
    - Find holes within hatch boundaries
    - Use cavalier_contours for boundary analysis
    - _Requirements: 3.5_
  - [x] 15.2 Integrate with existing hatch renderer
    - Update `hycad-core/src/hatch_renderer.rs`
    - Handle nested boundaries correctly
    - _Requirements: 3.5_

- [x] 16. Checkpoint - Boolean Operations Phase
  - Ensure all tests pass, ask the user if questions arise.

## Phase 4: Dynamic Spatial Index Enhancement

- [x] 17. Abstract SpatialIndex Trait

  - [x] 17.1 Define `SpatialIndexTrait` in `hycad-core/src/spatial_index.rs`
    - Define trait with query_bounds, insert, update, remove methods
    - Add query_view_bounds method for view culling
    - Allow swapping implementations (R-Tree, BVH, Quadtree)
    - _Requirements: 5.1, 9.1_
  - [x] 17.2 Refactor existing RTree implementation to implement trait
    - Wrap rstar::RTree with trait implementation
    - Maintain backward compatibility
    - _Requirements: 5.1, 9.1_


  - [x] 17.3 Implement incremental update for entity movement
    - Remove and re-insert for R-Tree (O(log N) amortized)
    - Track dirty entities for batch updates
    - _Requirements: 5.2, 9.2_
  - [x] 17.4 Write property test for incremental update correctness
    - **Property 19: Spatial Index Incremental Update Correctness**
    - **Validates: Requirements 9.2**
  - [x] 17.5 Write property test for query completeness

    - **Property 20: Spatial Index Query Completeness**
    - **Validates: Requirements 9.1**

- [x] 18. Implement View Frustum Culling Enhancement


  - [x] 18.1 Add frustum query to spatial index trait

    - Query only entities within camera view + buffer zone
    - Reduce draw calls for large drawings
    - _Requirements: 5.3, 9.4_
  - [x] 18.2 Connect ViewMatrix updates to culling pipeline


    - Integrate with `CadRenderer::render()` method
    - Cache culling results between frames when view unchanged
    - _Requirements: 5.3, 9.4_

- [x] 19. Checkpoint - Spatial Index Phase


  - Ensure all tests pass, ask the user if questions arise.

## Phase 5: GPU Instancing Optimization (已部分实现)

注意: GPU实例化基础设施已在 `vertex.rs` 中实现 (LineInstance, CircleInstance等)。
本阶段聚焦于进一步优化和完善。

- [x] 20. Enhance GPU Instancing for Similar Entities


  - [x] 20.1 Optimize instance buffer management

    - Group similar entities (same type, same style) more efficiently
    - Implement instance buffer pooling for reduced allocations
    - _Requirements: 6.1_
  - [x] 20.2 Add instance culling in compute shader

    - Cull invisible instances before draw call
    - Reduce GPU workload for large drawings
    - _Requirements: 6.2_
  - [x] 20.3 Implement indirect draw for variable instance counts

    - Use wgpu indirect draw buffers
    - Avoid CPU-GPU synchronization for instance counts
    - _Requirements: 6.2_

- [x] 21. Checkpoint - GPU Instancing Phase


  - Ensure all tests pass, ask the user if questions arise.

## Phase 6: Curve Fitting (曲线拟合)

- [x] 22. Implement Curve Fitting Module


  - [x] 22.1 Create `curve_fitting.rs` module


    - Define `CurveFitter` struct with tolerance and degree parameters
    - Implement chord-length parameterization
    - _Requirements: 7.1, 7.2_
  - [x] 22.2 Implement interpolating curve fit

    - Solve linear system for control points
    - Generate appropriate knot vector
    - _Requirements: 7.1_
  - [x] 22.3 Write property test for interpolation accuracy


    - **Property 16: Curve Fitting Interpolation Accuracy**
    - **Validates: Requirements 7.1**
  - [x] 22.4 Implement approximating curve fit

    - Use least-squares fitting with tolerance check
    - Iteratively refine control point count
    - _Requirements: 7.3_
  - [x] 22.5 Write property test for approximation tolerance

    - **Property 17: Curve Fitting Approximation Tolerance**
    - **Validates: Requirements 7.3**
  - [x] 22.6 Implement closed curve fitting

    - Handle periodic B-spline generation
    - Ensure C2 continuity at closure
    - _Requirements: 7.4_
  - [x] 22.7 Write property test for closed curve continuity

    - **Property 18: Closed Curve Continuity**
    - **Validates: Requirements 7.4**

- [x] 23. Checkpoint - Curve Fitting Phase


  - Ensure all tests pass, ask the user if questions arise.

## Phase 7: NURBS Surface Support (3D Extension Preview)

- [x] 24. Implement NURBS Surface Data Structures


  - [x] 24.1 Create `nurbs_surface.rs` module


    - Define `NurbsSurface` struct with control point grid
    - Define `TrimmedSurface` struct for trimmed surfaces
    - _Requirements: 8.1_
  - [x] 24.2 Implement surface point evaluation

    - Use tensor product B-spline evaluation
    - Handle rational surfaces with weights
    - _Requirements: 8.2_
  - [x] 24.3 Implement surface normal calculation

    - Compute partial derivatives
    - Calculate normal via cross product
    - _Requirements: 8.3_

- [x] 25. Final Checkpoint - All Phases Complete



  - Ensure all tests pass, ask the user if questions arise.

