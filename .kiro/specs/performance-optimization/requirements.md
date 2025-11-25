# Requirements Document

## Introduction

本文档定义了 HyCAD 云端 CAD 查看器的极致性能优化需求。基于对 `桥面板荷载测试.dxf` (33MB, 39915 实体, 4670 块, 16 图层) 文件的深度性能分析，发现以下关键瓶颈：

1. **DXF 解析耗时过长** - 17.5 秒（占总加载时间 94%），主要在 `dxf::Drawing::load`
2. **图层切换操作卡顿** - 每次切换约 500ms，批量操作导致约 8 秒卡顿
3. **几何数据重复克隆** - 切换图层时克隆整个 Geometry_Data 结构
4. **空间索引重复重建** - 图层可见性变化时不必要地重建空间索引 (302ms)
5. **批处理完全重建** - 每次变化都遍历所有 39915 个实体重新批处理 (125ms)

目标：达到业界最佳 WebGPU CAD 渲染性能，与 AutoCAD Web、Onshape 等专业工具对标。

## Glossary

- **DXF_Parser**: 负责解析 DXF 文件格式并转换为内部几何数据结构的组件
- **Streaming_Parser**: 流式解析器，边读取边解析，避免一次性加载整个文件到内存
- **Batch_Manager**: 管理渲染批次，将实体按图层和类型分组以优化 GPU 渲染的组件
- **Spatial_Index**: 空间索引结构（R-tree 或 BVH），用于快速查询视口内可见实体
- **Layer_Visibility**: 图层可见性状态，控制该图层上的实体是否被渲染
- **Geometry_Data**: 包含所有实体、图层和块定义的完整几何数据结构
- **Incremental_Update**: 仅更新变化部分而非重建整个数据结构的更新策略
- **GPU_Instancing**: GPU 实例化渲染技术，用单次绘制调用渲染多个相似几何体
- **Frustum_Culling**: 视锥剔除，跳过视口外不可见实体的渲染
- **LOD**: Level of Detail，根据缩放级别简化几何体以提高渲染性能
- **Dirty_Flag**: 脏标记机制，标记需要更新的数据以避免不必要的重计算
- **Zero_Copy**: 零拷贝技术，避免数据在内存中的重复复制

## Requirements

### Requirement 1: DXF 文件极速解析

**User Story:** As a CAD user, I want to load large DXF files as fast as possible, so that I can start working immediately without waiting.

#### Acceptance Criteria

1. WHEN the DXF_Parser parses a 33MB DXF file THEN the system SHALL complete parsing within 3 seconds on a modern browser with WebAssembly
2. WHEN the DXF_Parser parses a file THEN the system SHALL use a custom streaming parser instead of loading the entire file into memory first
3. WHEN parsing DXF entities THEN the system SHALL use parallel processing where the browser supports Web Workers
4. WHEN parsing blocks THEN the system SHALL use lazy evaluation to defer block expansion until needed
5. IF the dxf-rs library is the bottleneck THEN the system SHALL implement a custom optimized DXF tokenizer for the critical path

### Requirement 2: 图层解析优化

**User Story:** As a CAD user, I want layer information to be parsed efficiently, so that layer operations are responsive.

#### Acceptance Criteria

1. WHEN parsing layers THEN the system SHALL build a layer index HashMap in a single pass with O(1) lookup
2. WHEN parsing entities THEN the system SHALL assign layer references by index rather than string comparison
3. WHEN layer data is parsed THEN the system SHALL pre-compute entity counts per layer during initial parsing
4. WHEN layer properties are accessed THEN the system SHALL use cached values without re-traversing entities

### Requirement 3: 图层可见性即时切换

**User Story:** As a CAD user, I want to toggle layer visibility instantly, so that I can quickly focus on specific parts of the drawing.

#### Acceptance Criteria

1. WHEN a user toggles a single layer visibility THEN the system SHALL update the display within 16 milliseconds (single frame at 60fps)
2. WHEN a user toggles all layers visibility THEN the system SHALL update the display within 50 milliseconds
3. WHEN layer visibility changes THEN the Batch_Manager SHALL use a visibility bitmask instead of rebuilding batches
4. WHEN layer visibility changes THEN the system SHALL NOT clone the Geometry_Data structure
5. WHEN layer visibility changes THEN the system SHALL NOT rebuild the Spatial_Index
6. WHEN layer visibility changes THEN the system SHALL only update the GPU uniform buffer containing visibility flags

### Requirement 4: 零拷贝增量更新架构

**User Story:** As a developer, I want the rendering system to use zero-copy incremental updates, so that minor changes have minimal performance impact.

#### Acceptance Criteria

1. WHEN layer visibility changes THEN the system SHALL modify visibility state in-place without data cloning
2. WHEN the Batch_Manager receives a visibility change THEN the system SHALL use pre-built per-layer GPU buffers and skip/include them in the render pass
3. WHEN geometry data is unchanged THEN the system SHALL reuse existing GPU buffers with zero re-upload
4. WHEN only layer properties change THEN the system SHALL update only the affected uniform buffer bindings
5. WHEN entities are added or removed THEN the system SHALL use a dirty region mechanism to update only affected spatial index nodes

### Requirement 5: WebGPU 极限渲染性能

**User Story:** As a CAD user, I want the smoothest possible panning and zooming experience, so that I can navigate large drawings effortlessly.

#### Acceptance Criteria

1. WHILE the user is panning or zooming THEN the system SHALL maintain at least 60 frames per second for drawings under 100,000 entities
2. WHEN rendering a frame THEN the system SHALL use GPU-based frustum culling via compute shaders where supported
3. WHEN the zoom level changes THEN the system SHALL apply multi-level LOD with seamless transitions
4. WHEN rendering lines THEN the system SHALL use a single instanced draw call per layer with GPU instancing
5. WHEN rendering circles THEN the system SHALL use SDF (Signed Distance Field) rendering for resolution-independent quality
6. WHEN the viewport contains more than 50,000 visible entities THEN the system SHALL use tile-based deferred rendering

### Requirement 6: 批处理管理器优化

**User Story:** As a developer, I want the batch manager to be highly optimized, so that geometry updates are fast.

#### Acceptance Criteria

1. WHEN geometry is first loaded THEN the Batch_Manager SHALL build per-layer GPU buffers that persist until geometry changes
2. WHEN layer visibility changes THEN the Batch_Manager SHALL use indirect draw commands to skip invisible layers without CPU intervention
3. WHEN batching entities THEN the system SHALL use SIMD-optimized loops for vertex transformation
4. WHEN resolving colors THEN the system SHALL use a pre-computed color lookup table instead of per-entity resolution
5. WHEN resolving lineweights THEN the system SHALL use a pre-computed lineweight lookup table indexed by layer

### Requirement 7: 内存使用优化

**User Story:** As a user with limited system resources, I want the application to use memory efficiently, so that I can work with large files without browser crashes.

#### Acceptance Criteria

1. WHEN loading a DXF file THEN the system SHALL use streaming parsing to keep peak memory below 1.5x file size
2. WHEN geometry is batched THEN the system SHALL use interleaved vertex buffers to improve GPU cache efficiency
3. WHEN a file is closed THEN the system SHALL release all GPU buffers within one frame
4. WHEN the application is idle THEN the system SHALL release unused texture atlases and temporary buffers
5. WHEN memory pressure is detected THEN the system SHALL reduce LOD quality to free GPU memory

### Requirement 8: 解析进度与性能监控

**User Story:** As a user and developer, I want detailed performance feedback, so that I can understand and optimize loading times.

#### Acceptance Criteria

1. WHEN parsing a DXF file THEN the system SHALL report progress every 100 milliseconds with phase and percentage
2. WHEN parsing is complete THEN the system SHALL log detailed timing breakdown for each phase
3. WHEN rendering THEN the system SHALL track and expose frame time, draw call count, and GPU memory usage
4. WHEN performance degrades below 30fps THEN the system SHALL automatically reduce quality settings
5. WHEN the user requests THEN the system SHALL display a real-time performance overlay showing FPS, entity count, and memory usage
