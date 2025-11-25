# Design Document: Performance Optimization

## Overview

本设计文档描述 HyCAD 云端 CAD 查看器的极致性能优化架构。目标是将 33MB DXF 文件的加载时间从 17.5 秒降至 3 秒以内，图层切换响应时间从 500ms 降至 16ms（单帧），达到业界最佳 WebGPU CAD 渲染性能。

### 核心优化策略

1. **流式解析** - 替换 dxf-rs 的一次性加载为自定义流式 tokenizer
2. **零拷贝架构** - 图层操作不克隆数据，原地修改状态
3. **GPU 驱动渲染** - 使用 Indirect Draw Commands 和 Compute Shader 剔除
4. **预计算查找表** - 颜色和线宽使用 O(1) 查找表
5. **分层 GPU 缓冲区** - 每图层独立缓冲区，可见性切换无需重建

## Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                        HyCAD Performance Architecture                │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│  ┌──────────────┐    ┌──────────────┐    ┌──────────────────────┐  │
│  │   DXF File   │───▶│  Streaming   │───▶│   Geometry Store     │  │
│  │   (33MB)     │    │   Parser     │    │   (Zero-Copy)        │  │
│  └──────────────┘    └──────────────┘    └──────────────────────┘  │
│                             │                       │               │
│                             ▼                       ▼               │
│                      ┌──────────────┐    ┌──────────────────────┐  │
│                      │   Progress   │    │   Layer Index        │  │
│                      │   Reporter   │    │   (HashMap + Counts) │  │
│                      └──────────────┘    └──────────────────────┘  │
│                                                     │               │
│  ┌──────────────────────────────────────────────────┼───────────┐  │
│  │                    GPU Pipeline                   │           │  │
│  │  ┌──────────────┐    ┌──────────────┐    ┌───────▼────────┐  │  │
│  │  │  Per-Layer   │    │   Indirect   │    │   Visibility   │  │  │
│  │  │  Buffers     │───▶│   Draw Cmds  │◀───│   Bitmask      │  │  │
│  │  └──────────────┘    └──────────────┘    └────────────────┘  │  │
│  │         │                   │                                 │  │
│  │         ▼                   ▼                                 │  │
│  │  ┌──────────────┐    ┌──────────────┐    ┌────────────────┐  │  │
│  │  │   Compute    │───▶│   Render     │───▶│   Framebuffer  │  │  │
│  │  │   Culling    │    │   Pass       │    │   (MSAA)       │  │  │
│  │  └──────────────┘    └──────────────┘    └────────────────┘  │  │
│  └───────────────────────────────────────────────────────────────┘  │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

### 数据流

1. **解析阶段**: DXF 文件 → 流式 Tokenizer → 实体/图层/块 → Geometry Store
2. **索引阶段**: Geometry Store → 空间索引 + 图层索引 + 预计算查找表
3. **GPU 上传**: Geometry Store → Per-Layer GPU Buffers + Indirect Draw Buffer
4. **渲染阶段**: Visibility Bitmask → Indirect Draw → Compute Culling → Render Pass

## Components and Interfaces

### 1. StreamingDxfParser

```rust
/// 流式 DXF 解析器 - 替换 dxf-rs 的一次性加载
pub struct StreamingDxfParser {
    tokenizer: DxfTokenizer,
    entity_buffer: Vec<Entity>,
    layer_index: HashMap<String, LayerIndex>,
    block_cache: LazyBlockCache,
    progress_callback: Option<Box<dyn Fn(ParseProgress)>>,
}

pub struct ParseProgress {
    pub phase: ParsePhase,
    pub bytes_read: usize,
    pub total_bytes: usize,
    pub entities_parsed: usize,
    pub elapsed_ms: f64,
}

pub enum ParsePhase {
    Header,
    Tables,
    Blocks,
    Entities,
    Complete,
}

impl StreamingDxfParser {
    /// 流式解析，每 chunk 处理后 yield 给浏览器
    pub async fn parse_streaming(&mut self, data: &[u8]) -> Result<GeometryData, ParseError>;
    
    /// 设置进度回调
    pub fn set_progress_callback(&mut self, callback: impl Fn(ParseProgress) + 'static);
}
```

### 2. LayerIndex

```rust
/// 高效图层索引 - O(1) 查找，预计算实体数量
pub struct LayerIndex {
    /// 图层名到索引的映射
    name_to_index: HashMap<String, u16>,
    /// 索引到图层数据的映射
    layers: Vec<LayerData>,
    /// 可见性位掩码 (支持最多 64 图层的快速操作)
    visibility_mask: u64,
    /// 锁定位掩码
    lock_mask: u64,
}

pub struct LayerData {
    pub name: String,
    pub color: Color,
    pub lineweight: Lineweight,
    pub entity_count: u32,
    pub entity_range: Range<u32>,  // 实体在数组中的范围
    pub gpu_buffer_offset: u32,    // GPU 缓冲区偏移
    pub gpu_buffer_count: u32,     // GPU 缓冲区实例数
}

impl LayerIndex {
    /// O(1) 图层查找
    pub fn get_layer(&self, name: &str) -> Option<&LayerData>;
    
    /// O(1) 可见性检查
    pub fn is_visible(&self, layer_index: u16) -> bool;
    
    /// O(1) 可见性切换 - 仅修改位掩码
    pub fn toggle_visibility(&mut self, layer_index: u16);
    
    /// 批量切换所有图层
    pub fn toggle_all(&mut self);
}
```

### 3. PerLayerBufferManager

```rust
/// 分层 GPU 缓冲区管理器
pub struct PerLayerBufferManager {
    /// 每图层的线段实例缓冲区
    line_buffers: Vec<LayerBuffer>,
    /// 每图层的圆形实例缓冲区
    circle_buffers: Vec<LayerBuffer>,
    /// Indirect Draw 命令缓冲区
    indirect_buffer: wgpu::Buffer,
    /// 可见性 Uniform 缓冲区
    visibility_uniform: wgpu::Buffer,
}

pub struct LayerBuffer {
    pub buffer: wgpu::Buffer,
    pub instance_count: u32,
    pub byte_offset: u64,
}

impl PerLayerBufferManager {
    /// 初始化时构建所有图层缓冲区（一次性）
    pub fn build_from_geometry(&mut self, device: &wgpu::Device, geometry: &GeometryData);
    
    /// 可见性变化时仅更新 Indirect Draw 命令
    pub fn update_visibility(&mut self, queue: &wgpu::Queue, visibility_mask: u64);
    
    /// 获取渲染所需的绑定组
    pub fn get_bind_groups(&self) -> &[wgpu::BindGroup];
}
```

### 4. ColorLineweightLUT

```rust
/// 预计算颜色和线宽查找表
pub struct ColorLineweightLUT {
    /// ACI 颜色索引到 RGBA 的查找表 (256 entries)
    aci_to_rgba: [u32; 256],
    /// 图层颜色查找表 (按图层索引)
    layer_colors: Vec<u32>,
    /// 图层线宽查找表 (按图层索引)
    layer_lineweights: Vec<f32>,
    /// GPU 纹理形式的查找表
    lut_texture: wgpu::Texture,
}

impl ColorLineweightLUT {
    /// 从图层数据构建查找表
    pub fn build_from_layers(device: &wgpu::Device, layers: &[LayerData]) -> Self;
    
    /// O(1) 颜色解析
    pub fn resolve_color(&self, color: &Color, layer_index: u16) -> u32;
    
    /// O(1) 线宽解析
    pub fn resolve_lineweight(&self, lineweight: &Lineweight, layer_index: u16) -> f32;
}
```

### 5. ComputeCuller

```rust
/// GPU Compute Shader 视锥剔除
pub struct ComputeCuller {
    pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    /// 输入: 所有实体的包围盒
    bounds_buffer: wgpu::Buffer,
    /// 输出: 可见实体索引
    visible_indices_buffer: wgpu::Buffer,
    /// 输出: 可见实体数量
    count_buffer: wgpu::Buffer,
}

impl ComputeCuller {
    /// 执行 GPU 剔除
    pub fn cull(&self, encoder: &mut wgpu::CommandEncoder, view_frustum: &ViewFrustum);
    
    /// 获取剔除后的 Indirect Draw 参数
    pub fn get_indirect_buffer(&self) -> &wgpu::Buffer;
}
```

## Data Models

### GeometryStore (零拷贝优化)

```rust
/// 零拷贝几何数据存储
pub struct GeometryStore {
    /// 实体数据 - 按图层排序存储
    entities: Vec<Entity>,
    /// 图层索引
    layer_index: LayerIndex,
    /// 块定义 - 懒加载
    blocks: LazyBlockCache,
    /// 边界框
    bounds: BoundingBox,
    /// 脏标记
    dirty_flags: DirtyFlags,
}

bitflags! {
    pub struct DirtyFlags: u32 {
        const NONE = 0;
        const VISIBILITY = 1 << 0;
        const GEOMETRY = 1 << 1;
        const COLORS = 1 << 2;
        const SPATIAL_INDEX = 1 << 3;
    }
}

impl GeometryStore {
    /// 切换图层可见性 - 仅设置脏标记，不克隆数据
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) {
        if let Some(idx) = self.layer_index.name_to_index.get(layer_name) {
            self.layer_index.toggle_visibility(*idx);
            self.dirty_flags |= DirtyFlags::VISIBILITY;
        }
    }
    
    /// 获取可见性掩码 - 用于 GPU Uniform
    pub fn visibility_mask(&self) -> u64 {
        self.layer_index.visibility_mask
    }
}
```

### IndirectDrawCommand

```rust
/// WebGPU Indirect Draw 命令结构
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct IndirectDrawCommand {
    pub vertex_count: u32,
    pub instance_count: u32,  // 设为 0 隐藏图层
    pub first_vertex: u32,
    pub first_instance: u32,
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Parsing Performance Bound

*For any* DXF file of size S bytes, the streaming parser SHALL complete parsing within `max(3000, S / 10000)` milliseconds, ensuring large files parse proportionally fast.

**Validates: Requirements 1.1, 7.1**

### Property 2: Parsing Memory Bound

*For any* DXF file of size S bytes, peak memory usage during parsing SHALL remain below `1.5 * S` bytes, ensuring streaming parsing effectiveness.

**Validates: Requirements 1.2, 7.1**

### Property 3: Lazy Block Evaluation

*For any* DXF file with blocks, block entity expansion SHALL NOT occur until the block is first rendered or queried, and memory for unexpanded blocks SHALL remain minimal.

**Validates: Requirements 1.4**

### Property 4: Layer Index O(1) Lookup

*For any* geometry with N layers, layer lookup by name SHALL complete in constant time regardless of N, verified by measuring lookup time for varying layer counts.

**Validates: Requirements 2.1, 2.4**

### Property 5: Pre-computed Entity Counts

*For any* parsed geometry, entity counts per layer SHALL be available immediately after parsing without additional traversal, verified by checking counts are populated during parse.

**Validates: Requirements 2.3**

### Property 6: Single Layer Visibility Toggle Performance

*For any* geometry with up to 100,000 entities, toggling a single layer's visibility SHALL complete within 16 milliseconds (one frame at 60fps).

**Validates: Requirements 3.1**

### Property 7: Batch Layer Visibility Toggle Performance

*For any* geometry with up to 100,000 entities and up to 64 layers, toggling all layers' visibility SHALL complete within 50 milliseconds.

**Validates: Requirements 3.2**

### Property 8: Zero-Copy Visibility Toggle

*For any* visibility toggle operation, the Geometry_Data structure SHALL NOT be cloned, verified by checking that no new allocations occur during toggle.

**Validates: Requirements 3.4, 4.1**

### Property 9: Spatial Index Preservation

*For any* visibility toggle operation, the Spatial_Index structure SHALL remain unchanged, verified by comparing index state before and after toggle.

**Validates: Requirements 3.5**

### Property 10: Visibility-Only GPU Update

*For any* visibility toggle operation, only the visibility uniform buffer SHALL be updated, not vertex or instance buffers, verified by tracking buffer write operations.

**Validates: Requirements 3.6, 4.4**

### Property 11: Per-Layer Buffer Persistence

*For any* geometry loaded once, per-layer GPU buffers SHALL persist across multiple frames and visibility changes without recreation, verified by tracking buffer creation count.

**Validates: Requirements 4.2, 4.3, 6.1**

### Property 12: Incremental Spatial Index Update

*For any* entity addition or removal, only affected spatial index nodes SHALL be updated, not the entire index, verified by tracking node update count.

**Validates: Requirements 4.5**

### Property 13: Rendering Frame Rate

*For any* geometry with up to 100,000 entities during pan/zoom interaction, frame rate SHALL remain at or above 60 fps, verified by measuring frame times.

**Validates: Requirements 5.1**

### Property 14: LOD Level Transitions

*For any* zoom level change, LOD level SHALL adjust appropriately and transitions SHALL be seamless (no visible popping), verified by checking LOD state matches zoom.

**Validates: Requirements 5.3**

### Property 15: Instanced Draw Call Count

*For any* geometry with L visible layers, the number of draw calls for lines SHALL equal L (one per layer), verified by counting draw calls.

**Validates: Requirements 5.4**

### Property 16: Pre-computed Lookup Tables

*For any* color or lineweight resolution, the lookup SHALL use pre-computed tables with O(1) access, verified by measuring resolution time.

**Validates: Requirements 6.4, 6.5**

### Property 17: Resource Cleanup

*For any* file close operation, all GPU buffers SHALL be released within one frame, verified by checking buffer count drops to zero.

**Validates: Requirements 7.3**

### Property 18: Progress Reporting Frequency

*For any* parsing operation longer than 200ms, progress callbacks SHALL be invoked at least every 100ms, verified by measuring callback intervals.

**Validates: Requirements 8.1**

### Property 19: Performance Metrics Availability

*For any* rendering frame, frame time, draw call count, and visible entity count metrics SHALL be available for query.

**Validates: Requirements 8.3**

### Property 20: Automatic Quality Degradation

*For any* sustained frame rate below 30fps for more than 500ms, quality settings SHALL be automatically reduced, verified by checking quality state after performance drop.

**Validates: Requirements 8.4**

## Error Handling

### 解析错误

```rust
pub enum ParseError {
    /// 文件格式无效
    InvalidFormat { offset: usize, expected: &'static str },
    /// 内存不足
    OutOfMemory { required: usize, available: usize },
    /// 解析超时
    Timeout { elapsed_ms: u64, limit_ms: u64 },
    /// 实体数量超限
    EntityLimitExceeded { count: usize, limit: usize },
}
```

### GPU 错误

```rust
pub enum GpuError {
    /// 缓冲区创建失败
    BufferCreationFailed { size: u64, reason: String },
    /// 着色器编译失败
    ShaderCompilationFailed { stage: &'static str, error: String },
    /// 设备丢失
    DeviceLost,
    /// 内存不足
    OutOfMemory,
}
```

### 错误恢复策略

1. **解析错误**: 跳过损坏实体，继续解析，记录警告
2. **GPU 内存不足**: 降低 LOD 级别，释放缓存，重试
3. **设备丢失**: 重新初始化 GPU 上下文，重建缓冲区
4. **性能降级**: 自动降低 MSAA、禁用阴影、简化几何

## Testing Strategy

### 单元测试

1. **StreamingDxfParser**: 测试各种 DXF 文件格式的解析正确性
2. **LayerIndex**: 测试 O(1) 查找、可见性位掩码操作
3. **ColorLineweightLUT**: 测试查找表构建和查询正确性
4. **IndirectDrawCommand**: 测试命令结构的正确性

### 属性测试 (Property-Based Testing)

使用 `proptest` 库进行属性测试：

1. **解析性能属性**: 生成随机大小的 DXF 数据，验证解析时间在界限内
2. **内存使用属性**: 监控解析过程中的内存分配，验证峰值在界限内
3. **可见性切换属性**: 生成随机图层配置，验证切换时间和零拷贝
4. **渲染性能属性**: 生成随机几何数据，验证帧率在界限内

### 集成测试

1. **端到端加载测试**: 使用真实 DXF 文件测试完整加载流程
2. **交互性能测试**: 模拟用户平移/缩放操作，测量帧率
3. **内存压力测试**: 加载多个大文件，验证内存管理

### 性能基准测试

```rust
#[bench]
fn bench_parse_33mb_dxf(b: &mut Bencher) {
    let data = include_bytes!("../test_data/桥面板荷载测试.dxf");
    b.iter(|| {
        let parser = StreamingDxfParser::new();
        parser.parse_bytes(data).unwrap()
    });
}

#[bench]
fn bench_toggle_layer_visibility(b: &mut Bencher) {
    let geometry = load_test_geometry();
    let mut store = GeometryStore::from(geometry);
    b.iter(|| {
        store.toggle_layer_visibility("钢板实线");
    });
}
```
