# Requirements Document

## Introduction

本功能旨在增强 Hy-CAD 系统的线宽（Lineweight）功能，参考 AutoCAD 的线宽实现并结合业界最佳实践。当前系统仅支持单一线宽渲染，需要扩展为支持多种标准线宽值、线宽显示模式切换、以及与图层/实体属性的完整集成。

## Glossary

- **Lineweight（线宽）**: 几何实体在屏幕和打印输出中显示的线条粗细
- **Lineweight Display Mode（线宽显示模式）**: 控制是否在屏幕上显示实际线宽或统一细线
- **Standard Lineweight（标准线宽）**: AutoCAD 定义的标准线宽值集合（0.00mm - 2.11mm）
- **ByLayer Lineweight（按图层线宽）**: 实体继承其所在图层的线宽设置
- **ByBlock Lineweight（按块线宽）**: 块内实体继承块插入时的线宽设置
- **Default Lineweight（默认线宽）**: 系统默认使用的线宽值
- **Lineweight Scale（线宽缩放）**: 屏幕显示时线宽的缩放因子
- **Cloud CAD**: Hy-CAD 的 Web 版本应用程序
- **Core Renderer**: 基于 WGPU 的渲染引擎

## Requirements

### Requirement 1

**User Story:** As a CAD user, I want to view drawings with accurate lineweights, so that I can distinguish different line types and understand the drawing hierarchy.

#### Acceptance Criteria

1. WHEN a DXF file contains entities with lineweight values, THE DXF Parser SHALL extract lineweight data from group code 370 and convert to millimeter values
2. THE Cloud CAD SHALL support all 24 standard AutoCAD lineweight values from 0.00mm to 2.11mm
3. WHEN an entity has ByLayer lineweight assignment, THE Core Renderer SHALL apply the entity's layer lineweight
4. WHEN an entity has ByBlock lineweight assignment, THE Core Renderer SHALL apply the block's lineweight at insertion time
5. WHEN an entity has Default lineweight assignment, THE Core Renderer SHALL apply the system default lineweight value
6. THE Core Renderer SHALL render lineweights with pixel-accurate width at all zoom levels

### Requirement 2

**User Story:** As a CAD user, I want to toggle lineweight display on and off, so that I can switch between detailed view and simplified view for better performance or clarity.

#### Acceptance Criteria

1. THE Cloud CAD SHALL provide a toolbar button to toggle lineweight display mode
2. WHEN lineweight display is disabled, THE Core Renderer SHALL render all lines with a uniform thin width of 1 pixel
3. WHEN lineweight display is enabled, THE Core Renderer SHALL render lines with their actual lineweight values
4. WHEN the user toggles lineweight display, THE Cloud CAD SHALL update the display within 100ms
5. THE Cloud CAD SHALL persist the lineweight display preference in local storage

### Requirement 3

**User Story:** As a CAD user, I want to adjust lineweight display scale, so that I can make lineweights more visible at different zoom levels.

#### Acceptance Criteria

1. THE Cloud CAD SHALL provide a lineweight scale slider with values from 0.5x to 3.0x
2. WHEN lineweight scale is adjusted, THE Core Renderer SHALL multiply all displayed lineweights by the scale factor
3. THE Core Renderer SHALL apply lineweight scaling only to screen display, not affecting actual lineweight data
4. WHEN the user adjusts lineweight scale, THE Cloud CAD SHALL update the display in real-time

### Requirement 4

**User Story:** As a CAD user, I want to set lineweight properties for layers, so that I can control the appearance of all entities on a layer.

#### Acceptance Criteria

1. THE Cloud CAD SHALL display layer lineweight in the layer panel
2. WHEN a user changes a layer's lineweight, THE Cloud CAD SHALL update all entities using ByLayer lineweight within 100ms
3. THE Cloud CAD SHALL provide a dropdown with all 24 standard lineweight values for layer lineweight selection
4. THE Cloud CAD SHALL display lineweight values in millimeters with appropriate precision

### Requirement 5

**User Story:** As a developer, I want the lineweight system to be performant, so that large drawings render smoothly.

#### Acceptance Criteria

1. THE Core Renderer SHALL batch entities by lineweight for efficient GPU rendering
2. THE Core Renderer SHALL maintain 60 FPS performance with up to 100,000 entities with varying lineweights
3. WHEN lineweight display mode changes, THE Core Renderer SHALL update without full geometry rebuild
4. THE Core Renderer SHALL use GPU-based line width rendering for hardware acceleration

