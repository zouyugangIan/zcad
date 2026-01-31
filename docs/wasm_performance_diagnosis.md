# WASM 云 CAD 性能瓶颈诊断（现状排查）

> 范围：`hycad-app-cloud`（Web/WASM 入口 + 交互事件）、`hycad-core`（渲染与批处理）。
> 目标：在**不削减任何功能**的前提下，找出“拖动/缩放卡顿”的关键瓶颈，并给出优化方向。

---

## P0 级（直接导致拖动/缩放明显卡顿）

### 1) 交互事件里 **同步 render**，绕开 RAF 合帧
- **证据**
  - `hycad-app-cloud/src/lib.rs`：`pan() / zoom() / handle_wheel_event()` 内部直接调用 `self.render()`。
  - `hycad-app-cloud/index.html`：`overlay.onmousemove` 每次事件都调用 `pan(app, dx, dy)`；`onwheel` 每次事件都调用 `handle_wheel_event(app, ...)`。
- **影响**
  - 鼠标移动/滚轮事件频率往往高于 60Hz（触控板可达 120~240Hz）。
  - 每个事件都触发一次完整 WebGPU render，导致**主线程阻塞 + 帧间抖动**。
  - 事件驱动渲染本来存在（`app.needs_render()` + RAF），但被“同步 render”破坏了节奏。
- **建议方向（不减少功能）**
  - **移除 WASM 内部的直接 `render()`**：只设置 dirty/状态，由 RAF 循环统一渲染（功能不变，调度方式改变）。
  - JS 侧**合并输入**（累计 dx/dy、缩放因子），**每帧只提交一次**（体验更流畅）。
- **当前进展**
  - 已将输入与渲染解耦：WASM 内不再同步 render，前端合帧提交。

---

### 2) 每帧执行 **线/圆 CPU Cull**，但结果被丢弃
- **证据**
  - `hycad-core/src/renderer.rs`：每次 `render()` 都调用 `batch_manager.cull_to_bounds()`，随后只使用 `culled_texts`。
  - `hycad-core/src/batch_manager.rs`：`cull_to_bounds()` 里先对 **Line/Circle 全量遍历 + 分配 Vec**，再处理 Text。
- **影响**
  - **O(N) 的 CPU 遍历**发生在每帧渲染，即使当前只需要文本可见性。
  - 对大图纸（大量线段）造成**每帧 CPU 负载飙升**，拖动卡顿明显。
- **建议方向（不减少功能）**
  - 拆分为 `cull_texts_to_bounds()`，仅对 Text 扫描；线/圆继续由 GPU 视口裁剪。
  - 若没有文字可见层，直接跳过文本 cull（零开销）。
- **当前进展**
  - 已新增 `cull_texts_to_bounds()` 并在 render 中仅做文本 cull。

---

### 3) GPU 文本渲染 **每帧重建布局 + 清理 Atlas**
- **证据**
  - `hycad-core/src/text_renderer_gpu.rs`：
    - `render()` 每次都调用 `prepare_text()`，为每个 Text 重新建 `Buffer`、重新 `shape`。
    - `atlas.trim()` 每帧调用，导致字形缓存失效/抖动。
- **影响**
  - 文本多时每帧 CPU 端重排版（shaping）成本很高。
  - 频繁 trim 破坏缓存，**GPU/CPU 双端反复重建**。
  - 拖动视图时，大量文本持续重算，导致明显掉帧。
- **建议方向（不减少功能）**
  - **文本布局缓存**：按实体 ID/内容/样式缓存 `Buffer` 与 glyph（功能全保留，成本移到增量更新）。
  - 仅在内容/样式变化时重排版；缩放时只更新 `scale` 或阈值触发。继续
  - `atlas.trim()` 改为 **按需**（例如内存压力或 N 帧后），避免每帧重建。
- **当前进展**
  - 已加入 `TextLayoutCache`（布局缓存）并将 `atlas.trim()` 调整为周期性节流。
  - 已输出文本缓存命中/重建统计，便于观察优化效果。

---

## P1 级（会明显放大卡顿或放大加载成本）

### 4) 缩放每步触发全量 buffer rebuild（阈值 10%）
- **证据**
  - `hycad-core/src/renderer.rs::set_view_transform()`：`scale_ratio > 1.1` 时直接 `update_buffers()`。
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

### 5) 大量 clone/分配：批次数据每次更新都复制
- **证据**
  - `hycad-core/src/batch_manager.rs`：`get_line_instances()` / `get_circle_instances()` 直接 `clone()`。
  - `hycad-core/src/renderer.rs::update_buffers()`：多处创建新 Vec（`processed_lines`, `processed_circles`）。
- **影响**
  - 全量拷贝对大图纸会产生明显内存带宽消耗。
  - 在缩放引发 `update_buffers()` 时尤其明显。
- **建议方向（不减少功能）**
  - 使用 slice / 只读引用 + GPU buffer 直接写入。
  - 引入可复用缓冲区（避免每次新分配）。

---

## P2 级（小但可叠加的开销）

### 6) 每帧小对象分配（view uniform / cull vec）
- **证据**
  - `hycad-core/src/renderer.rs::update_view_uniform()`：每次 render 创建 `Vec<f32>`。
  - `batch_manager.cull_to_bounds()`：每帧新建 `Vec`（即使只用 text）。
- **影响**
  - 在 WASM 上频繁分配会增加 allocator 压力，叠加掉帧。
- **建议方向（不减少功能）**
  - `update_view_uniform` 改用固定数组 `[f32; 40]`。
  - 复用 cull 结果缓冲（持久 Vec，clear 不释放）。

---

### 7) 高频日志（wheel / render）影响主线程
- **证据**
  - `hycad-app-cloud/index.html`：`onwheel` 每次事件 `console.log`。
  - `hycad-core/src/renderer.rs`：部分日志在 render 循环中周期性输出。
- **影响**
  - 控制台日志在浏览器中非常昂贵，尤其是高频事件。
- **建议方向（不减少功能）**
  - 引入 `debug` 开关，生产环境禁用高频日志。

---

## 快速验证建议（不削减功能）
1. 先把 WASM 内部 `pan/zoom/handle_wheel_event` 的 `self.render()` 移除，仅保留 `invalidate_view()`。
2. JS 侧改为：mousemove/scroll 只更新状态，**每帧 requestAnimationFrame 执行一次 render**。
3. 将 `batch_manager.cull_to_bounds()` 拆分为 `cull_texts_to_bounds()`，仅处理文本，不再无谓遍历线/圆。
4. 文本采用“**缓存 + 增量更新**”策略（内容/样式变化才重排版），缩放只更新 scale。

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

### rayon（CPU 并行化）
- **提升点**：批处理/曲线细分/索引构建等 CPU 密集任务并行化，显著缩短加载时间与卡顿窗口。
- **落点**：
  - `BatchManager::update_from_geometry` 分阶段并行。
  - Tessellation（arc/spline/hatch）并行。
  - Spatial index 构建/查询并行化。
- **注意**：Web 端需要 wasm threads（COOP/COEP + SharedArrayBuffer）；否则改用 Web Worker。

### tokio（异步 IO / 协作 / 流式加载）
- **提升点**：网络/协作/大文件加载全异步，避免阻塞渲染线程；支持“边加载边显示”。
- **落点**：
  - `network_client` / `collaboration_bridge` 全异步化。
  - 大文件流式加载 + Progressive Loading。
  - 协作心跳/重连/后台同步稳定性提升。
- **注意**：wasm 端 tokio 是单线程 runtime，CPU 密集任务仍需 worker/threads。

## 总结
当前瓶颈不在 WebGPU 绘制能力，而在 **事件触发频率过高 + 每帧 CPU 侧重计算**。  
优先修复 P0 级问题（同步 render、无用 cull、文本重排版）后，交互体验会显著提升，再叠加 GPU-driven 与缓存体系可持续超越传统 CAD 交互表现。
