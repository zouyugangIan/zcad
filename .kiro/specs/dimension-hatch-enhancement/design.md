# Design Document: Dimension and Hatch Rendering Enhancement

## Overview

本设计文档描述了 Hy-CAD 系统中标注（Dimension）和填充（Hatch）渲染效果的增强方案。目标是达到或超越 AutoCAD 2022 的视觉质量，通过改进几何生成算法、增加抗锯齿支持、实现精确的边界裁剪，以及支持更多标准填充图案。

### 设计目标

1. **专业级箭头渲染** - 实现多种箭头类型，具有正确的几何比例和平滑边缘
2. **精确的标注几何** - 正确的延伸线偏移、尺寸线间隙、文字定位
3. **丰富的填充图案** - 支持 ANSI 标准图案和渐变填充
4. **高性能渲染** - 批量处理、LOD 优化、几何缓存

## Architecture

```mermaid
graph TB
    subgraph "Dimension Rendering Pipeline"
        DIM[Dimension Entity] --> DG[DimensionGeometryGenerator]
        DG --> AG[ArrowGenerator]
        DG --> LG[LineGenerator]
        DG --> TG[TextPositioner]
        AG --> GB[GeometryBatcher]
        LG --> GB
        TG --> TR[TextRenderer]
        GB --> GPU[GPU Renderer]
    end
    
    subgraph "Hatch Rendering Pipeline"
        HATCH[Hatch Entity] --> HG[HatchGeometryGenerator]
        HG --> SF[SolidFillGenerator]
        HG --> PF[PatternFillGenerator]
        HG --> GF[GradientFillGenerator]
        SF --> TRI[Triangulator]
        PF --> PC[PatternClipper]
        GF --> GI[GradientInterpolator]
        TRI --> HB[HatchBatcher]
        PC --> HB
        GI --> HB
        HB --> GPU
    end
    
    subgraph "Shared Components"
        BC[BoundaryClipper]
        AT[ArcTessellator]
        AA[AntiAliasProcessor]
    end
    
    PC --> BC
    SF --> AT
    GB --> AA
    HB --> AA
```

## Components and Interfaces

### 1. EnhancedDimensionRenderer

增强的标注渲染器，负责生成高质量的标注几何。

```rust
/// Enhanced dimension renderer with professional-quality output
pub struct EnhancedDimensionRenderer {
    /// Dimension style table
    styles: DimensionStyleTable,
    /// Arrow geometry cache
    arrow_cache: HashMap<ArrowCacheKey, Vec<ArrowVertex>>,
    /// Text measurement service
    text_measurer: Box<dyn TextMeasurer>,
}

/// Arrow vertex for GPU rendering
#[derive(Debug, Clone, Copy)]
pub struct ArrowVertex {
    pub position: [f32; 2],
    pub normal: [f32; 2],  // For anti-aliasing
    pub fill: bool,        // Whether this is fill or stroke
}

/// Enhanced dimension geometry output
pub struct EnhancedDimensionGeometry {
    /// Extension line vertices (with anti-alias data)
    pub extension_lines: Vec<LineVertex>,
    /// Dimension line vertices (may have gap for text)
    pub dimension_line_segments: Vec<LineVertex>,
    /// Arrow fill triangles
    pub arrow_triangles: Vec<ArrowVertex>,
    /// Arrow stroke lines (for open arrows)
    pub arrow_strokes: Vec<LineVertex>,
    /// Text position and content
    pub text: DimensionText,
    /// Leader lines (if text is outside)
    pub leader_lines: Vec<LineVertex>,
}

/// Dimension text information
pub struct DimensionText {
    pub position: Point2D,
    pub content: String,
    pub height: f64,
    pub rotation: f64,
    pub alignment: TextAlignment,
}

pub trait TextMeasurer {
    fn measure_text(&self, text: &str, height: f64, style: &str) -> TextMetrics;
}

pub struct TextMetrics {
    pub width: f64,
    pub height: f64,
    pub ascent: f64,
    pub descent: f64,
}
```

### 2. EnhancedArrowGenerator

专业级箭头生成器，支持多种箭头类型和抗锯齿。

```rust
/// Arrow generator with professional-quality output
pub struct EnhancedArrowGenerator {
    /// Segments for circular arrows (dots)
    circle_segments: usize,
}

impl EnhancedArrowGenerator {
    /// Generate arrow geometry for the specified type
    pub fn generate(
        &self,
        tip: Point2D,
        direction: Point2D,
        size: f64,
        arrow_type: ArrowType,
    ) -> ArrowGeometryOutput {
        match arrow_type {
            ArrowType::ClosedFilled => self.generate_closed_filled(tip, direction, size),
            ArrowType::ClosedBlank => self.generate_closed_blank(tip, direction, size),
            ArrowType::Open => self.generate_open(tip, direction, size),
            ArrowType::Dot => self.generate_dot(tip, size),
            ArrowType::ArchitecturalTick => self.generate_tick(tip, direction, size),
            ArrowType::Oblique => self.generate_oblique(tip, direction, size),
            ArrowType::None => ArrowGeometryOutput::empty(),
        }
    }
    
    /// Generate closed filled arrow (triangle)
    /// Aspect ratio: length:width = 3:1
    fn generate_closed_filled(&self, tip: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput;
    
    /// Generate open arrow (two lines at 15 degrees)
    fn generate_open(&self, tip: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput;
    
    /// Generate dot arrow (filled circle, diameter = size * 0.5)
    fn generate_dot(&self, center: Point2D, size: f64) -> ArrowGeometryOutput;
    
    /// Generate architectural tick (45-degree line)
    fn generate_tick(&self, point: Point2D, dir: Point2D, size: f64) -> ArrowGeometryOutput;
}

pub struct ArrowGeometryOutput {
    /// Fill triangles for solid arrows
    pub fill_triangles: Vec<[Point2D; 3]>,
    /// Stroke lines for open arrows
    pub stroke_lines: Vec<(Point2D, Point2D)>,
    /// Bounding box for culling
    pub bounds: BoundingBox,
}
```

### 3. EnhancedHatchRenderer

增强的填充渲染器，支持实心填充、图案填充和渐变填充。

```rust
/// Enhanced hatch renderer with pattern and gradient support
pub struct EnhancedHatchRenderer {
    /// Pattern definitions
    patterns: HashMap<String, HatchPatternDef>,
    /// Boundary clipper
    clipper: BoundaryClipper,
    /// Arc tessellator
    arc_tessellator: ArcTessellator,
    /// Pattern cache
    pattern_cache: PatternCache,
}

/// Hatch pattern definition
#[derive(Debug, Clone)]
pub struct HatchPatternDef {
    pub name: String,
    pub lines: Vec<PatternLineDef>,
}

/// Pattern line definition (matches AutoCAD PAT format)
#[derive(Debug, Clone)]
pub struct PatternLineDef {
    /// Line angle in degrees
    pub angle: f64,
    /// Origin point
    pub origin: Point2D,
    /// Delta offset for next line
    pub delta: Point2D,
    /// Dash pattern (positive = dash, negative = gap, 0 = dot)
    pub dashes: Vec<f64>,
}

/// Gradient fill definition
#[derive(Debug, Clone)]
pub struct GradientFill {
    pub gradient_type: GradientType,
    pub color1: [f32; 4],
    pub color2: [f32; 4],
    pub angle: f64,
    pub centered: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum GradientType {
    Linear,
    Radial,
    Cylindrical,
    Spherical,
}

impl EnhancedHatchRenderer {
    /// Render solid fill with anti-aliased edges
    pub fn render_solid_fill(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        color: [f32; 4],
    ) -> SolidFillOutput;
    
    /// Render pattern hatch with precise boundary clipping
    pub fn render_pattern_hatch(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        pattern_name: &str,
        angle: f64,
        scale: f64,
        color: [f32; 4],
    ) -> PatternHatchOutput;
    
    /// Render gradient fill
    pub fn render_gradient_fill(
        &self,
        boundary_paths: &[HatchBoundaryPath],
        gradient: &GradientFill,
    ) -> GradientFillOutput;
}

pub struct SolidFillOutput {
    pub triangles: Vec<FillTriangle>,
    pub edge_lines: Vec<EdgeLine>,  // For anti-aliasing
}

pub struct PatternHatchOutput {
    pub lines: Vec<PatternLineInstance>,
}

pub struct GradientFillOutput {
    pub triangles: Vec<GradientTriangle>,
}
```

### 4. BoundaryClipper

精确的边界裁剪器，用于将图案线裁剪到填充边界内。

```rust
/// Precise boundary clipper using Sutherland-Hodgman algorithm
pub struct BoundaryClipper {
    /// Tolerance for intersection calculations
    tolerance: f64,
}

impl BoundaryClipper {
    /// Clip a line segment to a polygon boundary
    pub fn clip_line_to_polygon(
        &self,
        line_start: Point2D,
        line_end: Point2D,
        polygon: &[Point2D],
        holes: &[Vec<Point2D>],
    ) -> Vec<(Point2D, Point2D)>;
    
    /// Check if a point is inside the boundary (including hole exclusion)
    pub fn point_in_boundary(
        &self,
        point: Point2D,
        polygon: &[Point2D],
        holes: &[Vec<Point2D>],
    ) -> bool;
    
    /// Compute line-polygon intersection points
    fn line_polygon_intersections(
        &self,
        line_start: Point2D,
        line_end: Point2D,
        polygon: &[Point2D],
    ) -> Vec<(Point2D, f64)>;  // (point, t parameter)
}
```

### 5. PatternLibrary

标准填充图案库，包含 ANSI 和其他常用图案。

```rust
/// Standard hatch pattern library
pub struct PatternLibrary {
    patterns: HashMap<String, HatchPatternDef>,
}

impl PatternLibrary {
    /// Create library with standard ANSI patterns
    pub fn with_standard_patterns() -> Self {
        let mut lib = Self::new();
        
        // ANSI31 - Iron, Brick, Stone masonry (45° lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI31".to_string(),
            lines: vec![PatternLineDef {
                angle: 45.0,
                origin: Point2D::origin(),
                delta: Point2D::new(0.0, 0.125),
                dashes: vec![],  // Continuous
            }],
        });
        
        // ANSI32 - Steel (45° double lines)
        lib.add_pattern(HatchPatternDef {
            name: "ANSI32".to_string(),
            lines: vec![
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::origin(),
                    delta: Point2D::new(0.0, 0.375),
                    dashes: vec![],
                },
                PatternLineDef {
                    angle: 45.0,
                    origin: Point2D::new(0.0, 0.0625),
                    delta: Point2D::new(0.0, 0.375),
                    dashes: vec![],
                },
            ],
        });
        
        // ... more patterns
        
        lib
    }
}
```

## Data Models

### Arrow Geometry Constants

```rust
/// Arrow geometry constants matching AutoCAD standards
pub mod arrow_constants {
    /// Closed filled arrow aspect ratio (length:width)
    pub const CLOSED_ARROW_ASPECT: f64 = 3.0;
    
    /// Open arrow angle from dimension line (degrees)
    pub const OPEN_ARROW_ANGLE: f64 = 15.0;
    
    /// Dot arrow diameter ratio (relative to arrow_size)
    pub const DOT_DIAMETER_RATIO: f64 = 0.5;
    
    /// Architectural tick angle (degrees)
    pub const TICK_ANGLE: f64 = 45.0;
    
    /// Circle segments for dot arrows
    pub const DOT_SEGMENTS: usize = 16;
}
```

### Pattern Line Instance

```rust
/// Instance of a pattern line for rendering
#[derive(Debug, Clone)]
pub struct PatternLineInstance {
    pub start: Point2D,
    pub end: Point2D,
    pub color: [f32; 4],
    pub width: f32,
}
```

### Gradient Triangle

```rust
/// Triangle with per-vertex colors for gradient rendering
#[derive(Debug, Clone)]
pub struct GradientTriangle {
    pub vertices: [[f32; 2]; 3],
    pub colors: [[f32; 4]; 3],
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Based on the prework analysis, the following correctness properties have been identified:

### Property 1: Arrow Geometry Proportions

*For any* arrow type and arrow size, the generated arrow geometry SHALL maintain the correct proportions:
- ClosedFilled: length:width ratio = 3:1
- Dot: diameter = arrow_size × 0.5
- ArchitecturalTick: 45-degree angle
- Open: 15-degree angle from dimension line

**Validates: Requirements 1.1, 1.3, 1.4, 1.6**

### Property 2: Arrow Scaling Invariance

*For any* arrow configuration, scaling the arrow_size by factor k SHALL scale all arrow geometry dimensions by the same factor k while maintaining aspect ratios.

**Validates: Requirements 1.6**

### Property 3: Extension Line Geometry

*For any* linear dimension, the extension lines SHALL:
- Start at offset distance from the definition points
- Extend beyond the dimension line by the configured extend amount
- Be perpendicular to the dimension line

**Validates: Requirements 2.1, 2.3**

### Property 4: Dimension Line Text Gap

*For any* dimension with text positioned on the dimension line, the dimension line SHALL have a gap centered at the text position with width equal to text width plus 2× text_gap.

**Validates: Requirements 2.2**

### Property 5: Text Positioning

*For any* dimension, the text position SHALL be:
- Centered on the dimension line when space permits
- Outside with leader lines when dimension is too short
- At the configured gap distance above/below the dimension line

**Validates: Requirements 3.1, 3.2**

### Property 6: Text Readability Rotation

*For any* dimension text rotation angle θ, the actual text rotation SHALL be adjusted to keep text readable (not upside down), resulting in an angle in the range [-90°, 90°].

**Validates: Requirements 3.5**

### Property 7: Radial Dimension Geometry

*For any* radial dimension, the geometry SHALL include:
- A line from circle center to the point on the arc
- An arrowhead at the arc endpoint pointing toward the center

*For any* diameter dimension, the geometry SHALL include:
- A line through the circle center
- Arrowheads at both endpoints pointing toward the center

**Validates: Requirements 4.1, 4.2**

### Property 8: Angular Dimension Arc

*For any* angular dimension, the dimension arc SHALL:
- Be centered at the angle vertex
- Have the specified radius
- Span from the first line to the second line
- Have arrowheads tangent to the arc at endpoints

**Validates: Requirements 5.1, 5.2**

### Property 9: Solid Fill Triangulation

*For any* valid polygon boundary, the triangulation SHALL:
- Produce triangles that completely cover the polygon interior
- Produce no triangles outside the polygon boundary
- Handle holes by excluding triangles from hole regions

**Validates: Requirements 6.1**

### Property 10: Arc Tessellation Resolution

*For any* arc segment in a hatch boundary, the tessellation SHALL produce at least ceil(arc_angle / 15°) segments to ensure smooth appearance.

**Validates: Requirements 6.3**

### Property 11: Pattern Boundary Clipping

*For any* pattern hatch, all generated pattern lines SHALL:
- Be completely contained within the boundary polygon
- Not pass through any hole regions
- Have endpoints precisely on the boundary when clipped

**Validates: Requirements 7.9, 8.1, 8.2, 8.3**

### Property 12: Pattern Rotation

*For any* pattern hatch with rotation angle θ, all pattern lines SHALL be rotated by θ degrees from their base orientation.

**Validates: Requirements 7.10**

### Property 13: Gradient Color Interpolation

*For any* linear gradient fill, the color at position t along the gradient direction SHALL be:
`color = color1 × (1-t) + color2 × t` where t ∈ [0, 1]

*For any* radial gradient fill, the color at distance r from center SHALL be:
`color = color1 × (1-r/R) + color2 × (r/R)` where R is the maximum radius

**Validates: Requirements 9.1, 9.2, 9.3**

### Property 14: Gradient Rotation

*For any* gradient fill with rotation angle θ, the gradient direction SHALL be rotated by θ degrees from the default direction.

**Validates: Requirements 9.4**

### Property 15: LOD Pattern Density

*For any* pattern hatch at zoom level z < 1.0, the pattern line density SHALL be reduced proportionally to maintain visual consistency and performance.

**Validates: Requirements 10.2**

## Error Handling

### Invalid Geometry

```rust
#[derive(Debug, Clone)]
pub enum DimensionError {
    /// Degenerate dimension (zero length)
    DegenerateDimension,
    /// Invalid arrow type
    InvalidArrowType,
    /// Text measurement failed
    TextMeasurementFailed(String),
}

#[derive(Debug, Clone)]
pub enum HatchError {
    /// Empty boundary
    EmptyBoundary,
    /// Self-intersecting boundary
    SelfIntersectingBoundary,
    /// Unknown pattern name
    UnknownPattern(String),
    /// Triangulation failed
    TriangulationFailed,
    /// Invalid gradient parameters
    InvalidGradient,
}
```

### Graceful Degradation

- 当标注几何退化时（如零长度），返回空几何而不是错误
- 当填充边界无效时，尝试修复或跳过该边界
- 当图案名称未知时，回退到 SOLID 填充

## Testing Strategy

### Property-Based Testing

使用 `proptest` 库进行属性测试，验证上述正确性属性。

```rust
// Example property test structure
proptest! {
    #[test]
    fn test_arrow_proportions(
        arrow_size in 0.1f64..100.0,
        direction in any::<(f64, f64)>().prop_filter("non-zero", |(x, y)| x*x + y*y > 0.0001)
    ) {
        // **Feature: dimension-hatch-enhancement, Property 1: Arrow Geometry Proportions**
        let generator = EnhancedArrowGenerator::new();
        let tip = Point2D::origin();
        let dir = Point2D::new(direction.0, direction.1).normalize();
        
        let output = generator.generate(tip, dir, arrow_size, ArrowType::ClosedFilled);
        
        // Verify 3:1 aspect ratio
        let bounds = output.bounds;
        let length = bounds.width();
        let width = bounds.height();
        let ratio = length / width;
        
        prop_assert!((ratio - 3.0).abs() < 0.1, "Aspect ratio should be 3:1");
    }
}
```

### Unit Tests

- 测试每种箭头类型的几何生成
- 测试标注文字格式化
- 测试边界裁剪算法
- 测试图案生成

### Integration Tests

- 测试完整的标注渲染流程
- 测试填充渲染与边界的交互
- 测试性能基准

### Test Configuration

- 每个属性测试运行至少 100 次迭代
- 使用 `proptest` 的收缩功能定位失败案例
- 测试覆盖边界情况（零长度、极小值、极大值）

