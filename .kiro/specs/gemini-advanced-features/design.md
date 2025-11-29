# Design Document: Gemini Advanced Features

## Overview

本设计文档描述了基于 Gemini 3 Pro 建议的三个核心功能增强：
1. **NURBS 几何内核** - 完整的 B 样条曲线评估和自适应细分
2. **高质量线条渲染** - 基于 Lyon 的线宽、线型、端点样式支持
3. **几何布尔运算** - 基于 cavalier_contours 的偏移和布尔操作

这些功能将使 Hy-CAD 达到 AutoCAD 2022 级别的渲染质量和编辑能力。

## Architecture

```mermaid
graph TD
    subgraph "Data Layer (hycad-core-types)"
        Entity[Entity Enum]
        Spline[Entity::Spline]
        LineStyle[LineStyle]
    end

    subgraph "Geometry Kernel (hycad-core)"
        NurbsEval[NurbsEvaluator]
        AdaptiveTess[AdaptiveTessellator]
        GeomKernel[GeometryKernel]
        
        NurbsEval --> AdaptiveTess
        GeomKernel --> NurbsEval
    end

    subgraph "Line Rendering (hycad-core)"
        LyonTess[LyonTessellator]
        TessCache[TessellationCache]
        RenderMode[RenderQuality]
        
        LyonTess --> TessCache
        RenderMode --> LyonTess
    end

    subgraph "Boolean Operations (hycad-commands)"
        BooleanOps[BooleanOperations]
        OffsetCmd[OffsetCommand]
        TrimCmd[TrimCommand]
        
        BooleanOps --> OffsetCmd
        BooleanOps --> TrimCmd
    end

    subgraph "Render Pipeline (hycad-core)"
        BatchMgr[BatchManager]
        Renderer[CadRenderer]
        
        TessCache --> BatchMgr
        BatchMgr --> Renderer
    end

    Entity --> GeomKernel
    Spline --> NurbsEval
    LineStyle --> LyonTess
    Entity --> BooleanOps
```

## Components and Interfaces

### 1. NURBS Evaluator Module

**Location:** `hycad-core/src/nurbs_evaluator.rs`

```rust
/// NURBS curve evaluator using De Boor's algorithm
pub struct NurbsEvaluator {
    /// Control points (f64 precision)
    control_points: Vec<Point2D>,
    /// Knot vector
    knots: Vec<f64>,
    /// Weights for rational B-splines (None for non-rational)
    weights: Option<Vec<f64>>,
    /// Curve degree
    degree: usize,
}

impl NurbsEvaluator {
    /// Create a new NURBS evaluator from spline data
    pub fn from_spline(spline: &Entity) -> Result<Self, NurbsError>;
    
    /// Evaluate point at parameter u using De Boor's algorithm
    pub fn evaluate(&self, u: f64) -> Point2D;
    
    /// Evaluate first derivative (tangent) at parameter u
    pub fn evaluate_derivative(&self, u: f64) -> Vec2D;
    
    /// Evaluate second derivative (curvature direction) at parameter u
    pub fn evaluate_second_derivative(&self, u: f64) -> Vec2D;
    
    /// Calculate curvature at parameter u
    pub fn curvature(&self, u: f64) -> f64;
    
    /// Find the knot span containing parameter u
    fn find_span(&self, u: f64) -> usize;
    
    /// Compute basis functions at parameter u
    fn basis_functions(&self, span: usize, u: f64) -> Vec<f64>;
}

/// Adaptive tessellation for NURBS curves
pub struct AdaptiveTessellator {
    /// Maximum screen-space error tolerance (pixels)
    tolerance: f64,
    /// Maximum recursion depth
    max_depth: u32,
}

impl AdaptiveTessellator {
    /// Tessellate a NURBS curve adaptively based on view scale
    pub fn tessellate(&self, evaluator: &NurbsEvaluator, view_scale: f64) -> Vec<Point2D>;
}
```

### 2. Lyon Line Tessellator Module

**Location:** `hycad-core/src/lyon_tessellator.rs`

```rust
use lyon::tessellation::{StrokeOptions, LineCap, LineJoin};

/// Render quality mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderQuality {
    /// Fast mode using LineList (1px lines)
    Draft,
    /// High quality mode using tessellated triangles
    High,
}

/// Line cap style
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapStyle {
    Butt,
    Square,
    Round,
}

/// Line join style
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinStyle {
    Miter,
    Bevel,
    Round,
}

/// Lyon-based line tessellator for high-quality rendering
pub struct LyonTessellator {
    /// Current render quality mode
    quality: RenderQuality,
    /// Default line cap style
    default_cap: CapStyle,
    /// Default line join style
    default_join: JoinStyle,
}

impl LyonTessellator {
    /// Tessellate a path into triangle mesh
    pub fn tessellate_path(
        &self,
        points: &[Point2D],
        closed: bool,
        lineweight: f64,
        linetype: &Linetype,
    ) -> TessellatedMesh;
    
    /// Tessellate an arc into triangle mesh
    pub fn tessellate_arc(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        lineweight: f64,
    ) -> TessellatedMesh;
    
    /// Generate dash pattern along path
    pub fn apply_dash_pattern(
        &self,
        path: &[Point2D],
        pattern: &[f64],
    ) -> Vec<Vec<Point2D>>;
}

/// Tessellation cache for static geometry
pub struct TessellationCache {
    /// Cached meshes by entity ID
    cache: HashMap<EntityId, CachedMesh>,
    /// Cache invalidation tracking
    dirty_entities: HashSet<EntityId>,
}

impl TessellationCache {
    /// Get or create tessellated mesh for entity
    pub fn get_or_tessellate(
        &mut self,
        entity: &Entity,
        tessellator: &LyonTessellator,
    ) -> &TessellatedMesh;
    
    /// Invalidate cache for modified entity
    pub fn invalidate(&mut self, entity_id: EntityId);
    
    /// Clear entire cache
    pub fn clear(&mut self);
}

/// Tessellated mesh output
pub struct TessellatedMesh {
    /// Vertex positions
    pub vertices: Vec<[f32; 2]>,
    /// Triangle indices
    pub indices: Vec<u32>,
    /// UV coordinates for dash patterns
    pub uvs: Option<Vec<[f32; 2]>>,
}
```

### 3. Boolean Operations Module

**Location:** `hycad-commands/src/boolean_operations.rs`

```rust
use cavalier_contours::polyline::Polyline;

/// Boolean operation types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    Union,
    Difference,
    Intersection,
}

/// Boolean operations on polylines
pub struct BooleanOperations;

impl BooleanOperations {
    /// Convert Entity::Polyline to cavalier_contours Polyline
    pub fn to_contour(entity: &Entity) -> Result<Polyline<f64>, BooleanError>;
    
    /// Convert cavalier_contours Polyline back to Entity::Polyline
    pub fn from_contour(contour: &Polyline<f64>, style: LineStyle, layer: String) -> Entity;
    
    /// Perform boolean operation on two polylines
    pub fn boolean_op(
        a: &Entity,
        b: &Entity,
        op: BooleanOp,
    ) -> Result<Vec<Entity>, BooleanError>;
    
    /// Offset a polyline by the specified distance
    pub fn offset(
        entity: &Entity,
        distance: f64,
    ) -> Result<Vec<Entity>, BooleanError>;
}

/// Offset command implementation
pub struct OffsetCommand {
    /// Source entity ID
    source_id: EntityId,
    /// Offset distance (positive = outward, negative = inward)
    distance: f64,
    /// Result entity IDs
    result_ids: Vec<EntityId>,
}

impl Command for OffsetCommand {
    fn execute(&mut self, state: &mut AppState) -> Result<(), CommandError>;
    fn undo(&mut self, state: &mut AppState) -> Result<(), CommandError>;
}

/// Trim command implementation
pub struct TrimCommand {
    /// Entity to trim
    target_id: EntityId,
    /// Cutting entity
    cutter_id: EntityId,
    /// Pick point to determine which side to keep
    pick_point: Point2D,
    /// Original entity (for undo)
    original: Option<Entity>,
}

impl Command for TrimCommand {
    fn execute(&mut self, state: &mut AppState) -> Result<(), CommandError>;
    fn undo(&mut self, state: &mut AppState) -> Result<(), CommandError>;
}
```

## Data Models

### NURBS Data Extension

```rust
/// Extended spline data for NURBS support
pub struct NurbsData {
    /// Control points in f64 precision
    pub control_points: Vec<Point2D>,
    /// Knot vector (must be non-decreasing)
    pub knots: Vec<f64>,
    /// Weights for rational B-splines (length = control_points.len())
    pub weights: Vec<f64>,
    /// Curve degree (typically 2-5)
    pub degree: u32,
    /// Whether the curve is closed (periodic)
    pub closed: bool,
}
```

### Tessellation Output

```rust
/// Output from line tessellation
pub struct LineTessellation {
    /// Triangle vertices (position + UV)
    pub vertices: Vec<LineVertex>,
    /// Triangle indices
    pub indices: Vec<u32>,
    /// Original path length (for dash pattern calculation)
    pub path_length: f64,
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LineVertex {
    /// Position in world coordinates
    pub position: [f32; 2],
    /// UV coordinate (u = distance along path, v = perpendicular offset)
    pub uv: [f32; 2],
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: NURBS Round-Trip Consistency
*For any* valid NURBS curve parameters (control points, knots, weights, degree), serializing to DXF format and parsing back SHALL produce identical parameters within floating-point tolerance.
**Validates: Requirements 1.1, 1.7**

### Property 2: De Boor Algorithm Correctness
*For any* NURBS curve and parameter u in [0, 1], the evaluated point SHALL lie on the mathematical curve defined by the NURBS equation, verified by checking that the point satisfies the basis function weighted sum.
**Validates: Requirements 1.2**

### Property 3: Adaptive Tessellation Error Bound
*For any* NURBS curve and view scale, all tessellated line segments SHALL have a maximum deviation from the true curve that is less than the specified screen-space tolerance.
**Validates: Requirements 1.3**

### Property 4: NURBS Derivative Accuracy
*For any* NURBS curve and parameter u, the computed first derivative SHALL match the numerical derivative (finite difference) within a tolerance of 1e-6.
**Validates: Requirements 1.5**

### Property 5: Rational B-Spline Circle Test
*For any* rational B-spline representing a circle (using standard 9-point construction with weights), all evaluated points SHALL lie on the circle within tolerance 1e-10.
**Validates: Requirements 1.6**

### Property 6: Line Tessellation Width Accuracy
*For any* line segment with specified lineweight, the tessellated triangle strip SHALL have a width equal to the lineweight within 1% tolerance.
**Validates: Requirements 2.1**

### Property 7: Dash Pattern Distribution
*For any* dashed line path, the dash and gap lengths SHALL match the specified pattern within 1% tolerance, and the pattern SHALL repeat correctly along the entire path length.
**Validates: Requirements 2.2**

### Property 8: Line Endpoint Geometry
*For any* line segment with specified cap and join styles, the tessellated geometry at endpoints and joints SHALL match the expected geometric shape (Butt/Square/Round for caps, Miter/Bevel/Round for joins).
**Validates: Requirements 2.3, 2.4**

### Property 9: Offset Distance Consistency
*For any* polyline and offset distance, all points on the resulting offset polyline SHALL be at the specified distance from the nearest point on the original polyline.
**Validates: Requirements 3.1**

### Property 10: Offset Self-Intersection Cleanup
*For any* closed polyline and offset distance, the resulting offset polyline SHALL have no self-intersections.
**Validates: Requirements 3.2, 3.7**

### Property 11: Boolean Union Area Conservation
*For any* two closed polylines A and B, the area of Union(A, B) SHALL equal Area(A) + Area(B) - Area(Intersection(A, B)).
**Validates: Requirements 3.4**

### Property 12: Boolean Difference Area Conservation
*For any* two closed polylines A and B, the area of Difference(A, B) SHALL equal Area(A) - Area(Intersection(A, B)).
**Validates: Requirements 3.5**

### Property 13: Boolean Intersection Containment
*For any* two closed polylines A and B, all points in Intersection(A, B) SHALL be inside both A and B.
**Validates: Requirements 3.6**

### Property 14: Tessellation Cache Efficiency
*For any* sequence of render frames with static geometry, the tessellation function SHALL be called at most once per entity (subsequent frames use cached results).
**Validates: Requirements 4.3, 4.4**

### Property 15: Render Mode Switching Performance
*For any* drawing with fewer than 10,000 entities, switching between Draft and High Quality render modes SHALL complete within 100ms.
**Validates: Requirements 4.6**

### Property 16: Curve Fitting Interpolation Accuracy
*For any* set of input points and interpolating curve fit, all input points SHALL lie on the resulting curve within floating-point tolerance (1e-10).
**Validates: Requirements 7.1**

### Property 17: Curve Fitting Approximation Tolerance
*For any* set of input points and approximating curve fit with specified tolerance, the maximum deviation from any input point to the curve SHALL be less than the specified tolerance.
**Validates: Requirements 7.3**

### Property 18: Closed Curve Continuity
*For any* closed curve fit, the curve SHALL have C2 continuity at the closure point, verified by checking that first and second derivatives match at u=0 and u=1.
**Validates: Requirements 7.4**

### Property 19: Spatial Index Incremental Update Correctness
*For any* entity update operation, querying the spatial index after update SHALL return the entity if and only if its new bounds intersect the query bounds.
**Validates: Requirements 9.2**

### Property 20: Spatial Index Query Completeness
*For any* query bounds, the spatial index SHALL return all entities whose bounds intersect the query bounds, with no false negatives.
**Validates: Requirements 9.1**

## Error Handling

### NURBS Errors
```rust
#[derive(Debug, thiserror::Error)]
pub enum NurbsError {
    #[error("Invalid knot vector: must be non-decreasing")]
    InvalidKnotVector,
    #[error("Knot vector length mismatch: expected {expected}, got {actual}")]
    KnotVectorLengthMismatch { expected: usize, actual: usize },
    #[error("Weight count mismatch: expected {expected}, got {actual}")]
    WeightCountMismatch { expected: usize, actual: usize },
    #[error("Invalid degree: {0} (must be >= 1)")]
    InvalidDegree(u32),
    #[error("Insufficient control points: need at least {min} for degree {degree}")]
    InsufficientControlPoints { min: usize, degree: u32 },
    #[error("Parameter out of range: {0} (must be in [0, 1])")]
    ParameterOutOfRange(f64),
}
```

### Boolean Operation Errors
```rust
#[derive(Debug, thiserror::Error)]
pub enum BooleanError {
    #[error("Entity is not a polyline")]
    NotAPolyline,
    #[error("Polyline is not closed")]
    NotClosed,
    #[error("Polyline has insufficient vertices: need at least 3")]
    InsufficientVertices,
    #[error("Boolean operation failed: {0}")]
    OperationFailed(String),
    #[error("Offset operation failed: {0}")]
    OffsetFailed(String),
}
```

### 4. Curve Fitting Module

**Location:** `hycad-core/src/curve_fitting.rs`

```rust
/// Curve fitting algorithm for converting point sets to B-splines
pub struct CurveFitter {
    /// Fitting tolerance (maximum deviation from input points)
    tolerance: f64,
    /// Target curve degree
    degree: u32,
}

impl CurveFitter {
    /// Fit a B-spline curve through a set of points
    pub fn fit_interpolating(
        &self,
        points: &[Point2D],
        closed: bool,
    ) -> Result<NurbsData, FittingError>;
    
    /// Fit an approximating B-spline within tolerance
    pub fn fit_approximating(
        &self,
        points: &[Point2D],
        closed: bool,
    ) -> Result<NurbsData, FittingError>;
    
    /// Compute parameterization for input points (chord length method)
    fn compute_parameters(&self, points: &[Point2D]) -> Vec<f64>;
    
    /// Generate knot vector for given parameters
    fn generate_knots(&self, params: &[f64], degree: u32) -> Vec<f64>;
}
```

### 5. NURBS Surface Module (3D Extension)

**Location:** `hycad-core/src/nurbs_surface.rs`

```rust
/// NURBS surface for 3D modeling extension
pub struct NurbsSurface {
    /// Control point grid (u_count x v_count)
    control_points: Vec<Vec<Point3D>>,
    /// U-direction knot vector
    knots_u: Vec<f64>,
    /// V-direction knot vector
    knots_v: Vec<f64>,
    /// Weights grid
    weights: Vec<Vec<f64>>,
    /// U-direction degree
    degree_u: u32,
    /// V-direction degree
    degree_v: u32,
}

impl NurbsSurface {
    /// Evaluate surface point at (u, v)
    pub fn evaluate(&self, u: f64, v: f64) -> Point3D;
    
    /// Evaluate surface normal at (u, v)
    pub fn normal(&self, u: f64, v: f64) -> Vec3D;
    
    /// Evaluate partial derivatives
    pub fn partial_derivatives(&self, u: f64, v: f64) -> (Vec3D, Vec3D);
}

/// Trimmed surface representation
pub struct TrimmedSurface {
    /// Base NURBS surface
    surface: NurbsSurface,
    /// Outer boundary loop (in parameter space)
    outer_loop: Vec<NurbsCurve2D>,
    /// Inner boundary loops (holes)
    inner_loops: Vec<Vec<NurbsCurve2D>>,
}
```

### 6. Dynamic Spatial Index Trait

**Location:** `hycad-core/src/spatial_index.rs`

```rust
/// Trait for spatial index implementations
pub trait SpatialIndexTrait {
    /// Query entities within bounds
    fn query_bounds(&self, bounds: &AABB) -> Vec<EntityId>;
    
    /// Insert entity with bounding box
    fn insert(&mut self, id: EntityId, bounds: AABB);
    
    /// Update entity bounding box (incremental)
    fn update(&mut self, id: EntityId, new_bounds: AABB);
    
    /// Remove entity from index
    fn remove(&mut self, id: EntityId);
    
    /// Query entities within view frustum
    fn query_frustum(&self, frustum: &ViewFrustum) -> Vec<EntityId>;
    
    /// Bulk insert for initial loading
    fn bulk_insert(&mut self, entities: Vec<(EntityId, AABB)>);
}

/// R-Tree based implementation (current)
pub struct RTreeSpatialIndex { /* ... */ }

/// BVH based implementation (for dynamic scenes)
pub struct BvhSpatialIndex { /* ... */ }

/// Loose Quadtree implementation (alternative)
pub struct LooseQuadtreeSpatialIndex { /* ... */ }
```

## Testing Strategy

### Dual Testing Approach

本项目采用单元测试和属性测试相结合的方式：

1. **单元测试** - 验证特定示例和边界情况
2. **属性测试** - 使用 `proptest` 验证通用属性

### Property-Based Testing Framework

使用 `proptest` 库进行属性测试，每个属性测试运行至少 100 次迭代。

```rust
// Example property test structure
proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: gemini-advanced-features, Property 1: NURBS Round-Trip Consistency**
    #[test]
    fn nurbs_round_trip(
        control_points in prop::collection::vec(point2d_strategy(), 4..20),
        degree in 2u32..5,
    ) {
        // Test implementation
    }
}
```

### Test Categories

1. **NURBS Tests** (`hycad-core/tests/nurbs_properties.rs`)
   - Round-trip serialization
   - De Boor algorithm correctness
   - Derivative accuracy
   - Rational B-spline special cases

2. **Lyon Tessellation Tests** (`hycad-core/tests/lyon_tessellation_properties.rs`)
   - Width accuracy
   - Dash pattern distribution
   - Cap and join geometry

3. **Boolean Operation Tests** (`hycad-commands/tests/boolean_properties.rs`)
   - Offset distance consistency
   - Self-intersection cleanup
   - Area conservation for boolean ops

4. **Curve Fitting Tests** (`hycad-core/tests/curve_fitting_properties.rs`)
   - Interpolation accuracy
   - Approximation tolerance
   - Closed curve continuity

5. **Spatial Index Tests** (`hycad-core/tests/spatial_index_properties.rs`)
   - Incremental update correctness
   - Query result completeness
   - Performance scaling

6. **Performance Tests** (`hycad-core/tests/render_performance_properties.rs`)
   - Cache efficiency
   - Mode switching timing

