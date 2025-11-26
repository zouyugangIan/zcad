# Requirements Document

## Introduction

本文档定义了HyCAD WebGPU云CAD系统与AutoCAD渲染兼容性修复的需求。通过与AutoCAD的对比测试，发现了五个主要的渲染差异问题需要解决：

1. **Hatch填充不显示** - DXF文件中的Hatch实体未被解析和渲染
2. **虚线部分不显示** - 某些虚线类型未正确渲染
3. **标注绘制错误** - 尺寸标注的解析和渲染与AutoCAD不一致
4. **ByLayer线宽过粗** - 默认ByLayer线宽比AutoCAD明显粗
5. **圆弧方向错误** - 部分小圆弧的绘制方向与AutoCAD相反

## Glossary

- **HyCAD**: 本项目的WebGPU云CAD系统
- **AutoCAD**: Autodesk公司的行业标准CAD软件，作为渲染正确性的参考
- **Hatch**: 填充图案实体，用于表示截面、材料等
- **Linetype**: 线型定义，包括实线、虚线、点划线等
- **Dimension**: 尺寸标注实体，包含测量值、引线、箭头等
- **Lineweight**: 线宽，可以是具体毫米值或ByLayer/ByBlock继承
- **Arc**: 圆弧实体，由圆心、半径、起始角度和终止角度定义
- **DXF**: Drawing Exchange Format，AutoCAD的文件交换格式
- **ByLayer**: 从图层继承属性的特殊值

## Requirements

### Requirement 1: Hatch填充支持

**User Story:** 作为CAD用户，我希望能够正确显示DXF文件中的Hatch填充图案，以便完整查看工程图纸的截面和材料表示。

#### Acceptance Criteria

1. WHEN the DXF parser encounters a HATCH entity THEN the HyCAD system SHALL parse the hatch boundary paths and pattern definition
2. WHEN a solid hatch pattern is parsed THEN the HyCAD system SHALL store the boundary polygon for filled rendering
3. WHEN a pattern hatch is parsed THEN the HyCAD system SHALL store the pattern type and scale for line-based rendering
4. WHEN rendering a solid hatch THEN the HyCAD system SHALL fill the boundary polygon with the specified color
5. WHEN rendering a pattern hatch THEN the HyCAD system SHALL draw the pattern lines within the boundary at the correct angle and spacing

### Requirement 2: 虚线类型完整支持

**User Story:** 作为CAD用户，我希望所有DXF定义的虚线类型都能正确显示，以便准确查看隐藏线、中心线等特殊线型。

#### Acceptance Criteria

1. WHEN the DXF parser encounters a linetype definition THEN the HyCAD system SHALL parse the dash-gap pattern array
2. WHEN an entity references a named linetype THEN the HyCAD system SHALL resolve the linetype from the drawing's linetype table
3. WHEN rendering a dashed line THEN the HyCAD system SHALL apply the dash-gap pattern scaled by the linetype scale factor
4. WHEN the linetype is BYLAYER THEN the HyCAD system SHALL use the layer's linetype definition
5. WHEN the linetype pattern includes text or shapes THEN the HyCAD system SHALL render simplified dash patterns as fallback

### Requirement 3: 标注渲染修复

**User Story:** 作为CAD用户，我希望尺寸标注能够与AutoCAD显示一致，以便准确读取工程图纸的尺寸信息。

#### Acceptance Criteria

1. WHEN parsing a linear dimension THEN the HyCAD system SHALL extract the definition points, extension lines, dimension line, and text position
2. WHEN parsing a dimension THEN the HyCAD system SHALL read the dimension style (DIMSTYLE) settings for arrow size, text height, and offsets
3. WHEN rendering dimension extension lines THEN the HyCAD system SHALL draw lines from definition points with correct offset gaps
4. WHEN rendering dimension arrows THEN the HyCAD system SHALL draw arrow symbols at the correct size and orientation
5. WHEN rendering dimension text THEN the HyCAD system SHALL position the text at the midpoint with correct height and alignment
6. WHEN the dimension text is overridden THEN the HyCAD system SHALL display the override text instead of the measured value

### Requirement 4: ByLayer线宽校准

**User Story:** 作为CAD用户，我希望ByLayer线宽的显示粗细与AutoCAD一致，以便图纸的视觉效果符合预期。

#### Acceptance Criteria

1. WHEN a layer has no explicit lineweight set THEN the HyCAD system SHALL use the AutoCAD default lineweight of 0.25mm
2. WHEN rendering with lineweight display enabled THEN the HyCAD system SHALL calculate pixel width using the formula: pixels = mm × (dpi / 25.4) × zoom × scale
3. WHEN the calculated pixel width is less than 1.0 THEN the HyCAD system SHALL render with 1.0 pixel minimum width
4. WHEN lineweight display is disabled THEN the HyCAD system SHALL render all lines with uniform 1.0 pixel width
5. WHEN parsing layer lineweight from DXF THEN the HyCAD system SHALL correctly interpret the dxf-rs raw value conventions

### Requirement 5: 圆弧方向修复

**User Story:** 作为CAD用户，我希望所有圆弧都能按正确的方向绘制，以便图形显示与AutoCAD完全一致。

#### Acceptance Criteria

1. WHEN parsing an arc entity THEN the HyCAD system SHALL preserve the start angle and end angle in radians
2. WHEN the start angle is greater than the end angle THEN the HyCAD system SHALL interpret this as a counter-clockwise arc crossing 0 degrees
3. WHEN tessellating an arc for rendering THEN the HyCAD system SHALL generate vertices in the correct angular direction
4. WHEN rendering small arcs (radius < 10 units) THEN the HyCAD system SHALL use sufficient segments to maintain visual smoothness
5. WHEN the arc spans more than 180 degrees THEN the HyCAD system SHALL correctly handle the angle wrap-around

