# Lineweight Enhancement Design Document

## Overview

本设计文档描述 Hy-CAD 系统线宽功能的增强实现。参考 AutoCAD 的线宽系统，实现完整的线宽数据模型、渲染管线、UI 控制和性能优化。

**核心目标**：
1. 支持 AutoCAD 标准的 24 种线宽值
2. 实现 ByLayer/ByBlock/Default 线宽继承机制
3. 提供线宽显示模式切换（显示/隐藏线宽）
4. 支持线宽显示缩放
5. 保持高性能渲染（60 FPS @ 100K 实体）

## Architecture

### 线宽系统架构

```mermaid
graph TB
    subgraph "Data Layer"
        DXF[DXF File] --> Parser[DXF Parser]
        Parser --> LW_Data[Lineweight Data]
        LW_Data --> Entity[Entity.style.width]
        LW_Data --> Layer[Layer.line_weight]
    end
    
    subgraph "Resolution Layer"
        Entity --> Resolver[Lineweight Resolver]
        Layer --> Resolver
        Block[Block Insert] --> Resolver
        Default[System Default] --> Resolver
        Resolver --> ResolvedLW[Resolved Lineweight mm]
    end
    
    subgraph "Display Layer"
        ResolvedLW --> DisplayMode{Display Mode?}
        DisplayMode -->|Enabled| Scale[Apply Scale Factor]
        DisplayMode -->|Disabled| ThinLine[1px Uniform]
        Scale --> PixelWidth[Pixel Width]
        ThinLine --> PixelWidth
    end
    
    subgraph "Render Layer"
        PixelWidth --> Shader[Line Shader]
        Shader --> GPU[GPU Render]
    end
    
    subgraph "UI Layer"
        Toggle[LW Toggle Button] --> DisplayMode
        Slider[Scale Slider] --> Scale
        LayerPanel[Layer Panel] --> Layer
    end
```

## Components and Interfaces

### 1. Lineweight 枚举类型 (hycad-core-types)

```rust
/// AutoCAD 标准线宽值
/// 特殊值: ByLayer, ByBlock, Default
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Lineweight {
    /// 按图层线宽
    ByLayer,
    /// 按块线宽
    ByBlock,
    /// 系统默认线宽
    Default,
    /// 具体线宽值（毫米）
    Millimeters(f32),
}

impl Lineweight {
    /// AutoCAD 标准线宽值（24种）
    pub const STANDARD_VALUES: [f32; 24] = [
        0.00, 0.05, 0.09, 0.13, 0.15, 0.18, 0.20, 0.25,
        0.30, 0.35, 0.40, 0.50, 0.53, 0.60, 0.70, 0.80,
        0.90, 1.00, 1.06, 1.20, 1.40, 1.58, 2.00, 2.11,
    ];
    
    /// DXF lineweight enum value 到毫米的转换
    pub fn from_dxf_enum(value: i16) -> Self {
        match value {
            -3 => Lineweight::Default,
            -2 => Lineweight::ByBlock,
            -1 => Lineweight::ByLayer,
            0 => Lineweight::Millimeters(0.00),
            5 => Lineweight::Millimeters(0.05),
            9 => Lineweight::Millimeters(0.09),
            13 => Lineweight::Millimeters(0.13),
            15 => Lineweight::Millimeters(0.15),
            18 => Lineweight::Millimeters(0.18),
            20 => Lineweight::Millimeters(0.20),
            25 => Lineweight::Millimeters(0.25),
            30 => Lineweight::Millimeters(0.30),
            35 => Lineweight::Millimeters(0.35),
            40 => Lineweight::Millimeters(0.40),
            50 => Lineweight::Millimeters(0.50),
            53 => Lineweight::Millimeters(0.53),
            60 => Lineweight::Millimeters(0.60),
            70 => Lineweight::Millimeters(0.70),
            80 => Lineweight::Millimeters(0.80),
            90 => Lineweight::Millimeters(0.90),
            100 => Lineweight::Millimeters(1.00),
            106 => Lineweight::Millimeters(1.06),
            120 => Lineweight::Millimeters(1.20),
            140 => Lineweight::Millimeters(1.40),
            158 => Lineweight::Millimeters(1.58),
            200 => Lineweight::Millimeters(2.00),
            211 => Lineweight::Millimeters(2.11),
            _ => Lineweight::Default,
        }
    }
    
    /// 转换为 DXF enum value
    pub fn to_dxf_enum(&self) -> i16 {
        match self {
            Lineweight::Default => -3,
            Lineweight::ByBlock => -2,
            Lineweight::ByLayer => -1,
            Lineweight::Millimeters(mm) => {
                // 找到最接近的标准值
                let scaled = (*mm * 100.0).round() as i16;
                scaled.max(0).min(211)
            }
        }
    }
    
    /// 获取毫米值（需要上下文解析 ByLayer/ByBlock/Default）
    pub fn to_millimeters(&self) -> Option<f32> {
        match self {
            Lineweight::Millimeters(mm) => Some(*mm),
            _ => None, // 需要通过 LineweightResolver 解析
        }
    }
}
```

### 2. Lineweight Resolver (hycad-core)

```rust
/// 线宽解析器 - 处理 ByLayer/ByBlock/Default 继承
pub struct LineweightResolver {
    /// 系统默认线宽（毫米）
    default_lineweight: f32,
    /// 线宽显示模式
    display_enabled: bool,
    /// 线宽显示缩放因子
    display_scale: f32,
}

impl LineweightResolver {
    pub fn new() -> Self {
        Self {
            default_lineweight: 0.25, // AutoCAD 默认值
            display_enabled: true,
            display_scale: 1.0,
        }
    }
    
    /// 解析实体线宽到毫米值
    pub fn resolve(
        &self,
        entity_lineweight: Lineweight,
        layer: Option<&Layer>,
        block_lineweight: Option<f32>,
    ) -> f32 {
        match entity_lineweight {
            Lineweight::Millimeters(mm) => mm,
            Lineweight::ByLayer => {
                layer.map(|l| l.line_weight).unwrap_or(self.default_lineweight)
            }
            Lineweight::ByBlock => {
                block_lineweight.unwrap_or(self.default_lineweight)
            }
            Lineweight::Default => self.default_lineweight,
        }
    }
    
    /// 计算屏幕显示像素宽度
    pub fn to_pixel_width(
        &self,
        lineweight_mm: f32,
        zoom_scale: f32,
        dpi: f32,
    ) -> f32 {
        if !self.display_enabled {
            return 1.0; // 禁用时统一 1 像素
        }
        
        // mm to pixels: mm * (dpi / 25.4) * zoom * display_scale
        let base_pixels = lineweight_mm * (dpi / 25.4) * zoom_scale;
        let scaled = base_pixels * self.display_scale;
        
        // 最小 1 像素，最大 50 像素（防止过粗）
        scaled.max(1.0).min(50.0)
    }
    
    /// 设置显示模式
    pub fn set_display_enabled(&mut self, enabled: bool) {
        self.display_enabled = enabled;
    }
    
    /// 设置显示缩放
    pub fn set_display_scale(&mut self, scale: f32) {
        self.display_scale = scale.clamp(0.5, 3.0);
    }
}
```

### 3. LineStyle 更新 (hycad-core-types)

```rust
/// 更新后的线条样式
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineStyle {
    pub color: Color,
    pub lineweight: Lineweight,  // 改用 Lineweight 枚举
    pub line_type: LineType,
}

impl Default for LineStyle {
    fn default() -> Self {
        Self {
            color: Color::ByLayer,
            lineweight: Lineweight::ByLayer,
            line_type: LineType::Solid,
        }
    }
}
```

### 4. Layer 更新 (hycad-core-types)

```rust
/// 更新后的图层结构
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub color: Color,
    pub line_type: LineType,
    pub lineweight: Lineweight,  // 改用 Lineweight 枚举
    pub transparency: u8,
    pub printable: bool,
}
```

### 5. Display Settings (hycad-app-cloud)

```rust
/// 线宽显示设置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineweightDisplaySettings {
    /// 是否显示线宽
    pub enabled: bool,
    /// 显示缩放因子 (0.5 - 3.0)
    pub scale: f32,
}

impl Default for LineweightDisplaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            scale: 1.0,
        }
    }
}

impl LineweightDisplaySettings {
    /// 从 localStorage 加载
    pub fn load_from_storage() -> Self {
        // 实现从 localStorage 读取
    }
    
    /// 保存到 localStorage
    pub fn save_to_storage(&self) {
        // 实现保存到 localStorage
    }
}
```

### 6. UI Components

#### 6.1 Lineweight Toggle Button (HTML/JS)

```html
<button id="lw-toggle" class="toolbar-btn" title="Toggle Lineweight Display">
    <svg><!-- lineweight icon --></svg>
</button>
```

```javascript
// 线宽显示切换
document.getElementById('lw-toggle').addEventListener('click', () => {
    const enabled = app.toggle_lineweight_display();
    updateButtonState('lw-toggle', enabled);
});
```

#### 6.2 Lineweight Scale Slider

```html
<div class="lw-scale-control">
    <label>Lineweight Scale:</label>
    <input type="range" id="lw-scale" min="0.5" max="3.0" step="0.1" value="1.0">
    <span id="lw-scale-value">1.0x</span>
</div>
```

#### 6.3 Layer Panel Lineweight Dropdown

```html
<select class="layer-lineweight-select">
    <option value="-1">ByLayer</option>
    <option value="-2">ByBlock</option>
    <option value="-3">Default</option>
    <option value="0">0.00 mm</option>
    <option value="5">0.05 mm</option>
    <!-- ... 其他标准值 ... -->
    <option value="211">2.11 mm</option>
</select>
```

## Data Models

### Lineweight 数据流

```
DXF Group Code 370 (i16)
    ↓
Lineweight::from_dxf_enum()
    ↓
Lineweight Enum (ByLayer/ByBlock/Default/Millimeters)
    ↓
LineweightResolver::resolve()
    ↓
Resolved Lineweight (f32 mm)
    ↓
LineweightResolver::to_pixel_width()
    ↓
Pixel Width (f32)
    ↓
GPU Line Shader (width attribute)
```

### 状态管理

```rust
pub struct WebAppState {
    // ... 现有字段 ...
    
    /// 线宽显示设置
    lineweight_settings: LineweightDisplaySettings,
    
    /// 线宽解析器
    lineweight_resolver: LineweightResolver,
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: DXF Lineweight Conversion Round-Trip

*For any* valid DXF lineweight enum value (-3 to 211), converting to Lineweight enum and back to DXF enum should produce the same value (for standard values) or the nearest standard value (for non-standard values).

**Validates: Requirements 1.1**

### Property 2: Lineweight Resolution Consistency

*For any* entity with ByLayer lineweight on any layer, the resolved lineweight value should equal the layer's lineweight value. Similarly, for ByBlock lineweight, the resolved value should equal the block's lineweight, and for Default, it should equal the system default.

**Validates: Requirements 1.3, 1.4, 1.5**

### Property 3: Display Mode Width Calculation

*For any* entity with any lineweight value, when display mode is disabled, the calculated pixel width should be exactly 1.0. When display mode is enabled, the pixel width should be proportional to the lineweight value multiplied by the scale factor.

**Validates: Requirements 2.2, 2.3, 3.2**

### Property 4: Scale Factor Invariant

*For any* entity, applying a lineweight scale factor should only affect the displayed pixel width, not the underlying lineweight data stored in the entity or layer.

**Validates: Requirements 3.3**

### Property 5: Lineweight Display Preference Persistence

*For any* lineweight display setting (enabled/disabled, scale value), saving to storage and then loading should produce the same setting values.

**Validates: Requirements 2.5**

### Property 6: Lineweight Format Display

*For any* lineweight value in millimeters, the formatted display string should correctly represent the value with appropriate precision (2 decimal places for mm values).

**Validates: Requirements 4.4**

## Error Handling

```rust
#[derive(Debug, thiserror::Error)]
pub enum LineweightError {
    #[error("Invalid lineweight value: {0}")]
    InvalidValue(f32),
    
    #[error("Layer not found for ByLayer resolution: {0}")]
    LayerNotFound(String),
    
    #[error("Block not found for ByBlock resolution: {0}")]
    BlockNotFound(String),
    
    #[error("Storage error: {0}")]
    StorageError(String),
}
```

## Testing Strategy

### Dual Testing Approach

本功能采用单元测试和属性测试相结合的方式：

1. **单元测试**: 验证具体示例和边界情况
2. **属性测试**: 验证通用属性在所有输入上成立

### Property-Based Testing

使用 `proptest` 库进行属性测试。每个属性测试配置运行至少 100 次迭代。

```rust
// 属性测试示例
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    // **Feature: lineweight-enhancement, Property 1: DXF Lineweight Conversion Round-Trip**
    #[test]
    fn prop_dxf_lineweight_roundtrip(value in -3i16..=211i16) {
        let lw = Lineweight::from_dxf_enum(value);
        let back = lw.to_dxf_enum();
        // 对于标准值，应该完全相等
        // 对于非标准值，应该是最接近的标准值
        prop_assert!(is_valid_dxf_enum(back));
    }
}
```

### Unit Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_standard_lineweight_values() {
        // 验证所有 24 种标准值都被支持
        assert_eq!(Lineweight::STANDARD_VALUES.len(), 24);
        assert_eq!(Lineweight::STANDARD_VALUES[0], 0.00);
        assert_eq!(Lineweight::STANDARD_VALUES[23], 2.11);
    }
    
    #[test]
    fn test_bylayer_resolution() {
        let resolver = LineweightResolver::new();
        let layer = Layer {
            line_weight: 0.50,
            ..Default::default()
        };
        let resolved = resolver.resolve(
            Lineweight::ByLayer,
            Some(&layer),
            None,
        );
        assert_eq!(resolved, 0.50);
    }
    
    #[test]
    fn test_display_disabled_width() {
        let mut resolver = LineweightResolver::new();
        resolver.set_display_enabled(false);
        let width = resolver.to_pixel_width(2.0, 1.0, 96.0);
        assert_eq!(width, 1.0);
    }
}
```

## Performance Considerations

1. **批处理优化**: 按线宽值分组实体，减少 GPU 状态切换
2. **增量更新**: 线宽显示模式切换时只更新 uniform buffer，不重建几何
3. **缓存解析结果**: 缓存 ByLayer 解析结果，图层变化时失效
4. **GPU 线宽渲染**: 使用 shader 中的 width 属性，避免 CPU 端几何扩展

