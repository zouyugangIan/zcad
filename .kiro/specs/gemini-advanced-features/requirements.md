# Requirements Document

## Introduction

本文档基于 Gemini 3 Pro 的技术建议，针对 Hy-CAD 系统进行功能增强。经过对现有代码库的全面分析，以下功能已经实现：

- ✅ 大坐标精度处理 (LCP) - `large_coordinate_precision.rs` 已完整实现
- ✅ 空间索引 - `spatial_index.rs` (使用 rstar R-Tree)
- ✅ GPU实例化渲染 - `vertex.rs` 中已有 LineInstance, CircleInstance 等
- ✅ 对象捕捉系统 - `snap_system.rs` 已实现 (Endpoint, Midpoint, Center, Intersection等)
- ✅ 零拷贝序列化 - 使用 zerocopy 库
- ⚠️ 样条曲线 - Entity::Spline 数据结构存在，但缺少 `weights` 字段和 NURBS 评估器

本规格聚焦于以下尚未实现的关键功能：

1. NURBS 几何内核完善（包括 weights 字段和 De Boor 评估器）
2. 高质量线条渲染 (Lyon 集成)
3. 几何布尔运算 (Offset/Trim/Union/Difference/Intersection)
4. 动态空间索引抽象（支持增量更新）
5. 曲线拟合功能（点集转样条）
6. NURBS 曲面支持（3D扩展预留）

目标是达到不低于 AutoCAD 2022 桌面版本的效果。

## Glossary

- **NURBS**: Non-Uniform Rational B-Spline，非均匀有理B样条曲线
- **De Boor Algorithm**: 用于稳定计算 B 样条曲线点的算法
- **Lyon**: Rust 生态中的 2D 路径细分库，用于将曲线转换为三角形网格
- **Tessellation**: 细分，将曲线转换为可渲染的线段或三角形
- **Lineweight**: 线宽，CAD 中线条的物理宽度
- **Linetype**: 线型，如实线、虚线、点划线等
- **Miter/Bevel/Round Join**: 线条连接处的样式（尖角/斜角/圆角）
- **Cap Style**: 线条端点样式（平头/圆头/方头）
- **Boolean Operations**: 布尔运算，包括并集、差集、交集
- **Offset**: 偏移操作，生成与原曲线等距的平行曲线
- **cavalier_contours**: Rust 库，用于 2D 多段线的布尔运算和偏移

## Requirements

### Requirement 1: NURBS 几何内核

**User Story:** As a CAD user, I want to view and edit spline curves imported from DXF files, so that I can work with complex curved geometry accurately.

#### Acceptance Criteria

1. WHEN the system loads a DXF file containing SPLINE entities THEN the system SHALL parse control points, knots, weights, and degree into the internal Spline structure
2. WHEN the system renders a Spline entity THEN the system SHALL evaluate curve points using the De Boor algorithm with configurable precision
3. WHEN the view scale changes THEN the system SHALL adaptively adjust tessellation density based on curvature and screen-space error tolerance
4. WHEN the system evaluates a point on a NURBS curve THEN the system SHALL compute the position with f64 precision before converting to render coordinates
5. WHEN the system needs tangent or normal vectors at a curve point THEN the system SHALL compute first and second derivatives using the NURBS formula
6. WHEN a NURBS curve has non-uniform weights THEN the system SHALL correctly handle rational B-spline evaluation
7. WHEN the system serializes a Spline entity THEN the system SHALL preserve all NURBS parameters for round-trip accuracy

### Requirement 2: 高质量线条渲染

**User Story:** As a CAD user, I want to see lines rendered with proper lineweights, patterns, and anti-aliasing, so that the drawing appears professional and matches print output.

#### Acceptance Criteria

1. WHEN the system renders a line with a specified lineweight THEN the system SHALL display the line with the correct physical width in drawing units
2. WHEN the system renders a dashed or patterned line THEN the system SHALL display the pattern correctly along the entire path including curves
3. WHEN two line segments meet at a corner THEN the system SHALL render the joint with the specified join style (Miter, Bevel, or Round)
4. WHEN a line segment ends THEN the system SHALL render the endpoint with the specified cap style (Butt, Square, or Round)
5. WHEN the system renders thick lines THEN the system SHALL use triangle tessellation via Lyon for GPU rendering
6. WHEN the user switches render quality mode THEN the system SHALL toggle between fast LineList mode and high-quality tessellated mode
7. WHEN the system tessellates a curved path (Arc, Ellipse, Spline) THEN the system SHALL generate smooth triangle strips that follow the curve
8. WHEN the system renders lines at different zoom levels THEN the system SHALL maintain consistent screen-space width for cosmetic lineweights

### Requirement 3: 几何布尔运算

**User Story:** As a CAD user, I want to perform offset and trim operations on polylines, so that I can efficiently create parallel curves and clean up intersections.

#### Acceptance Criteria

1. WHEN the user executes an Offset command on a Polyline THEN the system SHALL generate a parallel polyline at the specified distance
2. WHEN the user executes an Offset command on a closed Polyline THEN the system SHALL correctly handle inward and outward offsets including self-intersection removal
3. WHEN the user executes a Trim command THEN the system SHALL find intersection points and remove the selected portion of the entity
4. WHEN the system performs Boolean Union on two closed polylines THEN the system SHALL produce a single merged boundary
5. WHEN the system performs Boolean Difference on two closed polylines THEN the system SHALL produce the correct result with holes if applicable
6. WHEN the system performs Boolean Intersection on two closed polylines THEN the system SHALL produce only the overlapping region
7. WHEN the offset distance causes self-intersection THEN the system SHALL automatically clean up the result to produce valid geometry

### Requirement 4: 渲染管线优化

**User Story:** As a developer, I want the rendering pipeline to efficiently handle both fast preview and high-quality output modes, so that users get responsive editing and accurate printing.

#### Acceptance Criteria

1. WHEN the system is in Draft mode THEN the system SHALL use wgpu LineList topology for maximum rendering speed
2. WHEN the system is in High Quality mode THEN the system SHALL use tessellated TriangleList topology for accurate lineweights
3. WHEN geometry is static THEN the system SHALL cache tessellated meshes to avoid redundant computation
4. WHEN the user zooms or pans THEN the system SHALL NOT re-tessellate static geometry unless lineweight mode requires it
5. WHEN the system renders dashed lines THEN the system SHALL compute dash patterns in the shader using UV coordinates for performance
6. WHEN the system switches between render modes THEN the system SHALL complete the transition within 100ms for drawings under 10,000 entities

### Requirement 5: 动态空间索引

**User Story:** As a CAD user, I want smooth editing performance even with large drawings, so that I can move, scale, and delete entities without stuttering.

#### Acceptance Criteria

1. WHEN the spatial index implementation is changed THEN the system SHALL maintain the same query interface through a trait abstraction
2. WHEN an entity moves slightly THEN the system SHALL update its AABB and propagate bounds up the tree in O(log N) time instead of rebuilding
3. WHEN the camera view changes THEN the system SHALL query only entities within the view frustum plus a buffer zone to reduce draw calls

### Requirement 6: GPU Instancing 优化 (已实现)

**User Story:** As a developer, I want to minimize draw calls for large drawings, so that rendering performance scales well with entity count.

**状态:** ✅ 已实现 - `vertex.rs` 中已有 LineInstance, CircleInstance, EllipseInstance, BezierInstance 等实例化结构

#### Acceptance Criteria

1. ✅ WHEN multiple entities share the same geometry type and style THEN the system SHALL batch them into a single instanced draw call
2. ✅ WHEN rendering 100,000+ entities THEN the system SHALL maintain 60fps through GPU instancing and efficient batching

### Requirement 7: 曲线拟合功能

**User Story:** As a CAD user, I want to convert freehand sketches or point sets into smooth spline curves, so that I can create precise curved geometry from rough input.

#### Acceptance Criteria

1. WHEN the user provides a set of points THEN the system SHALL fit a B-spline curve that passes through or approximates the points
2. WHEN fitting a curve THEN the system SHALL allow specifying the desired degree (2-5) and fitting tolerance
3. WHEN the fitting tolerance is specified THEN the system SHALL ensure the maximum deviation from input points is within tolerance
4. WHEN the user specifies a closed curve THEN the system SHALL generate a periodic B-spline with C2 continuity at the closure

### Requirement 8: NURBS 曲面支持 (3D扩展预留)

**User Story:** As a CAD developer, I want the geometry kernel to support NURBS surfaces, so that the system can be extended to 3D modeling in the future.

#### Acceptance Criteria

1. WHEN the system defines a NURBS surface THEN the system SHALL store control point grid, U/V knot vectors, and weights
2. WHEN evaluating a surface point THEN the system SHALL use tensor product B-spline evaluation
3. WHEN the system needs surface normals THEN the system SHALL compute partial derivatives and cross product
4. WHEN trimming curves are defined THEN the system SHALL support trimmed surface representation

### Requirement 9: 动态空间索引抽象

**User Story:** As a developer, I want the spatial index to support efficient incremental updates, so that entity editing operations do not cause full tree rebuilds.

#### Acceptance Criteria

1. WHEN the spatial index implementation is abstracted THEN the system SHALL define a trait with query, insert, update, and remove methods
2. WHEN an entity moves slightly THEN the system SHALL update its AABB in O(log N) time without full rebuild
3. WHEN an entity is deleted THEN the system SHALL remove it from the index in O(log N) time
4. WHEN the camera view changes THEN the system SHALL query only entities within the view frustum plus a buffer zone

