# WASM 云 CAD 性能瓶颈诊断（现状排查）

> 范围：`hycad-app-cloud`（Web/WASM 入口 + 交互事件）、`hycad-core`（渲染与批处理）。
> 目标：在**不削减任何功能**的前提下，找出“拖动/缩放卡顿”的关键瓶颈，并给出优化方向。

> 复核状态（2026-02）：WASM 主线 `W0-W8` 已闭环；rkyv 主线 `R0-R8` 同步完成。
> 当前关注点从“功能落地”转为“指标守护”：持续用基线脚本与预算门禁压制回退。

---

## P0 级（直接导致拖动/缩放明显卡顿）

### 1) （已修复）交互事件里 **同步 render**，绕开 RAF 合帧
- **证据（修复前）**
  - `hycad-app-cloud/src/lib.rs`：`pan() / zoom() / handle_wheel_event()` 内部曾直接调用 `self.render()`。
  - `hycad-app-cloud/index.html`：`overlay.onmousemove` / `onwheel` 曾按事件频率直接触发渲染调用。
- **影响**
  - 鼠标移动/滚轮事件频率往往高于 60Hz（触控板可达 120~240Hz）。
  - 每个事件都触发一次完整 WebGPU render，导致**主线程阻塞 + 帧间抖动**。
  - 事件驱动渲染本来存在（`app.needs_render()` + RAF），但被“同步 render”破坏了节奏。
- **建议方向（不减少功能）**
  - **移除 WASM 内部的直接 `render()`**：只设置 dirty/状态，由 RAF 循环统一渲染（功能不变，调度方式改变）。
  - JS 侧**合并输入**（累计 dx/dy、缩放因子），**每帧只提交一次**（体验更流畅）。
- **当前进展**
  - 已将输入与渲染解耦：WASM 内不再同步 render，前端合帧提交。
  - 已升级为按需 RAF 调度：仅在 dirty 或有待处理输入时续帧，空闲时停止调度。

---

### 2) （已修复）每帧执行 **线/圆 CPU Cull**，但结果被丢弃
- **证据（修复前）**
  - `hycad-core/src/renderer.rs`：每次 `render()` 曾调用 `batch_manager.cull_to_bounds()`，随后只使用文本结果。
  - `hycad-core/src/batch_manager.rs`：`cull_to_bounds()` 会先对 **Line/Circle 全量遍历 + 分配 Vec**，再处理 Text。
- **影响**
  - **O(N) 的 CPU 遍历**发生在每帧渲染，即使当前只需要文本可见性。
  - 对大图纸（大量线段）造成**每帧 CPU 负载飙升**，拖动卡顿明显。
- **建议方向（不减少功能）**
  - 拆分为 `cull_texts_to_bounds()`，仅对 Text 扫描；线/圆继续由 GPU 视口裁剪。
  - 若没有文字可见层，直接跳过文本 cull（零开销）。
- **当前进展**
  - 已新增 `cull_texts_to_bounds()` 并在 render 中仅做文本 cull。

---

### 3) （已修复）GPU 文本渲染 **每帧重建布局 + 清理 Atlas**
- **证据（修复前）**
  - `hycad-core/src/text_renderer_gpu.rs`：
    - `render()` 每次都调用 `prepare_text()`，为每个 Text 重新建 `Buffer`、重新 `shape`。
    - `atlas.trim()` 每帧调用，导致字形缓存失效/抖动。
- **影响**
  - 文本多时每帧 CPU 端重排版（shaping）成本很高。
  - 频繁 trim 破坏缓存，**GPU/CPU 双端反复重建**。
  - 拖动视图时，大量文本持续重算，导致明显掉帧。
- **建议方向（不减少功能）**
  - **文本布局缓存**：按实体 ID/内容/样式缓存 `Buffer` 与 glyph（功能全保留，成本移到增量更新）。
  - 仅在内容/样式变化时重排版；缩放时只更新 `scale` 或阈值触发。
  - `atlas.trim()` 改为 **按需**（例如内存压力或 N 帧后），避免每帧重建。
- **当前进展**
  - 已加入 `TextLayoutCache`（布局缓存）并将 `atlas.trim()` 调整为周期性节流。
  - 已输出文本缓存命中/重建统计，便于观察优化效果。

### 3.1) （已修复）打开图纸后缩放，文字在部分视锥下消失
- **现象**
  - 打开图纸后，某些缩放级别文字完全不可见；需要继续调整视锥大小才“突然出现”。
- **根因（旧实现）**
  - `TextLayoutCache::prepare_texts()` 曾在 `real_font_size < min_font_size` 时直接返回 `None`，导致小字号文本被硬裁剪。
  - 文本 cull 只按当前视锥做紧裁剪，在边缘缩放时容易出现“忽隐忽现”感。
- **修复方案（高标准）**
  - 引入 `TextRenderParams { scale, alpha }`，将“可见性策略”与“布局缓存”解耦。
  - 新增最小可视字号策略：即使真实屏幕字号很小，仍以 `min_visible_font_size` 保证可见，同时按真实字号平滑衰减透明度，避免噪点感。
  - 文本 cull 增加屏幕像素到世界坐标的动态 padding，降低边缘抖动与跳变。
- **当前进展**
  - `hycad-core/src/text_layout_cache.rs`：已实现最小可视字号 + 透明度平滑策略，并新增 `keeps_tiny_text_visible_with_min_screen_size` 测试。
  - `hycad-core/src/text_renderer_gpu.rs`：按 `TextRenderParams` 渲染，颜色 alpha 与可见性策略联动。
  - `hycad-core/src/text_renderer_gpu.rs`：对极小字号启用屏幕网格去重（cell-based de-dup），避免缩小时文字过密导致过绘与杂讯。
  - `hycad-core/src/renderer.rs`：文本裁剪改为带 `TEXT_CULL_SCREEN_PADDING_PX` 的扩展视锥。

---

## P1 级（会明显放大卡顿或放大加载成本）

### 4) （已修复）缩放每步触发全量 buffer rebuild（阈值 10%）
- **证据**
  - `hycad-core/src/renderer.rs::set_view_transform()`：`scale_ratio > 1.1` 时会标记延迟重建（历史上是直接 `update_buffers()`）。
  - `hycad-app-cloud/src/lib.rs::handle_wheel_event()`：默认缩放因子 `1.0 - delta_y*0.001`，常见滚轮 `delta_y≈100` => **0.9**（>10%）。
- **影响**
  - 每次滚轮事件都触发 **全量几何批处理 + buffer 更新**。
  - 对大图纸缩放时出现明显“顿挫”。
- **建议方向（不减少功能）**
  - 降低单次缩放步长 / 累积缩放因子后再触发 buffer rebuild（效果不变，减少重算频率）。
  - 提高阈值（如 1.3 或更高），或引入**稳定后再重建**策略（交互时流畅，停下来立刻补齐细节）。
- **当前进展**
  - 已加入“稳定后重建”延迟机制，缩放时延后重算，停稳后一次性回填高质量。

---

### 5) （已修复）大量 clone/分配：批次数据每次更新都复制
- **证据**
  - `hycad-core/src/batch_manager.rs`：`get_line_instances()` / `get_circle_instances()` 直接 `clone()`。
  - `hycad-core/src/renderer.rs::update_buffers()`：多处创建新 Vec（`processed_lines`, `processed_circles`）。
- **影响**
  - 全量拷贝对大图纸会产生明显内存带宽消耗。
  - 在缩放引发 `update_buffers()` 时尤其明显。
- **建议方向（不减少功能）**
  - 使用 slice / 只读引用 + GPU buffer 直接写入。
  - 引入可复用缓冲区（避免每次新分配）。
- **当前进展**
  - 渲染主路径已切换为引用读取：`BatchManager::get_line_and_circle_instances_ref()`。
  - `CadRenderer::update_buffers()` 已使用 `line_instance_scratch/circle_instance_scratch/triangle_instance_scratch` 复用缓冲，避免每次重建临时 Vec。
  - `BatchManager` 已提供 `update_from_geometry_store()` 入口，避免额外的中间复制层。

---

### 5.1) （已修复）缩放锚点未闭环：`zoom_at_point` 曾忽略鼠标点
- **证据（修复前）**
  - `hycad-core-types/src/lib.rs` 中 `ViewTransform::zoom_at_point(factor, _point)` 仅调用 `self.zoom(factor)`，未使用 `_point`。
- **影响**
  - 滚轮缩放虽然“看起来”围绕鼠标位置，但数学上并未保持锚点稳定。
  - 高频缩放时会出现轻微“漂移感”，影响 CAD 精细操作体验。
- **建议方向（不减少功能）**
  - 按“屏幕点不动”约束实现锚点缩放：缩放前后将同一屏幕坐标反算世界坐标并修正平移。
  - 为 `screen_to_world/world_to_screen` 与 `zoom_at_point` 增加互逆性测试（误差阈值）。
- **当前进展**
  - 已实现 world-anchor 缩放闭环，并补充锚点稳定性单元测试。

---

## P2 级（小但可叠加的开销）

### 6) （已修复）每帧小对象分配（view uniform / cull vec）
- **证据**
  - `hycad-core/src/renderer.rs::update_view_uniform()`：每次 render 创建 `Vec<f32>`。
  - `batch_manager.cull_to_bounds()`：每帧新建 `Vec`（即使只用 text）。
- **影响**
  - 在 WASM 上频繁分配会增加 allocator 压力，叠加掉帧。
- **建议方向（不减少功能）**
  - `update_view_uniform` 改用固定数组 `[f32; 40]`。
  - 复用 cull 结果缓冲（持久 Vec，clear 不释放）。
- **当前进展**
  - `renderer::build_view_uniform_data()` 已使用固定数组 `[f32; 40]`，不再每帧分配 `Vec<f32>`。
  - 文本裁剪路径已使用 `cull_texts_to_bounds_into(..., &mut text_cull_buffer)`，并复用 `text_cull_buffer`。

---

### 7) （已修复）高频日志（wheel / render）影响主线程
- **证据**
  - `hycad-app-cloud/index.html`：`onwheel` 每次事件 `console.log`。
  - `hycad-core/src/renderer.rs`：部分日志在 render 循环中周期性输出。
- **影响**
  - 控制台日志在浏览器中非常昂贵，尤其是高频事件。
- **建议方向（不减少功能）**
  - 引入 `debug` 开关，生产环境禁用高频日志。
- **当前进展**
  - 前端 wheel 日志走 `debugLog()`，默认 `DEBUG_LOG=false`。
  - WASM 渲染诊断日志由 `ENABLE_RENDER_DIAGNOSTIC_LOGS` 总开关控制，默认关闭。

---

## 快速验证建议（不削减功能）
1. 运行构建与测试基线：`cargo check -p hycad-app-cloud && cargo check -p hycad-core && cargo test -p hycad-core-types`。
2. 产出性能基线：`scripts/run_perf_baseline.sh test_view_fit.dxf 5`。
3. 做预算校验：`python3 scripts/check_perf_budget.py <baseline.json> <candidate.json> 10`（默认允许 10% 回退）。
4. 浏览器侧验证：长时间 idle 下 RAF 停摆、滚轮缩放锚点稳定、文本缓存命中率与重建次数符合预期。

---

## 面向“超越 AutoCAD”的优化方向（功能不减，体验更强）
1. **输入合帧 + 交互优先级**：将高频输入合并为每帧一次，保证 60/120Hz 稳定响应。
2. **GPU 主导渲染**：启用/完善 GPU-driven（indirect draw + GPU culling），CPU 只提交最小参数。
3. **持久缓冲 + 增量更新**：已有 `PersistentBufferManager`，进一步做到“只改动的实体更新”。
4. **渲染 Bundle 缓存**：按 layer/视图缓存 render bundles，减少指令重建。
5. **文本系统升级**：布局缓存 + atlas 复用 + 逐帧增量刷新，保持文本质量但消除重排版抖动。
6. **渐进式细节**：交互中保持完整功能与形态，停下后**快速补齐高精度**（质量提升而非功能削减）。
7. **解析/几何处理并行化**：DXF 解析、批处理/线型生成迁移到 Web Worker 或 wasm 线程。

---

## 组件级加速方案（rkyv / rayon / tokio 的价值与落点）
> 目标：不删功能，降低 CPU/IO 成本、提升大图纸与协作体验。

### rkyv（零拷贝序列化）
- **提升点**：极大降低序列化/反序列化开销与内存峰值；适合大图纸与增量数据传输。
- **落点**：
  - `GeometryData` / `GeometryDelta` 的二进制快照与增量帧（替代 JSON/serde）。
  - 协作通道（客户端/服务端）传输 delta 帧，带宽与 CPU 明显降低。
  - 离线缓存（IndexedDB/LocalStorage 二进制），冷启动秒级恢复。
- **注意**：需做 schema 版本化与 `validation`（安全与兼容性）。
- **现有基础**：
  - `hycad-core-types/src/geometry.rs` 已提供 `GeometryData/GeometryDelta` 的 rkyv 编解码与校验。
  - `hycad-core-types/src/geometry_store.rs` 已提供 `AlignedBytes/GeometryStore`、`ensure_owned()` 与外部 payload 上限校验复用。
  - `hycad-app-cloud/src/lib.rs` 已有 `load_geometry_rkyv()` / `parse_dxf_bytes_rkyv()` 入口。
#### rkyv 落地任务（优先级顺序）
1. **（已完成）数据版本头（Schema Header）**
   - 定义 `SnapshotHeader { magic, version, flags, checksum }`。
   - 版本升级保留向后兼容读取路径；旧版走 serde 兜底。
2. **（已完成）快照/增量 API**
   - 新增 `serialize_snapshot()/deserialize_snapshot()` 与 `serialize_delta()/deserialize_delta()`。
   - 默认走 rkyv，失败时回退 serde；记录统计（命中/回退次数）。
3. **（已完成）持久化与协作链路**
   - `storage_engine`：IndexedDB 存二进制快照与增量队列。
   - `collaboration_bridge`：增量帧走二进制通道（WASM/Server 共用）。
4. **（已完成）安全与验证**
   - 开启 `bytecheck` 验证；对外部输入强制校验与 size 限制。
   - 外部边界统一到加载/存储链路，并补齐异常输入防护。
5. **（已完成）可观测与回归基线**
   - 记录序列化耗时、CPU 占用、峰值内存、快照大小。
   - 以典型大图纸（≥10 万实体）做基线对比。
#### rkyv 验收指标
- 大图纸保存/加载 CPU 时间降低 ≥60%。
- 协作增量帧带宽下降 ≥50%。
- 冷启动恢复时间降低 ≥50%。
#### rkyv 关联模块
- `hycad-core-types/src/geometry.rs`：二进制快照/增量帧编解码基础。
- `hycad-commands/src/storage_engine.rs`：快照与增量持久化。
- `hycad-app-cloud/src/collaboration_bridge.rs`：协作二进制通道。
- `hycad-app-cloud/src/network_client.rs`：网络传输与重试。
#### rkyv 性能瓶颈与最佳改进（建议优先）
- **最关键瓶颈**：若每次都 `deserialize` 成 owned 结构，拷贝/分配会吞掉 rkyv 的收益。
- **最佳改进**：
  - 只读路径直接使用 `Archived` 视图参与渲染/索引构建；需要编辑的实体才转换为 owned。
  - 按 layer/空间块分片快照，支持局部加载与局部写回，避免单个大快照的内存峰值。
  - 增量帧 + 周期性 keyframe（按时间或大小阈值），避免 delta 链过长导致重放变慢。
  - 只在外部输入边界做一次 `bytecheck`，内部缓存不重复校验。
  - 复用序列化缓冲（如 `AlignedVec` 或可复用 Vec），减少频繁分配。
  - 当带宽成为瓶颈时再引入轻量压缩（如 LZ4），避免 CPU 反噬。

### rayon（CPU 并行化）
- **提升点**：批处理/曲线细分/索引构建等 CPU 密集任务并行化，显著缩短加载时间与卡顿窗口。
- **落点**：
  - `BatchManager::update_from_geometry` 分阶段并行。
  - Tessellation（arc/spline/hatch）并行。
  - Spatial index 构建/查询并行化。
- **注意**：Web 端需要 wasm threads（COOP/COEP + SharedArrayBuffer）；否则改用 Web Worker。
- **现有基础**：
  - `hycad-parser/src/dxf_parser.rs` 已在 `parallel` feature 下使用 rayon。
  - `hycad-core/src/geometry_processor.rs` 已支持 `rayon` feature 的并行处理。
#### rayon 落地任务（优先级顺序）
1. **并行分段策略**
   - 将几何处理拆为「解析/批处理/索引」三阶段；仅 CPU 密集段并行。
2. **BatchManager 并行化**
   - 按 layer / entity chunk 并行生成 instances。
   - 合并结果时使用预分配缓冲，避免全量 clone。
3. **曲线细分并行化**
   - Arc/Spline/Hatch tessellation 使用 `par_iter`/chunk 方式。
   - 保留单线程路径（WASM 无 threads 时自动回退）。
4. **索引并行构建**
   - Spatial index / BVH 构建支持并行。
5. **WASM 线程与 Worker 路径**
   - Web: 优先 wasm threads（COOP/COEP），否则降级为 Worker 任务队列。
   - 桌面: rayon 默认开启。
#### rayon 验收指标
- 大图纸初次加载时间下降 ≥40%。
- REGEN/批处理阶段 CPU 峰值下降 ≥30%。
- 交互中阻塞帧（>16ms）次数下降 ≥50%。
#### rayon 关联模块
- `hycad-core/src/batch_manager.rs`：按 layer/entity 分块并行生成 instances。
- `hycad-core/src/lyon_tessellator.rs`：曲线细分并行化。
- `hycad-core/src/spatial_index.rs`：索引构建并行化。
- `hycad-parser/src/dxf_parser.rs`：并行解析路径的基线对比。
#### rayon 性能瓶颈与最佳改进（大图纸收益最大）
- **最关键瓶颈**：任务过小/锁竞争会让并行化收益被调度开销抵消。
- **最佳改进**：
  - 设置并行阈值（实体数/曲线段数 < 阈值走单线程），并使用 `par_chunks` 或 `with_min_len` 控制粒度。
  - 按 layer 或空间块并行，线程内使用预分配缓冲，最终拼接避免全量 clone。
  - 避免共享锁；采用“每线程本地收集 + reduce 合并”的模式。
  - 解析→细分→批处理→索引四阶段独立并行，避免相互阻塞；必要时用 `rayon::scope` 管理生命周期。
  - Web 端：优先 wasm threads（COOP/COEP），无线程时降级 Worker 任务队列，保证渲染线程不阻塞。

### tokio（异步 IO / 协作 / 流式加载）
- **提升点**：网络/协作/大文件加载全异步，避免阻塞渲染线程；支持“边加载边显示”。
- **落点**：
  - `network_client` / `collaboration_bridge` 全异步化。
  - 大文件流式加载 + Progressive Loading。
  - 协作心跳/重连/后台同步稳定性提升。
- **注意**：wasm 端 tokio 是单线程 runtime，CPU 密集任务仍需 worker/threads。
#### tokio 落地任务（优先级顺序）
1. **异步网络与重试**
   - `network_client` 统一异步接口，支持超时、退避、断线重连。
2. **协作通道异步化**
   - `collaboration_bridge` 采用异步流式收发，增量帧与状态同步拆通道。
3. **渐进式加载**
   - `progressive_loader` 支持分片加载与中断恢复。
4. **背压与取消**
   - 交互优先级高于后台同步，取消过期任务，避免拖拽卡顿。
5. **端到端观测**
   - 记录 RTT、重连次数、任务排队长度与队列耗时。
#### tokio 验收指标
- 协作掉线恢复时间下降 ≥50%。
- 大文件加载期间主线程掉帧（>16ms）次数下降 ≥50%。
- 背景同步对交互帧率影响可忽略（<5%）。
#### tokio 关联模块
- `hycad-app-cloud/src/network_client.rs`：网络请求与重连。
- `hycad-app-cloud/src/collaboration_bridge.rs`：协作同步通道。
- `hycad-app-cloud/src/progressive_loader.rs`：流式加载入口。
- `hycad-collaboration-server/src/server.rs`：服务端异步协作链路。
#### tokio 性能瓶颈与最佳改进（交互稳定性关键）
- **最关键瓶颈**：任务爆炸与缺乏背压会让异步“变相排队”，拖慢主交互链路。
- **最佳改进**：
  - 使用 `Semaphore`/`FuturesUnordered` 控制并发上限，避免无界 `spawn`。
  - 引入 `CancellationToken`/`AbortHandle`，视图更新或用户新操作时主动取消过期任务。
  - CPU 密集任务不要跑在 tokio 运行时；原生端用 `spawn_blocking`，WASM 端迁移 Worker。
  - 流式加载配合渐进显示：先渲染粗略版本，随后补齐细节（功能不减，体验更稳）。
  - 增强连接与重试策略（超时、退避、抖动），并用 `tracing` 记录 RTT/排队耗时。

## 组合优化顺序（rkyv + rayon + tokio）
1. **rkyv 优先**：降低序列化/传输/加载成本，收益稳定、风险低，适合作为性能基线。
2. **rayon 其次**：显著缩短批处理与曲线细分时间，对大图纸收益最大；按阈值启用避免小任务开销。
3. **tokio 并行推进**：保证协作与大文件加载不阻塞渲染，并通过背压与取消维持交互稳定性。

## 可执行任务看板（WASM 性能线）
> 用法：新增任务按编号顺序追加；保持前置关系后，从最小编号开始推进。
> 当前状态（2026-02）：`W0-W8` 已全部落地并完成构建验证。

| ID | 任务 | 前置 | 验收标准 |
|---|---|---|---|
| W0 | 将渲染循环改为按需 RAF（idle 不续帧）（已完成） | 无 | 空闲 10s 内无持续 RAF 回调；交互恢复首帧 < 1 帧周期 |
| W1 | 保留输入合帧并增加退化保护（已完成） | W0 | 高频输入下无丢事件、无明显卡顿回跳 |
| W2 | 修复 `zoom_at_point` 锚点数学闭环（已完成） | W0 | 同屏幕点前后反算世界坐标误差 < `1e-6`（或业务阈值） |
| W3 | 批处理内 clone/分配削减（已完成） | W0 | `update_buffers` 内临时分配次数明显下降 |
| W4 | 文本缓存参数调优（已完成） | W0 | 文本命中率稳定提升，rebuild 峰值下降 |
| W5 | 建立统一性能基线脚本（已完成） | W1/W3 | `scripts/run_perf_baseline.sh` 可重复产出核心指标 |
| W6 | 引入 Web 端并行策略开关（已完成） | W5 | `detect_parallel_mode()` 支持 Main/Worker/Threads 推荐路径 |
| W7 | rayon 任务粒度阈值化（已完成） | W6 | 并行阈值化策略已落地，避免小任务并行反噬 |
| W8 | 协作链路背压与取消（已完成） | W5 | `network_client` + `collaboration_bridge` 提供背压、重试、取消与代际失效 |

### 任务推进规则
1. `W0-W8` 已按顺序完成并通过阶段验证。
2. 每次性能相关改动都必须产出新基线并执行预算校验。
3. Web 端并行能力保持可降级，兼容性优先于单点极限性能。

### 剩余任务状态
- 当前文档范围内的执行项已清零（Remaining = 0）。
- 新需求进入增量看板时，按 `W*` 编号追加，不回滚已验收项。

### 2026-02-08 复核补充
- `scripts/run_text_stack_canary.sh` 与 `scripts/run_text_stress_regression.sh` 已可重复执行并产出 JSON 证据。
- `scripts/check_perf_budget.py` 已兼容 `memory/system` 指标字段，并对极小 `*_ms` 指标使用绝对回退门禁，避免噪声误判。
- 本文档内必须项保持 `Remaining = 0`；后续仅追加“增量优化项”，不回滚已闭环结论。

### 增量优化候选（非本轮必须项）
1. 文本并行阈值持续调优（默认已按核数自适应，继续按样本与硬件更新阈值策略）。
2. rkyv 渲染链路去物化（对应 `R9/R10`），进一步压低大图首帧 CPU。
3. CI 增加“性能配置矩阵”（小图/大图/多语言文本）用于长期趋势看护。

## 总结
当前瓶颈不在 WebGPU 绘制能力，而在 **事件触发频率过高 + 每帧 CPU 侧重计算**。  
优先修复 P0 级问题（同步 render、无用 cull、文本重排版）后，交互体验会显著提升；
再补齐“按需 RAF + 缩放锚点 + 零拷贝数据链路”后，当前文档中的交付项已全部闭环；后续进入持续压测与预算门禁阶段。
