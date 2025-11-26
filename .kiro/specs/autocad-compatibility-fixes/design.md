# Design Document: AutoCAD Compatibility Fixes

## Overview

本设计文档描述了HyCAD WebGPU云CAD系统与AutoCAD渲染兼容性修复的技术方案。通过对比测试发现的五个主要问题将通过以下模块的修改来解决：

1. **Hatch解析与渲染** - 扩展DXF解析器支持HATCH实体
2. **Linetype完整支持** - 实现完整的线型定义解析和渲染
3. **Dimension渲染修复** - 修复尺寸标注的几何生成
4. **Lineweight校准** - 调整ByLayer线宽的默认值和计算公式
5. **Arc方向修复** - 修正圆弧角度方向的处理逻辑

## Architecture

```mermaid
graph TB
    subgraph Parser["hycad-parser"]
        DXF[DxfParser]
        HATCH[HatchParser]
        LTYPE[LinetypeParser]
        DIM[DimensionParser]
    end
    
    subgraph CoreTypes["hycad-core-types"]
        Entity[Entity enum]
        Linetype[LinetypeDefinition]
        DimStyle[DimensionStyle]
    end
    
    subgraph Core["hycad-core"]
        Batch[BatchManager]
        LW[LineweightResolver]
        ArcTess[ArcTessellator]
        HatchRender[HatchRenderer]
        DimRender[DimensionRenderer]
    end
    
    DXF --> HATCH
    DXF --> LTYPE
    DXF --> DIM
    
    HATCH --> Entity
    LTYPE --> Linetype
    DIM --> DimStyle
    
    Entity --> Batch
    Linetype --> Batch
    DimStyle --> DimRender
    
    Batch --> LW
    Batch --> ArcTess
    Batch --> HatchRender
    Batch --> DimRender
```

## Components and Interfaces

### 1. Hatch Support

#### HatchBoundary
```rust
/// Hatch boundary path types
#[derive(Debug, Clone)]
pub enum HatchBoundaryPath {
    /// Polyline boundary (most common)
    Polyline {
        vertices: Vec<Point2D>,
        bulges: Vec<f64>,  // Arc bulge factors
        closed: bool,
    },
    /// Edge-based boundary (lines, arcs, ellipses, splines)
    Edges(Vec<HatchEdge>),
}

#[derive(Debug, Clone)]
pub enum HatchEdge {
    Line { start: Point2D, end: Point2D },
    Arc { center: Point2D, radius: f64, start_angle: f64, end_angle: f64, ccw: bool },
    Ellipse { center: Point2D, major_axis: Point2D, minor_ratio: f64, start: f64, end: f64 },
    Spline { degree: i32, control_points: Vec<Point2D>, knots: Vec<f64> },
}
```

#### HatchPattern
```rust
/// Hatch pattern definition
#[derive(Debug, Clone)]
pub struct HatchPattern {
    pub name: String,
    pub pattern_type: HatchPatternType,
    pub angle: f64,
    pub scale: f64,
    pub lines: Vec<HatchPatternLine>,
}

#[derive(Debug, Clone, Copy)]
pub enum HatchPatternType {
    Solid,      // Filled solid
    Predefined, // Standard AutoCAD patterns (ANSI31, etc.)
    UserDefined,// User-defined line patterns
}

#[derive(Debug, Clone)]
pub struct HatchPatternLine {
    pub angle: f64,
    pub base_point: Point2D,
    pub offset: Point2D,
    pub dashes: Vec<f64>,  // Positive = dash, negative = gap
}
```

### 2. Linetype Support

#### LinetypeDefinition
```rust
/// Complete linetype definition from DXF LTYPE table
#[derive(Debug, Clone)]
pub struct LinetypeDefinition {
    pub name: String,
    pub description: String,
    pub pattern_length: f64,
    pub elements: Vec<LinetypeElement>,
}

#[derive(Debug, Clone)]
pub enum LinetypeElement {
    Dash(f64),      // Positive length = dash
    Gap(f64),       // Negative length = gap (stored as positive)
    Dot,            // Zero length = dot
    Text {
        text: String,
        style: String,
        scale: f64,
        rotation: f64,
        offset: Point2D,
    },
    Shape {
        shape_number: i32,
        style: String,
        scale: f64,
        rotation: f64,
        offset: Point2D,
    },
}
```

#### LinetypeResolver
```rust
/// Resolves linetype for entities considering ByLayer/ByBlock inheritance
pub struct LinetypeResolver {
    linetypes: HashMap<String, LinetypeDefinition>,
    default_linetype: LinetypeDefinition,
}

impl LinetypeResolver {
    /// Resolve linetype for an entity
    pub fn resolve(
        &self,
        entity_linetype: &str,
        layer: Option<&Layer>,
        block_linetype: Option<&str>,
    ) -> &LinetypeDefinition;
    
    /// Generate dash pattern for rendering
    pub fn generate_dash_pattern(
        &self,
        linetype: &LinetypeDefinition,
        scale: f64,
    ) -> Vec<f32>;
}
```

### 3. Dimension Rendering

#### DimensionStyle
```rust
/// Dimension style settings (DIMSTYLE)
#[derive(Debug, Clone)]
pub struct DimensionStyle {
    pub name: String,
    // Arrows
    pub arrow_size: f64,           // DIMASZ
    pub arrow_type: ArrowType,     // DIMBLK
    // Text
    pub text_height: f64,          // DIMTXT
    pub text_gap: f64,             // DIMGAP
    pub text_style: String,        // DIMTXSTY
    // Lines
    pub extension_line_offset: f64, // DIMEXO
    pub extension_line_extend: f64, // DIMEXE
    pub dimension_line_gap: f64,    // DIMDLE
    // Units
    pub decimal_places: i32,       // DIMDEC
    pub unit_scale: f64,           // DIMLFAC
}

#[derive(Debug, Clone, Copy)]
pub enum ArrowType {
    ClosedFilled,
    ClosedBlank,
    Open,
    Dot,
    ArchitecturalTick,
    Oblique,
    None,
}
```

#### DimensionRenderer
```rust
/// Generates geometry for dimension entities
pub struct DimensionRenderer {
    styles: HashMap<String, DimensionStyle>,
    default_style: DimensionStyle,
}

impl DimensionRenderer {
    /// Generate all geometry for a dimension entity
    pub fn render_dimension(
        &self,
        dim: &DimensionEntity,
        style_name: &str,
    ) -> DimensionGeometry;
}

/// Generated dimension geometry
pub struct DimensionGeometry {
    pub extension_lines: Vec<(Point2D, Point2D)>,
    pub dimension_line: (Point2D, Point2D),
    pub arrows: Vec<ArrowGeometry>,
    pub text_position: Point2D,
    pub text_content: String,
    pub text_height: f64,
    pub text_rotation: f64,
}
```

### 4. Lineweight Calibration

#### Updated LineweightResolver
```rust
impl LineweightResolver {
    /// AutoCAD default lineweight (0.25mm is standard)
    const AUTOCAD_DEFAULT_LINEWEIGHT: f32 = 0.25;
    
    /// Calculate pixel width matching AutoCAD behavior
    pub fn to_pixel_width_autocad(&self, lineweight_mm: f32, zoom_scale: f32) -> f32 {
        if !self.display_enabled {
            return 1.0;
        }
        
        // AutoCAD formula: pixels = mm × (dpi / 25.4) × zoom
        // Note: AutoCAD uses a base scale that makes lines appear thinner
        // We apply a correction factor of 0.5 to match AutoCAD visual appearance
        let autocad_correction = 0.5;
        let base_pixels = lineweight_mm * (self.dpi / 25.4) * zoom_scale * autocad_correction;
        let scaled = base_pixels * self.display_scale;
        
        // Minimum 1px, maximum 50px
        scaled.max(1.0).min(50.0)
    }
}
```

### 5. Arc Direction Fix

#### ArcTessellator
```rust
/// Tessellates arcs into line segments with correct direction
pub struct ArcTessellator {
    min_segments: usize,
    max_segments: usize,
    error_tolerance: f64,
}

impl ArcTessellator {
    /// Tessellate arc with correct angular direction
    pub fn tessellate(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        view_scale: f64,
    ) -> Vec<Point2D> {
        // DXF arcs are always counter-clockwise
        // If start_angle > end_angle, the arc crosses 0 degrees
        let (sweep, direction) = self.calculate_sweep(start_angle, end_angle);
        
        // Calculate segment count based on arc length and view scale
        let arc_length = radius * sweep;
        let pixel_length = arc_length * view_scale;
        let segments = self.calculate_segments(pixel_length, radius, view_scale);
        
        // Generate vertices in correct direction
        self.generate_vertices(center, radius, start_angle, sweep, direction, segments)
    }
    
    /// Calculate sweep angle and direction
    fn calculate_sweep(&self, start: f64, end: f64) -> (f64, ArcDirection) {
        // DXF convention: arcs are always CCW
        // If end < start, arc crosses 0 degrees
        let sweep = if end >= start {
            end - start
        } else {
            (2.0 * PI - start) + end
        };
        (sweep, ArcDirection::CounterClockwise)
    }
    
    /// Calculate optimal segment count
    fn calculate_segments(&self, pixel_length: f64, radius: f64, view_scale: f64) -> usize {
        // For small arcs (< 10 world units), use more segments
        let radius_factor = if radius < 10.0 { 2.0 } else { 1.0 };
        
        // Base: 1 segment per 4 pixels, adjusted for radius
        let base_segments = (pixel_length / 4.0 * radius_factor) as usize;
        
        base_segments.clamp(self.min_segments, self.max_segments)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ArcDirection {
    CounterClockwise,
    Clockwise,
}
```

## Data Models

### Extended Entity Enum
```rust
pub enum Entity {
    // ... existing variants ...
    
    Hatch {
        id: EntityId,
        boundary_paths: Vec<HatchBoundaryPath>,
        pattern: HatchPattern,
        style: LineStyle,
        layer: String,
    },
    
    // Enhanced Dimension with more fields
    Dimension {
        id: EntityId,
        dimension_type: DimensionType,
        // Definition points
        definition_point_1: Point2D,  // First extension line origin
        definition_point_2: Point2D,  // Second extension line origin
        dimension_line_point: Point2D, // Point on dimension line
        // Text
        text_midpoint: Point2D,
        text: String,                  // Override text (empty = auto)
        measurement: f64,
        // Style
        style_name: String,
        style: LineStyle,
        layer: String,
    },
}
```

### LinetypeTable
```rust
/// Linetype table from DXF drawing
pub struct LinetypeTable {
    pub linetypes: HashMap<String, LinetypeDefinition>,
}

impl LinetypeTable {
    /// Standard linetypes that should always be available
    pub fn with_standard_linetypes() -> Self {
        let mut table = Self::new();
        table.add(LinetypeDefinition::continuous());
        table.add(LinetypeDefinition::dashed());
        table.add(LinetypeDefinition::dotted());
        table.add(LinetypeDefinition::dashdot());
        table.add(LinetypeDefinition::center());
        table.add(LinetypeDefinition::hidden());
        table
    }
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Based on the prework analysis, the following correctness properties are defined:

### Property 1: Hatch Parsing Completeness
*For any* valid HATCH entity in a DXF file, the parser SHALL extract all boundary paths with correct vertex coordinates and the pattern definition with correct type, angle, and scale.
**Validates: Requirements 1.1, 1.2, 1.3**

### Property 2: Linetype Resolution Chain
*For any* entity with a linetype reference, the resolver SHALL return the correct linetype definition following the resolution chain: explicit name → ByLayer → ByBlock → default (CONTINUOUS).
**Validates: Requirements 2.1, 2.2, 2.4**

### Property 3: Linetype Pattern Scaling
*For any* linetype definition and scale factor, the generated dash pattern lengths SHALL equal the definition lengths multiplied by the scale factor.
**Validates: Requirements 2.3**

### Property 4: Dimension Parsing Completeness
*For any* dimension entity, the parser SHALL extract all definition points, text position, override text (if present), and dimension style reference.
**Validates: Requirements 3.1, 3.2, 3.6**

### Property 5: Dimension Geometry Generation
*For any* dimension entity and style, the generated geometry SHALL include extension lines starting at the correct offset from definition points, arrows at the correct size and orientation, and text at the midpoint position.
**Validates: Requirements 3.3, 3.4, 3.5**

### Property 6: Lineweight Pixel Calculation
*For any* lineweight value and display settings, the calculated pixel width SHALL follow the formula: pixels = mm × (dpi / 25.4) × zoom × scale × correction, with minimum 1.0px, and SHALL return 1.0px when display is disabled.
**Validates: Requirements 4.1, 4.2, 4.3, 4.4, 4.5**

### Property 7: Arc Angle Preservation
*For any* arc entity parsed from DXF, the start_angle and end_angle SHALL be preserved exactly as specified in the DXF file (in radians).
**Validates: Requirements 5.1**

### Property 8: Arc Direction Consistency
*For any* arc with start_angle and end_angle, the tessellated vertices SHALL be generated in counter-clockwise order from start to end, correctly handling the case where the arc crosses 0 degrees (start > end).
**Validates: Requirements 5.2, 5.3, 5.5**

### Property 9: Arc Segment Sufficiency
*For any* arc with radius < 10 world units, the tessellation SHALL use at least 8 segments to maintain visual smoothness at typical zoom levels.
**Validates: Requirements 5.4**

## Error Handling

### Hatch Parsing Errors
- Invalid boundary path: Log warning, skip hatch entity
- Unknown pattern name: Use SOLID pattern as fallback
- Self-intersecting boundary: Attempt to render, may produce visual artifacts

### Linetype Errors
- Unknown linetype name: Fall back to CONTINUOUS
- Invalid pattern definition: Use simplified dash pattern
- Complex elements (text/shapes): Render as simple dashes

### Dimension Errors
- Missing definition points: Skip dimension entity
- Unknown dimension style: Use default style
- Invalid measurement: Display "---" as text

### Arc Errors
- Invalid angles (NaN/Inf): Skip arc entity
- Zero radius: Skip arc entity
- Degenerate arc (start == end): Render as point

## Testing Strategy

### Property-Based Testing Framework
使用 `proptest` crate 进行属性测试，配置每个测试运行至少100次迭代。

### Unit Tests
- Hatch boundary parsing with various path types
- Linetype definition parsing and pattern generation
- Dimension geometry calculation
- Lineweight pixel width calculation
- Arc tessellation with edge cases

### Property-Based Tests
每个正确性属性都将实现为一个属性测试：

```rust
// Example: Property 8 - Arc Direction Consistency
proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: autocad-compatibility-fixes, Property 8: Arc Direction Consistency**
    #[test]
    fn prop_arc_direction_consistency(
        center_x in -1000.0f64..1000.0,
        center_y in -1000.0f64..1000.0,
        radius in 0.1f64..1000.0,
        start_angle in 0.0f64..TAU,
        end_angle in 0.0f64..TAU,
    ) {
        let tessellator = ArcTessellator::new();
        let vertices = tessellator.tessellate(
            Point2D::new(center_x, center_y),
            radius,
            start_angle,
            end_angle,
            1.0,
        );
        
        // Verify vertices are in CCW order
        for i in 0..vertices.len()-1 {
            let angle_i = (vertices[i].y - center_y).atan2(vertices[i].x - center_x);
            let angle_next = (vertices[i+1].y - center_y).atan2(vertices[i+1].x - center_x);
            // Angles should progress in CCW direction (increasing, with wrap)
            // ... verification logic
        }
    }
}
```

### Integration Tests
- Load real DXF files with hatches, dimensions, and various linetypes
- Compare rendered output bounds with expected values
- Verify entity counts match expected values

### Visual Regression Tests (Manual)
- Compare rendered output with AutoCAD screenshots
- Document any remaining visual differences
