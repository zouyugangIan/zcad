# Design Document: WebGPU Advanced Optimization

## Overview

本设计文档描述HyCAD WebGPU渲染引擎的高级性能优化架构。通过GPU驱动渲染、Compute Shader几何生成、持久化缓冲区等技术，实现百万级CAD实体的60fps流畅渲染。

核心优化策略：
1. **GPU驱动渲染** - 将视锥剔除和绘制决策移到GPU端
2. **Compute Shader几何生成** - 在GPU端并行生成Arc/Spline细分顶点
3. **持久化缓冲区** - 减少CPU-GPU数据传输，只更新脏区域
4. **间接绘制** - 使用`draw_indexed_indirect`减少draw call开销
5. **内存布局优化** - 16字节对齐、颜色打包、缓存友好布局

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        HyCAD Renderer                           │
├─────────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │ Geometry    │  │ GPU Culling │  │ Indirect Draw           │  │
│  │ Upload      │──│ System      │──│ System                  │  │
│  └─────────────┘  └─────────────┘  └─────────────────────────┘  │
│         │                │                      │               │
│         ▼                ▼                      ▼               │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                    GPU Buffers                              ││
│  │  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌────────────────┐ ││
│  │  │Instance  │ │AABB      │ │Visibility│ │Indirect Draw   │ ││
│  │  │Buffer    │ │Buffer    │ │Buffer    │ │Command Buffer  │ ││
│  │  └──────────┘ └──────────┘ └──────────┘ └────────────────┘ ││
│  └─────────────────────────────────────────────────────────────┘│
│         │                │                      │               │
│         ▼                ▼                      ▼               │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                  Compute Shaders                            ││
│  │  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  ││
│  │  │Frustum Cull  │  │Arc Tessellate│  │Visibility Update │  ││
│  │  │Shader        │  │Shader        │  │Shader            │  ││
│  │  └──────────────┘  └──────────────┘  └──────────────────┘  ││
│  └─────────────────────────────────────────────────────────────┘│
│         │                                       │               │
│         ▼                                       ▼               │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                  Render Pipeline                            ││
│  │  draw_indexed_indirect(indirect_buffer, 0)                  ││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
```

## Components and Interfaces

### 1. GpuCullingSystem

GPU端视锥剔除系统，使用Compute Shader执行AABB-视锥相交测试。

```rust
pub struct GpuCullingSystem {
    /// Compute pipeline for frustum culling
    cull_pipeline: wgpu::ComputePipeline,
    /// AABB buffer (read-only, all instance bounds)
    aabb_buffer: wgpu::Buffer,
    /// Visibility output buffer (write, 1 bit per instance)
    visibility_buffer: wgpu::Buffer,
    /// Indirect draw command buffer (write)
    indirect_buffer: wgpu::Buffer,
    /// View frustum uniform buffer
    frustum_uniform: wgpu::Buffer,
    /// Bind group for compute shader
    bind_group: wgpu::BindGroup,
    /// Number of instances
    instance_count: u32,
}

impl GpuCullingSystem {
    /// Create a new GPU culling system
    pub fn new(device: &wgpu::Device, max_instances: u32) -> Self;
    
    /// Update AABB data for all instances
    pub fn update_aabbs(&mut self, queue: &wgpu::Queue, aabbs: &[AABB]);
    
    /// Update view frustum planes
    pub fn update_frustum(&mut self, queue: &wgpu::Queue, frustum: &ViewFrustum);
    
    /// Execute culling compute pass
    pub fn cull(&self, encoder: &mut wgpu::CommandEncoder);
    
    /// Get indirect draw buffer for rendering
    pub fn indirect_buffer(&self) -> &wgpu::Buffer;
}
```

### 2. GpuTessellationSystem

GPU端几何细分系统，使用Compute Shader生成Arc/Spline的线段顶点。

```rust
pub struct GpuTessellationSystem {
    /// Compute pipeline for arc tessellation
    arc_tessellate_pipeline: wgpu::ComputePipeline,
    /// Arc parameters buffer (center, radius, start_angle, end_angle, color)
    arc_params_buffer: wgpu::Buffer,
    /// Output line instances buffer
    line_output_buffer: wgpu::Buffer,
    /// Tessellation config uniform (segments per arc based on zoom)
    config_uniform: wgpu::Buffer,
    /// Bind group
    bind_group: wgpu::BindGroup,
    /// Number of arcs
    arc_count: u32,
}

impl GpuTessellationSystem {
    /// Create a new GPU tessellation system
    pub fn new(device: &wgpu::Device, max_arcs: u32, max_segments_per_arc: u32) -> Self;
    
    /// Upload arc parameters
    pub fn update_arcs(&mut self, queue: &wgpu::Queue, arcs: &[ArcParams]);
    
    /// Update tessellation config based on zoom level
    pub fn update_config(&mut self, queue: &wgpu::Queue, zoom_level: f32);
    
    /// Execute tessellation compute pass
    pub fn tessellate(&self, encoder: &mut wgpu::CommandEncoder);
    
    /// Get output line buffer for rendering
    pub fn line_buffer(&self) -> &wgpu::Buffer;
}
```

### 3. PersistentBufferManager

持久化缓冲区管理器，追踪脏区域并只更新变化的数据。

```rust
pub struct PersistentBufferManager {
    /// Staging buffer (CPU-visible, persistent mapped)
    staging_buffer: wgpu::Buffer,
    /// GPU buffer (device-local, fast access)
    gpu_buffer: wgpu::Buffer,
    /// Dirty regions to update
    dirty_regions: Vec<DirtyRegion>,
    /// Buffer capacity in bytes
    capacity: u64,
    /// Current used size
    used_size: u64,
}

#[derive(Clone, Copy)]
pub struct DirtyRegion {
    pub offset: u64,
    pub size: u64,
}

impl PersistentBufferManager {
    /// Create a new persistent buffer manager
    pub fn new(device: &wgpu::Device, capacity: u64) -> Self;
    
    /// Mark a region as dirty
    pub fn mark_dirty(&mut self, offset: u64, size: u64);
    
    /// Write data to staging buffer and mark dirty
    pub fn write(&mut self, offset: u64, data: &[u8]);
    
    /// Merge adjacent dirty regions
    pub fn merge_dirty_regions(&mut self);
    
    /// Flush dirty regions to GPU buffer
    pub fn flush(&mut self, encoder: &mut wgpu::CommandEncoder);
    
    /// Get GPU buffer for rendering
    pub fn gpu_buffer(&self) -> &wgpu::Buffer;
}
```

### 4. IndirectDrawSystem

间接绘制命令系统，管理GPU生成的绘制参数。

```rust
pub struct IndirectDrawSystem {
    /// Indirect draw command buffer
    indirect_buffer: wgpu::Buffer,
    /// Instance count buffer (atomic counter)
    count_buffer: wgpu::Buffer,
    /// Max draw commands
    max_draws: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DrawIndexedIndirectArgs {
    pub index_count: u32,
    pub instance_count: u32,
    pub first_index: u32,
    pub base_vertex: i32,
    pub first_instance: u32,
}

impl IndirectDrawSystem {
    /// Create a new indirect draw system
    pub fn new(device: &wgpu::Device, max_draws: u32) -> Self;
    
    /// Reset draw commands for new frame
    pub fn reset(&mut self, encoder: &mut wgpu::CommandEncoder);
    
    /// Get indirect buffer for draw_indexed_indirect
    pub fn indirect_buffer(&self) -> &wgpu::Buffer;
}
```

### 5. RenderBundleCache

渲染命令缓存系统，复用未变化图层的渲染命令。

```rust
pub struct RenderBundleCache {
    /// Cached render bundles per layer
    bundles: HashMap<String, CachedBundle>,
    /// Bundle encoder descriptor
    bundle_desc: wgpu::RenderBundleEncoderDescriptor<'static>,
}

struct CachedBundle {
    bundle: wgpu::RenderBundle,
    version: u64,
    instance_range: Range<u32>,
}

impl RenderBundleCache {
    /// Create a new render bundle cache
    pub fn new(format: wgpu::TextureFormat) -> Self;
    
    /// Get or create bundle for layer
    pub fn get_or_create(
        &mut self,
        device: &wgpu::Device,
        layer_name: &str,
        version: u64,
        create_fn: impl FnOnce(&mut wgpu::RenderBundleEncoder),
    ) -> &wgpu::RenderBundle;
    
    /// Invalidate bundle for layer
    pub fn invalidate(&mut self, layer_name: &str);
    
    /// Clear all cached bundles
    pub fn clear(&mut self);
}
```

### 6. LargeCoordinatePrecisionSystem

大坐标精度系统，解决大型图纸中的浮点精度问题。

```rust
pub struct LargeCoordinatePrecisionSystem {
    /// World origin offset (for RTE - Relative To Eye)
    world_origin: [f64; 2],
    /// Precision mode
    precision_mode: PrecisionMode,
    /// Coordinate range of current geometry
    coordinate_range: CoordinateRange,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PrecisionMode {
    /// Standard f32 precision (coordinates < 1e5)
    Standard,
    /// High precision with RTE (coordinates >= 1e5)
    HighPrecision,
    /// Double precision fallback (coordinates >= 1e7)
    DoublePrecision,
}

#[derive(Clone, Copy)]
pub struct CoordinateRange {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl LargeCoordinatePrecisionSystem {
    /// Create a new precision system
    pub fn new() -> Self;
    
    /// Analyze geometry and determine precision mode
    pub fn analyze_geometry(&mut self, bounds: &BoundingBox);
    
    /// Get world origin for RTE rendering
    pub fn world_origin(&self) -> [f64; 2];
    
    /// Transform coordinates to relative coordinates
    pub fn to_relative(&self, point: [f64; 2]) -> [f32; 2];
    
    /// Get current precision mode
    pub fn precision_mode(&self) -> PrecisionMode;
    
    /// Check if high precision culling is needed
    pub fn needs_high_precision_culling(&self) -> bool;
}
```

### 7. HighPrecisionFrustumCuller

高精度视锥剔除器，使用双精度计算避免大坐标裁剪错误。

```rust
pub struct HighPrecisionFrustumCuller {
    /// Frustum planes in double precision
    planes: [[f64; 4]; 4],
    /// World origin for RTE
    world_origin: [f64; 2],
}

impl HighPrecisionFrustumCuller {
    /// Create from view transform with double precision
    pub fn from_view_transform(
        transform: &ViewTransform,
        viewport: (u32, u32),
        world_origin: [f64; 2],
    ) -> Self;
    
    /// Test AABB intersection with high precision
    pub fn intersects_aabb(&self, aabb: &AABB, aabb_origin: [f64; 2]) -> bool;
    
    /// Batch cull with high precision (CPU fallback)
    pub fn cull_batch(&self, aabbs: &[AABB], origins: &[[f64; 2]]) -> Vec<bool>;
}
```

### 8. AdaptiveQualitySystem

自适应质量系统，根据帧时间动态调整渲染质量。

```rust
pub struct AdaptiveQualitySystem {
    /// Frame time history (ring buffer)
    frame_times: VecDeque<f32>,
    /// Current quality level (0.0 - 1.0)
    quality_level: f32,
    /// Target frame time (16.67ms for 60fps)
    target_frame_time: f32,
    /// GPU capabilities
    gpu_tier: GpuTier,
}

#[derive(Clone, Copy, PartialEq)]
pub enum GpuTier {
    Low,    // Integrated GPU, mobile
    Medium, // Mid-range discrete GPU
    High,   // High-end GPU
}

impl AdaptiveQualitySystem {
    /// Create a new adaptive quality system
    pub fn new(gpu_tier: GpuTier) -> Self;
    
    /// Record frame time
    pub fn record_frame_time(&mut self, frame_time_ms: f32);
    
    /// Get current quality level
    pub fn quality_level(&self) -> f32;
    
    /// Get recommended tessellation segments
    pub fn tessellation_segments(&self) -> u32;
    
    /// Check if feature should be enabled
    pub fn is_feature_enabled(&self, feature: &str) -> bool;
}
```

## Data Models

### AABB (Axis-Aligned Bounding Box)

```rust
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AABB {
    pub min: [f32; 2],
    pub max: [f32; 2],
}
```

### ArcParams

```rust
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ArcParams {
    pub center: [f32; 2],
    pub radius: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color: u32,  // Packed RGBA8
    pub width: f32,
    pub _padding: f32,
}
```

### PackedLineInstance (优化内存布局)

```rust
#[repr(C, align(16))]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PackedLineInstance {
    pub start: [f32; 2],      // 8 bytes
    pub end: [f32; 2],        // 8 bytes
    pub color: u32,           // 4 bytes (packed RGBA8)
    pub width: f32,           // 4 bytes
    pub layer_id: u16,        // 2 bytes
    pub flags: u16,           // 2 bytes
    // Total: 28 bytes, padded to 32 bytes
    pub _padding: [f32; 1],
}
```

### ViewFrustum

```rust
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ViewFrustum {
    /// Frustum planes: left, right, bottom, top (ax + by + c = 0)
    pub planes: [[f32; 4]; 4],
}
```



## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Based on the prework analysis, the following correctness properties have been identified:

### Property 1: GPU Culling Consistency

*For any* view frustum and set of AABBs, the GPU culling result should match the CPU reference implementation - an instance is visible if and only if its AABB intersects the view frustum.

**Validates: Requirements 1.2, 1.3**

### Property 2: Visible Instance Index Correctness

*For any* culling operation, the output visibility buffer should contain exactly the indices of instances whose AABBs intersect the view frustum, with no duplicates and no missing entries.

**Validates: Requirements 1.3**

### Property 3: Arc Tessellation Consistency

*For any* arc parameters (center, radius, start_angle, end_angle), the GPU-generated line segments should approximate the arc within a maximum error tolerance proportional to the pixel size.

**Validates: Requirements 2.2, 2.3**

### Property 4: Adaptive Tessellation Segments

*For any* zoom level, the number of tessellation segments should be within the range [min_segments, max_segments] and should increase monotonically with zoom level.

**Validates: Requirements 2.5**

### Property 5: Dirty Region Coverage

*For any* sequence of buffer modifications, the union of dirty regions should completely cover all modified bytes, ensuring no data is lost during flush.

**Validates: Requirements 3.2, 3.3**

### Property 6: Adjacent Dirty Region Merging

*For any* two dirty regions where (region1.offset + region1.size >= region2.offset), the merge operation should produce a single region covering both, reducing transfer count.

**Validates: Requirements 3.5**

### Property 7: Indirect Draw Parameter Correctness

*For any* GPU culling result, the indirect draw command buffer should contain valid draw parameters where instance_count equals the number of visible instances.

**Validates: Requirements 4.2**

### Property 8: Layer Visibility Update Correctness

*For any* layer visibility change, the indirect draw commands should be updated to include/exclude the affected layer's instances without affecting other layers.

**Validates: Requirements 4.4**

### Property 9: Memory Alignment Invariant

*For any* instance data structure, the size should be a multiple of 16 bytes to ensure optimal GPU memory access patterns.

**Validates: Requirements 5.1**

### Property 10: Color Packing Round-Trip

*For any* RGBA color (r, g, b, a) where each component is in [0, 255], packing to u32 and unpacking should return the original color values.

**Validates: Requirements 5.2**

### Property 11: Layer Buffer Contiguity

*For any* layer, all instances belonging to that layer should be stored contiguously in the instance buffer, enabling efficient range-based rendering.

**Validates: Requirements 5.3**

### Property 12: Render Bundle Per Layer

*For any* set of visible layers, the render bundle cache should contain exactly one bundle per layer, and each bundle should be valid for rendering.

**Validates: Requirements 6.2**

### Property 13: Render Bundle Reuse

*For any* layer whose content has not changed (same version), the cached render bundle should be reused without re-encoding.

**Validates: Requirements 6.3**

### Property 14: Draw Order Preservation

*For any* set of layers with defined z-order, the merged command buffer should preserve the correct drawing order (back-to-front for transparency).

**Validates: Requirements 6.5**

### Property 15: Adaptive Quality Response - High Frame Time

*For any* frame time exceeding 16ms, the adaptive system should decrease the quality level, resulting in fewer tessellation segments.

**Validates: Requirements 8.2**

### Property 16: Adaptive Quality Response - Low Frame Time

*For any* frame time below 8ms, the adaptive system should increase the quality level, allowing more tessellation segments.

**Validates: Requirements 8.3**

### Property 17: GPU Tier Feature Gating

*For any* GPU tier classification, advanced features (GPU culling, compute tessellation) should only be enabled on Medium or High tier GPUs.

**Validates: Requirements 9.4**

### Property 18: Large Coordinate Precision Mode Selection

*For any* geometry with coordinate range, the precision mode should be Standard for range < 1e5, HighPrecision for range >= 1e5, and DoublePrecision for range >= 1e7.

**Validates: Requirements 8.1, 8.5**

### Property 19: RTE Coordinate Transformation Accuracy

*For any* world coordinate and world origin, transforming to relative coordinates and back should preserve the original coordinate within f32 epsilon relative to the origin.

**Validates: Requirements 8.3**

### Property 20: High Precision Culling Consistency

*For any* large coordinate AABB and view frustum, the high precision culler should produce the same visibility result as a reference double-precision implementation.

**Validates: Requirements 8.2, 8.4**

### Property 21: No Entity Loss on Zoom

*For any* zoom level within valid range, all entities that were visible at the previous zoom level and are still within the view bounds should remain visible.

**Validates: Requirements 8.2**

## Error Handling

### GPU Resource Errors

1. **Buffer Creation Failure**: If GPU buffer creation fails due to memory limits, fall back to smaller buffers with chunked rendering.

2. **Compute Shader Compilation Failure**: If compute shaders fail to compile (unsupported features), fall back to CPU-based culling and tessellation.

3. **Indirect Draw Not Supported**: If the GPU doesn't support indirect draw, fall back to traditional draw calls with CPU-side instance counting.

### Runtime Errors

1. **Buffer Overflow**: If instance count exceeds buffer capacity, dynamically resize buffers with 1.5x growth factor.

2. **Dirty Region Overflow**: If too many dirty regions accumulate, force a full buffer update.

3. **Frame Time Spike**: If frame time exceeds 100ms, immediately reduce quality to minimum and gradually recover.

### Recovery Strategies

```rust
pub enum FallbackMode {
    /// Full GPU-driven rendering (default)
    GpuDriven,
    /// CPU culling, GPU rendering
    HybridCulling,
    /// CPU culling and tessellation, GPU rendering
    CpuGeometry,
    /// Fully CPU-based (emergency fallback)
    CpuFallback,
}

impl CadRenderer {
    fn select_fallback_mode(&self) -> FallbackMode {
        if !self.supports_compute_shaders() {
            return FallbackMode::CpuGeometry;
        }
        if !self.supports_indirect_draw() {
            return FallbackMode::HybridCulling;
        }
        FallbackMode::GpuDriven
    }
}
```

## Testing Strategy

### Dual Testing Approach

本项目采用单元测试和属性测试相结合的方式：

- **单元测试**: 验证特定示例和边界情况
- **属性测试**: 验证通用属性在所有输入上成立

### Property-Based Testing Framework

使用 `proptest` crate 进行属性测试，每个属性测试运行至少100次迭代。

```toml
[dev-dependencies]
proptest = "1.4"
```

### Test Categories

#### 1. GPU Culling Tests

```rust
// Unit test: specific frustum and AABB
#[test]
fn test_aabb_inside_frustum_is_visible() {
    let frustum = ViewFrustum::from_bounds(-10.0, 10.0, -10.0, 10.0);
    let aabb = AABB { min: [0.0, 0.0], max: [1.0, 1.0] };
    assert!(frustum.intersects(&aabb));
}

// Property test: GPU matches CPU
// **Feature: webgpu-advanced-optimization, Property 1: GPU Culling Consistency**
proptest! {
    #[test]
    fn prop_gpu_culling_matches_cpu(
        frustum in arb_frustum(),
        aabbs in prop::collection::vec(arb_aabb(), 1..1000)
    ) {
        let cpu_result = cpu_cull(&frustum, &aabbs);
        let gpu_result = gpu_cull(&frustum, &aabbs);
        prop_assert_eq!(cpu_result, gpu_result);
    }
}
```

#### 2. Tessellation Tests

```rust
// **Feature: webgpu-advanced-optimization, Property 3: Arc Tessellation Consistency**
proptest! {
    #[test]
    fn prop_arc_tessellation_within_tolerance(
        arc in arb_arc_params(),
        zoom in 0.001f32..1000.0
    ) {
        let segments = tessellate_arc(&arc, zoom);
        let max_error = compute_max_error(&arc, &segments);
        let pixel_size = 1.0 / zoom;
        prop_assert!(max_error < pixel_size * 0.5);
    }
}
```

#### 3. Buffer Management Tests

```rust
// **Feature: webgpu-advanced-optimization, Property 5: Dirty Region Coverage**
proptest! {
    #[test]
    fn prop_dirty_regions_cover_all_writes(
        writes in prop::collection::vec((0u64..1000, 1u64..100), 1..50)
    ) {
        let mut manager = PersistentBufferManager::new_test(1000);
        for (offset, size) in &writes {
            manager.mark_dirty(*offset, *size);
        }
        let dirty = manager.get_dirty_regions();
        for (offset, size) in &writes {
            prop_assert!(is_covered_by(&dirty, *offset, *size));
        }
    }
}
```

#### 4. Color Packing Tests

```rust
// **Feature: webgpu-advanced-optimization, Property 10: Color Packing Round-Trip**
proptest! {
    #[test]
    fn prop_color_pack_unpack_roundtrip(
        r in 0u8..=255,
        g in 0u8..=255,
        b in 0u8..=255,
        a in 0u8..=255
    ) {
        let packed = pack_rgba8(r, g, b, a);
        let (r2, g2, b2, a2) = unpack_rgba8(packed);
        prop_assert_eq!((r, g, b, a), (r2, g2, b2, a2));
    }
}
```

#### 5. Adaptive Quality Tests

```rust
// **Feature: webgpu-advanced-optimization, Property 15: Adaptive Quality Response - High Frame Time**
proptest! {
    #[test]
    fn prop_quality_decreases_on_high_frame_time(
        initial_quality in 0.1f32..1.0,
        frame_time in 17.0f32..100.0
    ) {
        let mut system = AdaptiveQualitySystem::new_with_quality(initial_quality);
        system.record_frame_time(frame_time);
        prop_assert!(system.quality_level() < initial_quality);
    }
}
```

### Integration Tests

```rust
#[test]
fn test_full_gpu_driven_pipeline() {
    // Create test geometry
    let geometry = create_test_geometry(10000);
    
    // Initialize GPU systems
    let culling = GpuCullingSystem::new(&device, 10000);
    let tessellation = GpuTessellationSystem::new(&device, 1000, 32);
    let indirect = IndirectDrawSystem::new(&device, 10);
    
    // Execute pipeline
    let mut encoder = device.create_command_encoder(&Default::default());
    culling.cull(&mut encoder);
    tessellation.tessellate(&mut encoder);
    
    // Verify results
    let visible_count = read_indirect_count(&device, &queue, &indirect);
    assert!(visible_count > 0);
    assert!(visible_count <= 10000);
}
```

### Performance Benchmarks

```rust
#[bench]
fn bench_gpu_culling_1m_instances(b: &mut Bencher) {
    let culling = GpuCullingSystem::new(&device, 1_000_000);
    // ... setup ...
    b.iter(|| {
        let mut encoder = device.create_command_encoder(&Default::default());
        culling.cull(&mut encoder);
        queue.submit(std::iter::once(encoder.finish()));
        device.poll(wgpu::Maintain::Wait);
    });
}
```
