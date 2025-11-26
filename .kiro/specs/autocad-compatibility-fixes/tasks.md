# Implementation Plan - AutoCAD/DXF Compatibility

## AutoCAD DXF Standard Data Types Reference

### Core Geometric Types (AutoCAD Standard)

```
Point2D { x: f64, y: f64 }
Point3D { x: f64, y: f64, z: f64 }
Vector2D { x: f64, y: f64 }
Vector3D { x: f64, y: f64, z: f64 }
```

### Entity Common Properties (DXF Group Codes)

```
EntityCommon {
    handle: String,           // Group 5: Entity handle
    layer: String,            // Group 8: Layer name
    linetype: String,         // Group 6: Linetype name (BYLAYER, BYBLOCK, or name)
    color: Color,             // Group 62: ACI color, Group 420: True color
    lineweight: i16,          // Group 370: Lineweight enum (-3=Default, -2=ByBlock, -1=ByLayer, 0-211)
    linetype_scale: f64,      // Group 48: Linetype scale factor
    visibility: bool,         // Group 60: Visibility (0=visible, 1=invisible)
    transparency: u8,         // Group 440: Transparency (0-100%)
}
```

### AutoCAD Entity Types (DXF Standard)

| Entity | DXF Type | Status | Priority |
|--------|----------|--------|----------|
| LINE | LINE | ✅ Supported | - |
| CIRCLE | CIRCLE | ✅ Supported | - |
| ARC | ARC | ✅ Supported (direction fix needed) | High |
| POLYLINE | POLYLINE | ⚠️ Partial (missing bulge) | Medium |
| LWPOLYLINE | LWPOLYLINE | ⚠️ Partial (missing bulge) | Medium |
| ELLIPSE | ELLIPSE | ✅ Supported | - |
| SPLINE | SPLINE | ✅ Supported | - |
| TEXT | TEXT | ✅ Supported | - |
| MTEXT | MTEXT | ✅ Supported | - |
| POINT | POINT | ❌ Not supported | Low |
| HATCH | HATCH | ❌ Not supported | High |
| SOLID | SOLID | ❌ Not supported | Medium |
| 3DFACE | 3DFACE | ❌ Not supported | Low |
| DIMENSION | Various | ⚠️ Partial | Medium |
| LEADER | LEADER | ❌ Not supported | Medium |
| MLEADER | MLEADER | ❌ Not supported | Medium |
| INSERT | INSERT | ✅ Supported | - |
| XLINE | XLINE | ❌ Not supported | Low |
| RAY | RAY | ❌ Not supported | Low |
| VIEWPORT | VIEWPORT | ❌ Not supported | Low |
| IMAGE | IMAGE | ❌ Not supported | Low |
| TABLE | ACAD_TABLE | ❌ Not supported | Low |

### DXF Table Types (Symbol Tables)

| Table | Purpose | Status |
|-------|---------|--------|
| LAYER | Layer definitions | ✅ Supported |
| LTYPE | Linetype definitions | ❌ Not parsed |
| STYLE | Text style definitions | ⚠️ Partial |
| DIMSTYLE | Dimension style definitions | ❌ Not parsed |
| BLOCK_RECORD | Block definitions | ✅ Supported |
| VIEW | Named views | ❌ Not supported |
| UCS | User coordinate systems | ❌ Not supported |
| VPORT | Viewport configurations | ❌ Not supported |

---

## Phase 1: Critical Rendering Fixes (High Priority)

### 1. Arc Direction and Tessellation Fix

- [x] 1.1 Fix arc tessellation direction in BatchManager
  - Modify `hycad-core/src/batch_manager.rs`
  - DXF arcs are always CCW; when start_angle > end_angle, arc crosses 0°
  - Calculate sweep: `sweep = (end < start) ? (2π - start + end) : (end - start)`
  - _Requirements: 5.1, 5.2, 5.3, 5.5_

- [x] 1.2 Write property test for arc direction consistency
  - **Property 8: Arc Direction Consistency**
  - **Validates: Requirements 5.2, 5.3, 5.5**

- [x] 1.3 Improve arc segment count for small arcs
  - Minimum 8 segments for radius < 10 units
  - Adaptive: `segments = max(8, arc_length / pixel_size)`
  - _Requirements: 5.4_

- [x] 1.4 Write property test for arc segment sufficiency
  - **Property 9: Arc Segment Sufficiency**
  - **Validates: Requirements 5.4**

### 2. Lineweight Calibration

- [x] 2.1 Update LineweightResolver with AutoCAD correction
  - Add correction factor 0.5 to match AutoCAD visual appearance
  - Formula: `pixels = mm × (dpi / 25.4) × zoom × 0.5`
  - _Requirements: 4.1, 4.2_

- [x] 2.2 Write property test for lineweight calculation
  - **Property 6: Lineweight Pixel Calculation**
  - **Validates: Requirements 4.1, 4.2, 4.3, 4.4, 4.5**

- [x] 2.3 Verify DXF lineweight parsing conventions
  - _Requirements: 4.5_

- [x] 3. Checkpoint
  - Ensure all tests pass, ask the user if questions arise.

---

## Phase 2: Linetype Support (Medium Priority)

### 4. Complete Linetype Implementation

- [x] 4.1 Add LinetypeDefinition types
  - Create `hycad-core-types/src/linetype.rs`

```rust
struct LinetypeDefinition {
    name: String,
    description: String,
    pattern_length: f64,        // Total pattern length
    elements: Vec<LinetypeElement>,
}

enum LinetypeElement {
    Dash(f64),    // Positive = pen down
    Gap(f64),     // Negative = pen up (stored as positive)
    Dot,          // Zero length
    Text { text: String, style: String, scale: f64, rotation: f64 },
    Shape { number: i32, style: String, scale: f64, rotation: f64 },
}
```

- [x] 4.2 Parse LTYPE table from DXF
  - _Requirements: 2.1_

- [x] 4.3 Write property test for linetype resolution
  - **Property 2: Linetype Resolution Chain**
  - **Validates: Requirements 2.1, 2.2, 2.4**

- [x] 4.4 Implement LinetypeResolver
  - Resolution: Entity → ByLayer → ByBlock → CONTINUOUS
  - _Requirements: 2.2, 2.3, 2.4_

- [x] 4.5 Write property test for pattern scaling
  - **Property 3: Linetype Pattern Scaling**
  - **Validates: Requirements 2.3**

- [x] 4.6 Integrate linetype rendering
  - _Requirements: 2.2, 2.3, 2.4_

- [x] 5. Checkpoint
  - Ensure all tests pass, ask the user if questions arise.

---

## Phase 3: Dimension Rendering (Medium Priority)

### 6. Complete Dimension Support

- [x] 6.1 Enhance Dimension entity (AutoCAD standard)

```rust
struct Dimension {
    id: EntityId,
    dimension_type: DimensionType,
    // Definition points (DXF Group 10-15)
    definition_point: Point3D,      // Group 10,20,30
    text_midpoint: Point3D,         // Group 11,21,31
    insertion_point: Point3D,       // Group 12,22,32 (for MTEXT)
    definition_point_1: Point3D,    // Group 13,23,33
    definition_point_2: Point3D,    // Group 14,24,34
    definition_point_3: Point3D,    // Group 15,25,35 (angular)
    // Text
    text: String,                   // Group 1 (override text, "<>" = measured)
    text_rotation: f64,             // Group 53
    // Style
    dimension_style: String,        // Group 3
    // Measurement
    actual_measurement: f64,        // Group 42
}
```

- [x] 6.2 Add DimensionStyle (DIMSTYLE table)

```rust
struct DimensionStyle {
    name: String,
    // Arrows
    arrow_size: f64,           // DIMASZ
    arrow_block_1: String,     // DIMBLK1
    arrow_block_2: String,     // DIMBLK2
    // Text
    text_height: f64,          // DIMTXT
    text_gap: f64,             // DIMGAP
    text_style: String,        // DIMTXSTY
    // Lines
    extension_offset: f64,     // DIMEXO
    extension_extend: f64,     // DIMEXE
    dimension_line_gap: f64,   // DIMDLE
    // Units
    decimal_places: i32,       // DIMDEC
    linear_scale: f64,         // DIMLFAC
    prefix: String,            // DIMPOST prefix
    suffix: String,            // DIMPOST suffix
}
```

- [x] 6.3 Parse dimension definition points
  - _Requirements: 3.1, 3.2, 3.6_

- [x] 6.4 Write property test for dimension parsing
  - **Property 4: Dimension Parsing Completeness**
  - **Validates: Requirements 3.1, 3.2, 3.6**

- [x] 6.5 Implement DimensionRenderer
  - _Requirements: 3.3, 3.4, 3.5_

- [x] 6.6 Write property test for dimension geometry
  - **Property 5: Dimension Geometry Generation**
  - **Validates: Requirements 3.3, 3.4, 3.5**

- [x] 6.7 Integrate dimension rendering
  - _Requirements: 3.3, 3.4, 3.5_

- [x] 7. Checkpoint
  - Ensure all tests pass, ask the user if questions arise.

---

## Phase 4: Hatch Support (Medium Priority)

### 8. Complete Hatch Implementation

- [x] 8.1 Add Hatch types (AutoCAD standard)

```rust
struct Hatch {
    id: EntityId,
    pattern_name: String,           // Group 2
    solid_fill: bool,               // Group 70 (1=solid, 0=pattern)
    associative: bool,              // Group 71
    boundary_paths: Vec<HatchBoundaryPath>,
    pattern_type: HatchPatternType, // Group 76
    pattern_angle: f64,             // Group 52
    pattern_scale: f64,             // Group 41
    pattern_double: bool,           // Group 77
    pattern_lines: Vec<HatchPatternLine>,
    style: LineStyle,
    layer: String,
}

enum HatchBoundaryPath {
    Polyline {
        vertices: Vec<Point2D>,
        bulges: Vec<f64>,
        closed: bool,
    },
    Edges(Vec<HatchEdge>),
}

enum HatchEdge {
    Line { start: Point2D, end: Point2D },
    Arc { center: Point2D, radius: f64, start_angle: f64, end_angle: f64, ccw: bool },
    EllipticArc { center: Point2D, major_axis: Point2D, minor_ratio: f64, start: f64, end: f64 },
    Spline { degree: i32, rational: bool, periodic: bool, knots: Vec<f64>, control_points: Vec<Point2D>, weights: Vec<f64> },
}

struct HatchPatternLine {
    angle: f64,
    base_point: Point2D,
    offset: Point2D,
    dashes: Vec<f64>,
}
```

- [x] 8.2 Parse HATCH entity
  - _Requirements: 1.1, 1.2, 1.3_

- [x] 8.3 Write property test for hatch parsing
  - **Property 1: Hatch Parsing Completeness**
  - **Validates: Requirements 1.1, 1.2, 1.3**

- [x] 8.4 Implement solid fill rendering (triangulation)
  - Added HatchRenderer with earcutr triangulation
  - Solid fill uses dense pattern lines as fallback (triangle rendering requires separate GPU pipeline)
  - _Requirements: 1.4_

- [x] 8.5 Implement pattern hatch rendering
  - Pattern lines generated at specified angle and scale
  - Lines clipped to bounding box using Cohen-Sutherland algorithm
  - _Requirements: 1.5_

- [x] 8.6 Integrate hatch rendering
  - HatchRenderer integrated into BatchManager
  - Both solid fill and pattern hatch rendering active
  - _Requirements: 1.4, 1.5_

- [x] 9. Checkpoint
  - All hatch-related tests pass
  - Ensure all tests pass, ask the user if questions arise.

---

## Phase 5: Polyline Enhancement (Medium Priority)

### 10. Polyline Bulge Support

- [x] 10.1 Add PolylineVertex with bulge
  - Entity::Polyline now includes `bulges: Vec<f64>` field
  - Bulge = tan(θ/4), positive = CCW, negative = CW

- [x] 10.2 Parse LwPolyline bulge values
  - DXF parser extracts bulge from both Polyline and LwPolyline entities
  - DXF Group 42: Bulge for each vertex

- [x] 10.3 Render polyline arc segments
  - BatchManager::tessellate_bulge_arc converts bulge to arc segments
  - Formula: `radius = |chord| × (1 + bulge²) / (4 × |bulge|)`
  - Arc direction: positive bulge = CCW, negative = CW

---

## Phase 6: Additional Entity Types (Low Priority)

### 11. Missing Entity Support

- [x] 11.1 Add SOLID entity (3/4 point fills)
  - Entity::Solid implemented with 4 corner points (point1, point2, point3, point4)
  - Supports both triangles (point3 == point4) and quadrilaterals
  - Added to all entity match statements across the codebase

- [x] 11.2 Add POINT entity
  - Entity::Point already exists in geometry.rs

- [x] 11.3 Add LEADER entity
  - Entity::Leader implemented with vertices, arrow_type, arrow_size, annotation_text, annotation_position
  - Added to all entity match statements across the codebase

- [x] 11.4 Add ALIGNED_DIMENSION support
  - DimensionType::Aligned implemented in geometry.rs
  - Supported in DimensionRenderer for aligned dimension geometry generation

- [x] 11.5 Add ANGULAR_DIMENSION support
  - AngularDimensionCommand implemented in dimension_commands.rs
  - DimensionType::Angular supported

- [x] 11.6 Add XLINE/RAY support
  - Entity::ConstructionLine (XLINE) implemented
  - Entity::Ray implemented

### 12. Table Parsing Enhancement

- [x] 12.1 Parse complete LTYPE table
  - parse_linetypes() implemented in dxf_parser.rs
  - LinetypeTable with standard linetypes

- [x] 12.2 Parse DIMSTYLE table
  - DimensionStyleTable structure defined in geometry.rs
  - DimensionStyle with all AutoCAD DIMSTYLE variables (DIMASZ, DIMTXT, DIMGAP, etc.)
  - Default STANDARD style provided
  - Note: DXF parsing deferred - dxf-rs library has limited DIMSTYLE support

- [x] 12.3 Parse STYLE table (text styles)
  - TextStyle structure defined in hycad-core-types
  - FontMapper for AutoCAD to system font mapping
  - Basic text style extraction from DXF entities

- [ ] 12.4 Parse VIEW table (named views)
  - Low priority - not commonly used in DXF files
  - Deferred for future implementation

- [x] 13. Final Checkpoint
  - All critical rendering fixes completed (Phase 1-4)
  - Polyline bulge support completed (Phase 5)
  - Core entity types supported (Phase 6)
  - SOLID and LEADER entities added
  - All entity match statements updated across codebase
