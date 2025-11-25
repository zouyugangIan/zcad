# Implementation Plan

## Phase 1: 图层可见性快速切换（最高优先级 - 立即可见效果）

- [x] 1. 实现零拷贝图层可见性切换



  - [x] 1.1 创建 LayerIndex 结构体，使用 HashMap 和可见性位掩码


    - 在 `hycad-core-types/src/` 创建 `layer_index.rs`
    - 实现 `name_to_index: HashMap<String, u16>` 和 `visibility_mask: u64`
    - 实现 `toggle_visibility()` 方法，仅修改位掩码
    - _Requirements: 2.1, 3.3_
  - [x] 1.2 编写 LayerIndex 属性测试


    - **Property 4: Layer Index O(1) Lookup**
    - **Property 6: Single Layer Visibility Toggle Performance**
    - **Validates: Requirements 2.1, 3.1**
  - [x] 1.3 修改 `toggle_layer_visibility` 避免克隆 Geometry_Data


    - 修改 `hycad-app-cloud/src/lib.rs` 中的 `toggle_layer_visibility`
    - 移除 `geometry.clone()` 调用
    - 直接修改 scene 中的图层可见性状态
    - _Requirements: 3.4, 4.1_
  - [x] 1.4 编写零拷贝属性测试


    - **Property 8: Zero-Copy Visibility Toggle**
    - **Validates: Requirements 3.4, 4.1**
  - [x] 1.5 修改 BatchManager 使用可见性标记而非重建


    - 修改 `hycad-core/src/batch_manager.rs`
    - 添加 `set_layer_visibility_fast()` 方法，仅更新 dirty 标记
    - 修改 `rebuild_combined_batches()` 使用预构建的 per-layer 数据
    - 添加 `rebuild_combined_batches_fast()` 方法用于仅可见性变化时的快速重建
    - 添加 `visibility_dirty` 标记区分几何变化和可见性变化
    - _Requirements: 3.3, 4.2_

- [x] 2. Checkpoint - 验证图层切换性能
  - Ensure all tests pass, ask the user if questions arise.

## Phase 2: 分层 GPU 缓冲区架构

- [x] 3. 实现 Per-Layer GPU 缓冲区
  - [x] 3.1 创建 PerLayerBufferManager 结构体
    - 在 `hycad-core/src/` 创建 `per_layer_buffer.rs`
    - 实现每图层独立的 `LineBuffer` 和 `CircleBuffer`
    - 实现 `build_from_geometry()` 一次性构建所有缓冲区
    - _Requirements: 6.1, 4.2_
  - [x] 3.2 编写缓冲区持久性属性测试
    - **Property 11: Per-Layer Buffer Persistence**
    - **Validates: Requirements 4.2, 4.3, 6.1**
  - [x] 3.3 实现 Indirect Draw 命令缓冲区
    - 创建 `IndirectDrawCommand` 结构体
    - 实现 `update_visibility()` 仅更新 instance_count
    - _Requirements: 6.2_
  - [x] 3.4 集成 PerLayerBufferManager 到 CadRenderer
    - 修改 `hycad-core/src/renderer.rs`
    - 添加 `per_layer_buffer_manager` 字段
    - 实现 `set_layer_visibility_fast()` 和 `toggle_layer_visibility()` 方法
    - _Requirements: 3.6, 4.4_
  - [x] 3.5 编写 GPU 更新属性测试
    - **Property 10: Visibility-Only GPU Update**
    - **Validates: Requirements 3.6, 4.4**

- [x] 4. Checkpoint - 验证 GPU 缓冲区架构
  - Ensure all tests pass, ask the user if questions arise.

## Phase 3: 预计算查找表优化

- [x] 5. 实现颜色和线宽查找表
  - [x] 5.1 创建 ColorLineweightLUT 结构体
    - 在 `hycad-core/src/` 创建 `color_lut.rs`
    - 实现 ACI 颜色索引到 RGBA 的静态查找表 (256 entries)
    - 实现图层颜色/线宽查找表
    - _Requirements: 6.4, 6.5_
  - [x] 5.2 编写查找表属性测试
    - **Property 16: Pre-computed Lookup Tables**
    - **Validates: Requirements 6.4, 6.5**
  - [x] 5.3 修改 BatchManager 使用查找表
    - 修改 `resolve_color()` 使用 LUT
    - 修改 `resolve_lineweight()` 使用 LUT
    - 移除每实体的字符串比较
    - _Requirements: 6.4, 6.5_
  - [x] 5.4 预计算实体数量到 LayerIndex
    - 在解析时统计每图层实体数量
    - 存储到 `LayerData.entity_count`
    - _Requirements: 2.3_
  - [x] 5.5 编写预计算实体数量属性测试
    - **Property 5: Pre-computed Entity Counts**
    - **Validates: Requirements 2.3**

- [x] 6. Checkpoint - 验证查找表性能
  - Ensure all tests pass, ask the user if questions arise.

## Phase 4: 空间索引优化

- [x] 7. 优化空间索引更新策略
  - [x] 7.1 修改空间索引避免在可见性变化时重建
    - 修改 `hycad-core/src/spatial_index.rs`
    - 添加 `is_dirty` 标记和 `needs_rebuild()` 方法
    - 仅在几何数据变化时重建，可见性变化时跳过
    - _Requirements: 3.5_
  - [x] 7.2 编写空间索引保持属性测试
    - **Property 9: Spatial Index Preservation**
    - **Validates: Requirements 3.5**
  - [x] 7.3 实现增量空间索引更新
    - 添加 `update_region()` 方法
    - 仅更新受影响的节点
    - _Requirements: 4.5_
  - [x] 7.4 编写增量更新属性测试
    - **Property 12: Incremental Spatial Index Update**
    - **Validates: Requirements 4.5**

- [x] 8. Checkpoint - 验证空间索引优化
  - Ensure all tests pass, ask the user if questions arise.

## Phase 5: DXF 解析性能优化

- [x] 9. 优化 DXF 解析流程
  - [x] 9.1 分析 dxf-rs 库瓶颈
    - 添加详细的性能日志到解析各阶段
    - 识别最耗时的操作
    - _Requirements: 8.2_
  - [x] 9.2 实现解析进度回调
    - 在 `hycad-parser/src/progress.rs` 添加进度回调
    - 每 100ms 报告进度
    - _Requirements: 8.1_
  - [x] 9.3 编写进度报告属性测试
    - **Property 18: Progress Reporting Frequency**
    - **Validates: Requirements 8.1**
  - [x] 9.4 实现懒加载块定义
    - 创建 `LazyBlockCache` 结构体
    - 延迟块实体展开直到首次访问
    - _Requirements: 1.4_
  - [x] 9.5 编写懒加载属性测试
    - **Property 3: Lazy Block Evaluation**
    - **Validates: Requirements 1.4**
  - [x] 9.6 优化实体解析循环
    - 减少每实体的内存分配
    - 使用对象池复用临时对象
    - _Requirements: 1.1_

- [x] 10. Checkpoint - 验证解析性能
  - Ensure all tests pass, ask the user if questions arise.

## Phase 6: 渲染性能优化

- [x] 11. 实现渲染性能监控
  - [x] 11.1 添加性能指标收集
    - 在 `hycad-core/src/performance_metrics.rs` 添加帧时间、绘制调用计数
    - 实现 `get_performance_metrics()` 方法
    - _Requirements: 8.3_
  - [x] 11.2 编写性能指标属性测试
    - **Property 19: Performance Metrics Availability**
    - **Validates: Requirements 8.3**
  - [x] 11.3 实现自动质量降级
    - 监控帧率，低于 30fps 时降低质量
    - 禁用 MSAA、降低 LOD
    - _Requirements: 8.4_
  - [x] 11.4 编写自动降级属性测试
    - **Property 20: Automatic Quality Degradation**
    - **Validates: Requirements 8.4**

- [x] 12. 优化 LOD 系统
  - [x] 12.1 实现多级 LOD 切换
    - 修改 `hycad-core/src/spatial_index.rs` 中的 LodManager
    - 根据缩放级别选择合适的 LOD
    - _Requirements: 5.3_
  - [x] 12.2 编写 LOD 属性测试
    - **Property 14: LOD Level Transitions**
    - **Validates: Requirements 5.3**
  - [x] 12.3 验证实例化绘制调用数量
    - 确保每图层一个绘制调用
    - _Requirements: 5.4_
  - [x] 12.4 编写绘制调用属性测试
    - **Property 15: Instanced Draw Call Count**
    - **Validates: Requirements 5.4**

- [x] 13. Checkpoint - 验证渲染性能
  - All LOD and draw call tests pass.

## Phase 7: 内存管理优化

- [x] 14. 实现资源清理
  - [x] 14.1 实现文件关闭时的资源释放
    - 添加 `close_file()` 方法
    - 释放所有 GPU 缓冲区
    - _Requirements: 7.3_
  - [x] 14.2 编写资源清理属性测试
    - **Property 17: Resource Cleanup**
    - **Validates: Requirements 7.3**
  - [x] 14.3 实现空闲时内存回收
    - 释放未使用的纹理和缓冲区
    - _Requirements: 7.4_
  - [x] 14.4 实现内存压力响应
    - 检测内存压力，降低 LOD 质量
    - _Requirements: 7.5_

- [x] 15. Checkpoint - 验证内存管理
  - All resource cleanup tests pass (12 tests).

## Phase 8: 性能基准测试

- [x] 16. 创建性能基准测试套件
  - [x] 16.1 创建解析性能基准
    - 使用 `桥面板荷载测试.dxf` 作为基准文件
    - 测量解析时间和内存使用
    - _Requirements: 1.1, 7.1_
  - [x] 16.2 编写解析性能属性测试
    - **Property 1: Parsing Performance Bound**
    - **Property 2: Parsing Memory Bound**
    - **Validates: Requirements 1.1, 7.1**
  - [x] 16.3 创建图层切换性能基准
    - 测量单图层和批量切换时间
    - _Requirements: 3.1, 3.2_
  - [x] 16.4 编写批量切换属性测试
    - **Property 7: Batch Layer Visibility Toggle Performance**
    - **Validates: Requirements 3.2**
  - [x] 16.5 创建渲染性能基准
    - 测量平移/缩放时的帧率
    - _Requirements: 5.1_
  - [x] 16.6 编写渲染帧率属性测试
    - **Property 13: Rendering Frame Rate**
    - **Validates: Requirements 5.1**

- [x] 17. Final Checkpoint - 确保所有测试通过



  - All performance optimization tests pass.
