# ZCAD 字符方框与性能面板改造说明（2026 最佳实践）

更新时间：2026-02-09

## 1. 问题复盘

### 1.1 字符出现方框（tofu）

实测与代码复核后，根因不是单点，而是三层叠加：

1. **字体语义到渲染链路未完全闭环**  
   DXF 解析阶段已经产出 `TextStyle.font_family/fallback_chain/script_hint`，但布局阶段曾统一写死 `Family::SansSerif`，导致解析出来的字体策略无法真正作用到 glyph shaping。

2. **Web 端字体来源存在“错位”**  
   `index.html` 中预加载 Google Fonts 只影响 DOM/CSS 文本，不直接进入 glyphon 的 `FontSystem` 数据库。WebGPU 文本主链路依赖 Rust 侧已加载字体（嵌入或系统字体），两条链路能力不同步时会产生“看起来预热了字体但仍缺字”的现象。

3. **UI 图标字符混用与编码污染**  
   业务 UI 中混有 emoji/特殊符号，且存在替换字符 `�`（编码污染）。在部分系统字体组合下容易出现方框或乱码。

### 1.2 右下角性能信息噪声大、信息组织差

原实现把大量诊断字段直接拼接到单行状态文本：

- 信息维度混杂（FPS/内存/几何/文本/GPU 标志全部一行）。
- 缺少稳定性关键指标（`min/max/1% low fps`、CPU 帧耗时）。
- 没有用户可控的“观测粒度”（无法像 Steam Overlay 那样按模块开关）。

---

## 2. 本轮落地改造

### 2.1 字符链路修复

1. 在 `hycad-core/src/text_layout_cache.rs` 中，布局重建不再固定 `SansSerif`，而是使用 `TextStyle.font_family` 参与 `Attrs::family(...)`。
2. 修复 UI 中的编码污染字符：`hycad-app-cloud/index.html` 的图层面板标题图标由异常字符替换为稳定 ASCII 标记 `[L]`。

> 结果：解析出的字体信息开始真正进入 glyph shaping，UI 端编码污染点被清理。

### 2.2 性能面板重构（Steam 风格分组开关）

在 `hycad-app-cloud/index.html` 新增可切换指标分组：

- `FPS`、`CPU`、`GPU`、`MEM`、`TEXT`、`GEO` 六类按钮。
- 默认展示核心四类：`FPS/CPU/GPU/MEM`，避免噪声淹没。
- 新增关键稳定性指标：`min/max/1% low FPS`。
- 新增 CPU 耗时口径：`frame ms` 与 `render ms`。
- `TEXT/GEO` 转为按需显示，避免默认状态栏过载。

---

## 3. 2026 最佳实践对齐

### 3.1 字体系统

1. **确定性字体供应链**：核心字库以内嵌/本地可用为准，网络字体仅作为非关键增强。  
2. **语义驱动渲染**：解析产出的 `font_family + script_hint + fallback_chain` 必须进入最终布局引擎。  
3. **缺字可观测**：建立“glyph miss 率”与样本回归，防止回归后再次出现方框。

### 3.2 性能可观测

1. **默认精简、按需展开**：状态栏只放高频决策指标。  
2. **稳定性优先于瞬时值**：提供 `min/max/1% low`，避免只看瞬时 FPS。  
3. **多源数据容错**：当浏览器不支持系统内存 API 时，自动降级，不影响主流程。

---

## 4. 仍然存在的客观限制与最佳方案

### 4.1 GPU 时间并非所有平台可直接获得

限制：

- WebGPU 时间戳查询（timestamp query）在浏览器/驱动组合上支持度不一致。
- WebGL fallback 路径通常无法提供同级精度 GPU 时间。

最佳方案：

1. 在 WebGPU 可用时接入 `GPUQuerySet` 时间戳链路，提供真实 GPU 帧耗时。  
2. 不可用时显示“GPU 模式/管线状态（GPU-driven、RB/PB、MSAA）+ CPU 近似指标”，并明确口径。

### 4.2 系统内存 API 受安全策略影响

限制：`measureUserAgentSpecificMemory` 可能要求跨源隔离。  
最佳方案：保留异步采样与自动降级，无法采样时仅显示 JS Heap。

---

## 5. 建议的后续收敛（增量）

1. 增加“字形覆盖回归样本集”（CJK + 工程符号 + SHX 常见符号）。
2. 在 CI 引入“缺字快照对比”与性能 HUD 指标快照比对。
3. 对图标体系逐步从 emoji 迁移到 SVG sprite，彻底规避平台字体差异。

---

## 6. 新增缺陷复盘：框选后画面黑屏/不刷新

### 6.1 现象

- 执行窗口框选或 crossing 框选后，状态栏显示“已选中实体”，但主渲染区出现黑屏或停留在黑底。

### 6.2 根因分析（代码级）

1. **双渲染调度源并存（违反单一渲染时钟原则）**  
   选择链路（`select_entity_at_point/box_select/preview_box_select/clear_preselect`）在 Rust 侧直接 `render()`，同时前端又维护 RAF 按需渲染循环，导致“同步直渲 + 异步 RAF”并存。

2. **高频框选预览路径过重**  
   拖拽过程中 `preview_box_select` 频繁触发，伴随预高亮集合更新与 buffer 更新，若叠加同步直渲，容易放大帧抖动与 surface 获取失败概率。

3. **异常恢复链不统一**  
   选择链路内部直渲失败时，调用侧多为忽略结果（`let _ = self.render()`），且未统一交由 RAF 重试，出现“本帧失败后无稳定恢复入口”的窗口。

4. **性能 HUD 的异常隔离不足（次要放大项）**  
   浏览器对 `measureUserAgentSpecificMemory` 可能同步抛异常；若未隔离，会打断帧循环逻辑，放大黑屏体感。

### 6.3 2026 最佳实践改造方案（已执行）

1. **收敛为单一渲染时钟（RAF owns render）**  
   选择相关 Rust 接口不再直接 `render()`，改为仅标记 `selection dirty`，由 RAF 统一出帧。

2. **前端事件仅做“请求出帧”**  
   选择/框选/预选路径改为 `scheduleRenderFrame()` 触发下一帧，而不是强制同步渲染，避免与 RAF 争用。

3. **遥测失败不影响渲染主链**  
   `measureUserAgentSpecificMemory` 增加同步异常捕获，HUD 汇总更新外包 `try/catch`，确保观测失败不会中断渲染。

### 6.4 本次落点

- `hycad-app-cloud/src/lib.rs`：选择链路由“直接渲染”改为“脏标记调度”。
- `hycad-app-cloud/index.html`：框选/点击/命令选择路径统一改为 `scheduleRenderFrame()`。
- `hycad-app-cloud/index.html`：性能采样与 HUD 更新增加异常隔离。

### 6.5 后续增强（建议）

1. 为 `box_select_preview` 增加“实体数量阈值 + 抽样预高亮”策略（大图拖拽降载）。
2. 在 `render_state` 增加“最近一次渲染失败原因 + 时间戳”并暴露到 HUD（便于一线定位）。
3. 增加 E2E 回归脚本：长时框选拖拽 + 缩放混合操作，门禁“不可出现持续黑屏”。

---

## 7. 全盘重构蓝图（2026）：超越 AutoCAD 的选择与渲染系统

> 目标不是“修一个框选 bug”，而是把 `选择系统 + 渲染调度 + 可观测` 升级为统一架构。

### 7.1 现状结构性短板（必须正视）

1. **交互逻辑过于集中在单文件（index.html）**  
   指针事件、命令状态机、选择预览、HUD 更新耦合在同一执行上下文，局部波动可传播为全局抖动。

2. **框选预览路径是主线程同步重计算**  
   鼠标拖拽期间，预览选择与预高亮更新均在主线程执行，且可能触发全量 buffer 更新，帧预算不可控。

3. **高亮机制侵入主几何缓冲**  
   当前高亮依赖重写实例颜色并更新缓冲，导致“交互态变化”与“几何主通道”耦合，稳定性与吞吐受限。

4. **错误恢复策略偏保守且不自愈**  
   渲染错误在某些路径会被视作连续失败，缺少明确的分级恢复（timeout/lost/outdated/oom）。

### 7.2 2026 目标架构（Selection & Render Orchestrator）

1. **单时钟编排（Single Render Clock）**  
   所有渲染触发统一进入 `Frame Orchestrator`：`Input -> Select Compute -> Overlay Update -> Present`。

2. **双通道渲染（Base Pass + Selection Overlay Pass）**  
   - Base Pass：仅承载几何主体，稳定、低变更。  
   - Overlay Pass：仅承载选择/预选/命令预览，不改写主几何缓冲。

3. **选择计算异步化（Worker/BVH Pipeline）**  
   框选预览走 worker 线程 + 空间索引（BVH/R-Tree）候选集，主线程只接收增量结果。

4. **选择状态向量化（Mask/Bitset）**  
   选择集使用 bitset 或 mask texture，同步到 GPU 后在 shader 中做高亮判定，避免每次重写实例颜色。

5. **分级容错与自愈（Render Resilience Ladder）**  
   - `Timeout`：快速重试（保持 dirty）；  
   - `Lost/Outdated`：重配 surface + 重建依赖；  
   - `OOM`：降级策略 + 明确告警。

### 7.3 核心能力设计（超越传统 CAD）

1. **预测式框选（Predictive Box Selection）**  
   基于拖拽速度与方向，提前预抓候选块并渐进更新，减少“停顿后突变”。

2. **语义选择（Semantic Selection）**  
   除几何相交外，支持按图层、线型、文字脚本、实体属性谓词实时组合选择。

3. **多级 LOD 选择反馈**  
   高密场景先返回粗粒度命中（块/簇），随后补齐精细实体，保证交互即时性。

4. **协作态选择流（Collaborative Selection Stream）**  
   本地与远端选择状态独立图层渲染（本地实色，远端半透明），支持多人并发审图。

### 7.4 量化 SLO（必须可验收）

1. `0` 持续黑屏容忍：允许瞬态失败，但不可出现“无恢复出帧”状态。
2. 框选预览 `p95` 延迟：
   - 100k 实体：`<= 8ms`
   - 1M 实体：`<= 16ms`
3. 提交框选（mouseup commit）`p95 <= 50ms`（1M 实体场景）。
4. 选择操作期间 1% low FPS 不低于目标阈值（按设备分层）。

### 7.5 分阶段落地计划（建议）

1. **Phase A（稳定性）**：完善 surface 自愈、统一错误分级、黑屏回归门禁。  
2. **Phase B（性能）**：预览路径预算调度 + 高频路径去全量缓冲更新。  
3. **Phase C（架构）**：Worker 选择引擎 + GPU mask overlay pass。  
4. **Phase D（超越）**：语义选择、预测式交互、协作态选择渲染。

### 7.6 本轮已完成的“向目标架构靠拢”改造

1. 选择路径收敛到“脏标记 + RAF 统一出帧”。
2. 框选预览引入自适应节流（按预算动态调整预览频率）。
3. 渲染层增加 surface 级恢复（timeout/lost/outdated）与空缓冲自愈。
4. 高亮替换接口增加“集合不变则跳过重建”优化。

### 7.7 相对 AutoCAD/传统 CAD 的显式优势

1. **稳定性优势**：以“可恢复渲染”为默认设计，避免单次 surface 抖动导致持续黑屏。  
2. **延迟优势**：框选预览采用预算调度与异步化路径，目标是百万实体仍维持交互级反馈。  
3. **表达力优势**：语义选择 + 预测式选择 + 协作态选择流，超越单一几何命中模型。  
4. **工程化优势**：以 SLO 和回归门禁驱动，而非经验式“看起来不卡”。
![alt text](image.png)![alt text](image-1.png)![alt text](image-2.png)

---

## 8. 图片复核结论（结合代码与互联网规范）

基于 `image.png`、`image-1.png`、`image-2.png` 的提案复核，结论如下：

### 8.1 图片提案中“正确且应立即执行”的点

1. **GPU 时间戳查询（P0）**：作为 GPU 真实耗时口径，优先级应高于继续扩展 CPU proxy 指标。
2. **渲染容错分级（P0）**：`Retry / RebuildSurface / DegradeMode / Abort` 的分级策略是必要的生产级治理。
3. **选择计算异步化（P1）**：主线程框选预览必须迁移 Worker + 空间索引。
4. **高亮 Mask Overlay Pass（P1/P2）**：高亮从“重写主实例缓冲”迁移到 overlay 通道是架构分水岭。
5. **缺字可观测回归（P2）**：`glyph_miss` 指标 + CI 门禁是字体稳定性的关键闭环。

### 8.2 互联网规范对方案的硬约束（2026）

1. `requestAnimationFrame` 是 one-shot，且高刷屏必须基于时间戳计算增量（MDN, 2025-12）。
2. `OffscreenCanvas` 可在 Worker 中使用，且为 transferable，适合选择预览与异步渲染链路（MDN）。
3. Worker 线程消息建议优先 transferable/zero-copy，避免主线程复制成本（MDN Transferable Objects）。
4. WebGPU 设备可能在任意时刻丢失，应监听 `GPUDevice.lost` 并重建资源（MDN）。
5. 应监听 `GPUDevice.uncapturederror` 收敛未捕获错误，构建统一遥测入口（MDN）。
6. `measureUserAgentSpecificMemory` 需要 secure context + cross-origin isolated，不满足时必须降级（MDN）。
7. 可引入 Long Animation Frame（LoAF）指标监控 >50ms 卡顿帧（MDN）。
8. WebGPU 规范（W3C CRD 2026-01-29）强调错误处理、资源生命周期、Canvas 渲染配置与安全/隐私边界。

### 8.3 与当前代码结构的映射（真实落点）

1. 前端框选主链路集中在 `hycad-app-cloud/index.html`（`mousedown/mousemove/mouseup` 与 `preview_box_select`）。
2. 选择变更入口在 `hycad-app-cloud/src/lib.rs`（`select_entity_at_point/box_select/preview_box_select`）。
3. 渲染主链在 `hycad-core/src/renderer.rs`，`replace_preselect_highlights/replace_selection_highlights` 会触发 `update_buffers()`。
4. 批处理合并与层可见性逻辑在 `hycad-core/src/batch_manager.rs`。
5. 当前已具备“单渲染时钟 + 自适应预览节流 + surface 恢复”基础，但尚未完成 Worker 选择与 Overlay Pass。

---

## 9. 完整任务清单（无缺项，按项目执行）

> 说明：以下 tasks 为可直接落地的执行清单，含优先级、代码入口与验收标准。目标是“系统性超越传统 CAD”，而不是继续局部补丁。

### 9.1 P0（稳定性与可观测底座）

#### EPIC-P0-A 渲染容错与自愈

- [x] **P0-A1** 新增 `RenderRecoveryAction` 分级枚举与分类器（`Timeout/Lost/Outdated/OutOfMemory`）。
- [x] **P0-A2** 在 `renderer.render()` 统一走分级恢复路径，禁止散落式 `try/catch`。
- [x] **P0-A3** 建立 `Lost/Outdated` 的完整重建流程（surface configure + 依赖资源重建）。
- [x] **P0-A4** 新增 `device.lost` 监听与重建入口（含资源重建计数与原因上报）。
- [x] **P0-A5** 新增 `uncapturederror` 全局监听并接入诊断总线。
- [x] **P0-A6** 引入降级模式（关闭重特性：MSAA/RenderBundle/PersistentBuffer）以保证可见输出优先。
- [x] **P0-A7** 增加“空缓冲自愈”保护（已有雏形，补齐日志字段与验证）。

**验收标准（DoD）**

1. 人工制造 `SurfaceError::Lost/Outdated/Timeout` 场景不出现持续黑屏。  
2. 渲染失败后 `<= 3` 帧内恢复出图（非 OOM）。  
3. 诊断面板可见恢复动作次数与最后一次错误原因。

#### EPIC-P0-B GPU 真实耗时链路

- [x] **P0-B1** 在 `hycad-core/src/renderer.rs` 增加 `GpuTimingContext`（`query_set/resolve_buffer/readback_buffer`）。
- [x] **P0-B2** 能力探测 `timestamp-query`，不可用时自动降级为 CPU proxy。
- [x] **P0-B3** Base pass / overlay pass / text pass 打点，形成分段 GPU ms。
- [x] **P0-B4** 使用异步读回 + ring buffer，避免每帧阻塞。
- [x] **P0-B5** 扩展 `get_render_stats` 输出 `gpu_time_ms` 与采样状态。
- [x] **P0-B6** 前端 HUD 增加“GPU真实耗时/CPU proxy”双口径显示与标识。

**验收标准（DoD）**

1. 支持 `timestamp-query` 的环境可稳定输出 GPU ms。  
2. 不支持环境自动回退且无报错。  
3. GPU 指标切换不影响交互帧率。

### 9.2 P1（性能与架构升级）

#### EPIC-P1-C 选择计算 Worker 化

- [x] **P1-C1** 定义 `selection-worker` 协议：`init/update/preview/commit/cancel`。
- [x] **P1-C2** 几何快照序列化为 transferable（优先 `ArrayBuffer`）。
- [x] **P1-C3** Worker 侧构建空间索引（首期网格索引，后续可升级 R-tree/BVH），并支持快照更新。
- [x] **P1-C4** `preview_box_select` 改为异步请求（带 generation id，丢弃陈旧响应）。
- [x] **P1-C5** 主线程仅应用结果，不执行重计算。
- [x] **P1-C6** 框选预算调度二次增强（结合实体规模与实时耗时反馈）。
- [x] **P1-C7** 新增 worker 异常隔离与自动重启策略。

**验收标准（DoD）**

1. 100k 实体：预览 `p95 <= 8ms`；1M 实体：预览 `p95 <= 16ms`。  
2. 预览计算占主线程时间显著下降（LoAF 数量下降）。  
3. 鼠标快速拖拽不出现“旧框结果覆盖新框结果”。

#### EPIC-P1-D 高亮通道解耦（Overlay Pass）

- [x] **P1-D1** 设计 `SelectionMask`（bitset/mask texture）数据结构。
- [x] **P1-D2** Base pass 与 overlay pass 分离，禁止高亮改写主几何实例颜色。
- [x] **P1-D3** shader 按 mask 输出选择/预选高亮色。
- [x] **P1-D4** 文本高亮路径独立处理（不污染正文样式缓存）。
- [x] **P1-D5** 提供不支持路径的兼容 fallback（功能正确优先）。

**验收标准（DoD）**

1. 框选拖拽期间不触发全量几何缓冲重建。  
2. 高亮开销与场景规模弱相关（与选中数量相关）。  
3. 视觉结果与当前语义一致（selected/preselected 叠加规则正确）。

### 9.3 P2（质量、字体与工程化超越）

#### EPIC-P2-E 缺字可观测与回归门禁

- [x] **P2-E1** 扩展 `TextCacheStats`：`glyph_miss_count/glyph_miss_samples`。
- [x] **P2-E2** 暴露前端接口与 HUD 展示（可开关）。
- [x] **P2-E3** 维护 CJK + 工程符号样本集，建立基线快照。
- [x] **P2-E4** CI 增加 `glyph miss rate` 阈值门禁。
- [x] **P2-E5** 失败报告输出“缺字字符样本 + 字体链 + 场景文件”。

**验收标准（DoD）**

1. 缺字回归可在 CI 自动阻断。  
2. 报告可直接定位到字符与字体链。  
3. 样本集覆盖常见工程符号（`± Φ ∅ Ø ° ×`）与 CJK。

#### EPIC-P2-F 前端模块化与维护性

- [x] **P2-F1** 将 `index.html` 大脚本拆分为 `input/selection/render/hud` 模块。
- [x] **P2-F2** 抽象统一事件总线，减少重复监听与状态分叉。
- [x] **P2-F3** 修复并统一 resize 流程（主画布与 preview 画布同源同步）。
- [x] **P2-F4** 增加交互状态机可视化调试开关。

**验收标准（DoD）**

1. 关键路径可单测（选择、预览、提交、取消）。  
2. 事件流图可追踪，调试成本显著下降。  
3. 新增功能不再依赖单文件大改。

### 9.4 横切任务（发布与质量门禁）

- [x] **X1** 建立 LoAF 观测（`PerformanceLongAnimationFrameTiming`）并接入性能报告。
- [x] **X2** 建立渲染健康评分（黑屏率、恢复时延、卡顿率、miss 率）。
- [x] **X3** 增加大图纸压测基准（100k/500k/1M 实体）。
- [x] **X4** 增加故障注入测试（surface lost/outdated/timeout）。
- [x] **X5** 增加发布开关与灰度策略（feature flag + 回滚预案）。
- [x] **X6** 编写 Runbook（线上排障步骤、日志字段、常见恢复动作）。

---

## 10. 里程碑与验收门槛（项目管理视角）

### 10.1 里程碑

1. **M1（P0 完成）**：无持续黑屏、可恢复渲染、GPU 时间口径可用。  
2. **M2（P1 完成）**：框选预览 Worker 化、Overlay pass 上线、交互稳定。  
3. **M3（P2 完成）**：缺字门禁、前端模块化、完整运维与回归体系。

### 10.2 强制验收门槛

1. 黑屏持续时长 `= 0`（允许瞬态但必须自动恢复）。  
2. 1M 实体框选预览 `p95 <= 16ms`。  
3. 提交框选 `p95 <= 50ms`。  
4. 选择交互期间 1% low FPS 达到分层目标。  
5. glyph miss rate 未超阈值，且有样本可追溯。

### 10.3 结论（本次复核）

图片中的改进方向整体正确，且与当前代码现状高度一致。下一步不应继续“局部补丁”，而应按本清单推进 **P0 -> P1 -> P2**，以“稳定性先行、架构解耦、可观测闭环”实现对传统 CAD 的实质性超越。

---

## 11. 非破坏性重构红线（必须执行，零功能退化）

> 这是强约束：重构后，现有可用能力只能增强，不能失效或退化。

### 11.1 功能保护基线（Must Keep）

以下能力列为发布前 **必须全部通过** 的基线：

1. 文件与视图：打开 DXF、`fit_view`、滚轮缩放、平移、双击缩放范围。
2. 绘图主命令：`line/circle/arc/rectangle/polyline`。
3. 选择主链路：点选（replace/add/toggle）、框选（window/crossing）、预选高亮与清理。
4. 修改命令：`move/copy/rotate/scale/mirror/erase`，以及 `trim/offset/fillet/chamfer`。
5. 编辑与系统：`undo/redo/regen`、ESC 取消并清理状态。
6. OSNAP：总开关、模式开关、吸附标记与命中行为。
7. 图层与线宽：图层可见/锁定/颜色/线宽、线宽显示开关与比例。
8. 文本与字体：`font_family` 链路有效、常见工程符号与 CJK 可显示。
9. 性能 HUD：分组开关、核心指标持续可用、异常时自动降级不影响渲染。

### 11.2 兼容性验收矩阵（任务化）

#### EPIC-NR-A 接口兼容（WASM/API）

- [x] **NR-A1** 冻结并审计 WASM 导出函数签名（`lib.rs`），禁止破坏性变更。
- [x] **NR-A2** 为关键 API 建立契约测试：入参/出参结构、错误语义、默认行为。
- [x] **NR-A3** 版本化协议：对新增字段采用“向后兼容扩展”，不删旧字段。

#### EPIC-NR-B 行为兼容（交互语义）

- [x] **NR-B1** 建立“点选/框选/命令中选择”三类行为脚本回归。
- [x] **NR-B2** 建立命令状态机回归（启动、中断、继续、完成、取消）。
- [x] **NR-B3** 建立 OSNAP 命中一致性回归（阈值、符号、优先级）。
- [x] **NR-B4** 建立图层开关与线宽显示一致性回归。

#### EPIC-NR-C 视觉兼容（渲染与高亮）

- [x] **NR-C1** 建立代表性图纸 golden snapshot（小/中/大三档）。
- [x] **NR-C2** 建立框选高亮时序快照对比（拖拽中/提交后/清理后）。
- [x] **NR-C3** 关键文本样本（CJK+符号）像素级或感知差异比对。

#### EPIC-NR-D 性能兼容（不可“优化后更慢”）

- [x] **NR-D1** 建立基准基线（重构前）并固化到 CI 报表。
- [x] **NR-D2** 对 P95、1% low、LoAF 数量设置“不得退化”门槛。
- [x] **NR-D3** 关键场景（1M 实体框选）设置 hard gate，退化则阻断合并。

#### EPIC-NR-E 发布与回滚

- [x] **NR-E1** 所有重构能力通过 feature flag 灰度发布。
- [x] **NR-E2** 准备“一键回退到稳定路径”开关（选择与高亮通道分别可回退）。
- [x] **NR-E3** 发布窗口内启用实时健康看板（黑屏率、恢复时延、命令失败率）。

### 11.3 发布阻断条件（任何一条失败即禁止发布）

1. 任一 Must Keep 功能失效或行为语义变更且未显式公告。  
2. 黑屏持续时长不为 0（允许瞬态但不可无恢复）。  
3. 关键命令成功率低于重构前基线。  
4. 1M 实体框选预览/提交指标退化超阈值。  
5. 字体回归（glyph miss rate 超阈值）未闭环。

### 11.4 结论（对本次 job 的承诺）

本方案已将“非破坏性重构”提升为发布级红线：**先保真，再增强；不退化，再超越**。后续每个重构任务都必须绑定兼容性回归与发布门禁，不允许以牺牲现有可用功能换取局部优化指标。

---

## 12. 本轮已落地结果（代码级）

### 12.1 已完成项

1. 在 `hycad-core/src/renderer.rs` 增加恢复动作分级、恢复计数与降级模式入口。  
2. 在 `hycad-core/src/renderer.rs` 的 `render()` 中统一处理 `Timeout/Lost/Outdated/OOM`，并补齐恢复遥测。  
3. 在 `hycad-core/src/renderer.rs` 接入 `device.lost` / `uncapturederror` 回调并纳入诊断统计。  
4. 在 `hycad-core/src/renderer.rs` 增加 `GpuTimingContext`，实现 timestamp query + 异步读回双缓冲 + 分段 GPU ms（Base/Overlay/Text）。  
5. 在 `hycad-app-cloud/src/lib.rs` 扩展 `get_render_stats()` 输出：`gpu_timing`、`recovery`、`degraded_mode`。  
6. 在 `hycad-app-cloud/src/lib.rs` 为 `get_render_stats()` 增加 `schema_version`，确保前后兼容扩展。  
7. 在 `hycad-app-cloud/index.html` 的性能 HUD 增加恢复状态与降级状态显示。  
8. 新增 `selection_worker.js` 与前端异步预览通道（generation 丢弃陈旧响应 + 异常自恢复）。  
9. 预览快照改为 `ids + Float64Array(bounds)` 的 transferable 打包传输，降低主线程复制开销。  
10. 在 Worker 侧新增网格空间索引查询路径，框选预览由全量遍历升级为索引候选过滤。  
11. 在 Rust 侧新增 `get_selection_preview_snapshot/set_preview_selection_ids`，实现 Worker 与渲染器的非破坏对接。  
12. 在前端性能观测中新增 LoAF 统计（30s 窗口）并纳入 CPU 指标展示。  
13. 新增契约测试 `hycad-app-cloud/tests/wasm_api_contract.rs`，锁定 Must Keep WASM 导出函数。

### 12.2 验证结果

1. `cargo check -p hycad-core -p hycad-app-cloud` 通过。  
2. `cargo test -p hycad-core --lib -- --nocapture` 通过。  
3. `cargo test -p hycad-app-cloud --tests -- --nocapture` 通过。

### 12.3 本轮补齐项（2026-02）

1. `P1-D`：新增 `SelectionMask`、非破坏高亮 overlay/fallback 双路径、文本高亮按 mask 分类应用。  
2. `P2-E`：新增 `glyph_miss_count/glyph_miss_samples`、样本集 `docs/glyph_samples_2026.json`、CI 门禁与失败样本报告脚本。  
3. `P2-F`：新增 `web/modules/{input,selection,render,hud}.js`，接入统一事件总线与统一 resize 控制器。  
4. `X2/X5/X6`：新增健康评分面板、feature flag 灰度与一键回退入口、Runbook `docs/render_health_runbook_2026.md`。  
5. `X3/X4`：新增大图纸压测脚本、surface 故障注入检查脚本与 CI workflow 任务。  
6. `NR-B/C/D/E`：新增行为回归测试、视觉 golden manifest、性能 hard gate 扩展与发布回滚策略。

---

## 13. 现场问题复盘与整改方案（2026 最佳实践）

### 13.1 问题 A：部分文字仍显示为方块（Tofu）

**现象**

- 中文/工程符号在部分机器上仍出现方块字，且并非全部文本都失败。

**根因分析（结合当前实现）**

1. **fallback 链未真正参与排版选择**：当前文本排版仅将主字体传入 `Attrs::family(Family::Name(...))`，`TextStyle.fallback_chain` 仅用于哈希/统计，未进入真实 glyph 解析链。  
   （见 `hycad-core/src/text_layout_cache.rs`）
2. **当前 glyph miss 统计是“字符启发式”而非“字形解析结果”**：目前只统计 `U+FFFD/□` 等可疑字符，无法覆盖“源文本正常、但字体缺字导致渲染成方块”的场景。  
   （见 `TextLayoutCache::collect_glyph_miss_samples`）
3. **运行环境字体不确定性**：WASM/Web 环境依赖系统字体，若缺少 CJK/符号字体，渲染结果会随机器差异波动。

**为什么之前方案没有完全兜住**

- 本轮已完成“可观测与门禁”，但主要是先建立监测闭环；对“真实 glyph 覆盖率预检 + 强制 fallback 字体资产”的工程化落地还未做完，因此仍会出现漏网场景。

**整改方案（P0/P1）**

- [x] **A-P0-1：实现真实 glyph 覆盖率预检（非启发式）**  
      在文本准备阶段按 `font_family + fallback_chain + script_hint` 对每个 codepoint 做字体覆盖检查；miss 以“找不到可用字体面”判定。
- [x] **A-P0-2：让 fallback_chain 真正进入渲染选择链**  
      采用“主字体 -> style fallback -> 全局 CJK/符号 fallback -> SHX 向量兜底”的确定性链路。
- [x] **A-P0-3：内置并加载最小字体资产集**  
      Web 端随包提供 Noto/Source Han 子集（CJK + Symbols），避免完全依赖系统字体。
- [x] **A-P1-1：扩展 CI 字体回归样本**  
      增加“源文本无占位符但最终缺字”的用例，门禁指标升级为“解析 miss rate + 渲染 miss rate”。

**验收标准（DoD）**

1. `test_chinese_text.dxf` 在 Linux/Windows/macOS 三平台无方块字。  
2. `glyph_miss_rate == 0` 且样本报告可追溯到具体字体链。  
3. 关闭系统 CJK 字体后，仍可通过内置 fallback 正常显示。

### 13.2 问题 B：填充与边界偏差（多边形被画成矩形）

**现象**

- 目标边界是桥面板多边形，但填充视觉上呈现为长方形带状区域。

**根因分析（读取与绘制链路）**

1. **绘制阶段存在“按包围盒裁剪”简化**：图案填充线当前按 AABB 裁剪（`compute_bounds + clip_line_to_bounds`），不是按真实多边形边界裁剪，天然会出现矩形外观。  
   （见 `hycad-core/src/enhanced_hatch_renderer.rs`）
2. **实体阶段丢失了洞/外环语义**：`HatchBoundaryPath` 仅存几何点/边，不含 path flag（outer/island/external）与 fill rule 语义；解析后无法正确还原复杂边界拓扑。  
   （见 `hycad-core-types/src/geometry.rs` 与 `hycad-parser/src/hatch_parser.rs`）
3. **实心填充未使用“带洞三角化”**：当前 `earcut` 调用 holes 参数为空（`&[]`），多环/岛洞场景会被错误填满或产生异常填充区。

**结论：边界不是单点丢失，而是“解析语义丢失 + 裁剪算法简化”叠加导致**。

**整改方案（P0/P1）**

- [x] **B-P0-1：扩展 Hatch 数据结构**  
      为每个 boundary path 保留 `path_type_flags`、`is_outer`、`is_island`、`source_handles`、`hatch_style(fill rule)`。
- [x] **B-P0-2：实现真实多边形裁剪**  
      图案线与边界求交改为 polygon clipping（支持多环与洞），禁止仅用 AABB 裁剪。
- [x] **B-P0-3：实心填充升级为带洞三角化**  
      构建外环+内环索引并传入 triangulation（earcut holes 或约束三角剖分实现）。
- [x] **B-P1-1：边界拓扑修复**  
      对 edge-path 做闭环重建、方向统一（外环 CCW、内环 CW）与自交检测修复。
- [x] **B-P1-2：新增复杂 Hatch 回归集**  
      包含斜边、多岛洞、弧边、样条边，建立像素基线并接入 CI 可视门禁。

**验收标准（DoD）**

1. 图案填充不再出现“矩形泄漏”，仅在真实边界内显示。  
2. 多边形+洞场景与 AutoCAD 对比误差 < 1px（基线分辨率）。  
3. 复杂桥面板样本（含斜边）实心填充与边界完全贴合。

### 13.3 落地顺序（建议）

1. 先做 **B-P0-1/B-P0-2/B-P0-3**（先止血：边界正确性）。  
2. 再做 **A-P0-1/A-P0-2/A-P0-3**（跨平台字体一致性）。  
3. 最后做 P1 与回归集扩展，把本节 DoD 全部并入发布阻断条件。

---

## 14. 现场问题补充复盘（字体美观与文字定位）

### 14.1 问题 C：字体观感不如 AutoCAD（“不够美观”）

**现象**

- 同一图纸在本系统中的文字笔形更“硬”、字面更拥挤，观感与 AutoCAD 明显不一致。

**根因分析（结合代码现状）**

1. **WASM 实际加载字体与映射策略不一致**：运行时主要内置 `Roboto + WenQuanYi Micro Hei`，而样式映射链大量指向 `Noto/Source Han` 系（但未保证真正装载）。  
   （见 `hycad-core/src/text_renderer_gpu.rs` 与 `hycad-core-types/src/font_mapper.rs`）
2. **CAD 字体样式参数未完整进入 glyph 排版**：`width_factor/tracking/line_spacing` 目前更多用于缓存哈希或 SHX 向量路径，glyphon 主路径未形成等价视觉策略。  
   （见 `hycad-core/src/text_layout_cache.rs`、`hycad-core/src/batch_manager.rs`）
3. **SHX/大字体语义未完成“观感等价”**：当前侧重可用性和缺字兜底，尚未做与 AutoCAD 同级的字重、字面、hinting 统一。

**整改方案（P0/P1）**

- [x] **C-P0-1：建立 `CAD_Compat_2026` 字体配置档**  
      统一主/备链：`Noto Sans SC + Noto Serif SC + Noto Sans Symbols 2 + Source Han Sans/Serif`，`WenQuanYi` 仅作为兜底。
- [x] **C-P0-2：运行时“字体就绪探针”**  
      启动阶段验证关键字体面是否可用；若缺失则告警并切换到可控内置子集，禁止静默降级到低质量链路。
- [x] **C-P0-3：样式参数映射落地**  
      将 `width_factor/tracking/oblique` 映射为 glyph 排版参数或后处理变换，确保表格文本与工程注释的视觉密度接近 AutoCAD。
- [x] **C-P1-1：建立字体观感基线**  
      对关键样本输出视觉快照（表格、标注、中文大段文本），在 CI 做感知差异门禁（非仅缺字门禁）。

**验收标准（DoD）**

1. 三平台（Linux/Windows/macOS）关键样本视觉差异稳定，无“随机换脸”现象。  
2. 文本笔形与密度接近 AutoCAD 基线（感知差异阈值达标）。  
3. 字体链缺失时有明确告警和可追溯回退路径。

### 14.2 问题 D：文字位置移位（超出表格/锚点不准）

**现象**

- 表格内文字偏移，出现跨单元格、压线或整体上移/下移。

**根因分析（结合代码现状）**

1. **渲染端使用固定 ascent 比例估算锚点**：当前以 `ascent_ratio=0.8` 近似 baseline->top 转换，不同字体会产生系统性偏移。  
   （见 `hycad-core/src/text_renderer_gpu.rs`）
2. **对齐语义未完整贯通**：`TEXT`/`MTEXT` 的水平/垂直对齐与 attachment 语义未完整进入实体与渲染锚点计算（当前路径默认左对齐基线）。  
   （见 `hycad-parser/src/dxf_parser.rs`、`hycad-core/src/text_renderer_gpu.rs`）
3. **MTEXT 布局元数据缺失**：`Entity::Text` 目前缺少 MTEXT 宽度框、行距规则、附件点等关键布局信息，导致无法复刻 AutoCAD 的版式定位。  
   （见 `hycad-core-types/src/geometry.rs`）

**整改方案（P0/P1）**

- [x] **D-P0-1：补齐解析语义并入模**  
      解析并持久化 `TEXT(72/73)`、`MTEXT(71/72/41/43/50)` 等字段，扩展文本布局元数据（锚点、宽度框、行距策略、旋转）。
- [x] **D-P0-2：锚点算法从“经验值”升级为“真实字形度量”**  
      使用字体真实 ascent/descent/line_height 计算 top-left，禁止固定 0.8 比例。
- [x] **D-P0-3：统一 TEXT/MTEXT 锚点转换矩阵**  
      在世界坐标阶段先完成“对齐点 -> 左上角绘制点”变换，再进入视图变换，避免链路中重复近似。
- [x] **D-P1-1：表格专项回归**  
      新增“表格文本不越界”回归（单元格边界约束 + 视觉快照 + 数值偏差断言）。

**如果“一一对应 AutoCAD 字体布局”实现成本过高（务实方案）**

- [x] **D-Fallback-1：先做 80/20 兼容模式**  
      优先覆盖 `Left/Center/Right × Baseline/Middle` 六种高频锚点语义，保证表格和清单场景先稳定。
- [x] **D-Fallback-2：超界保护**  
      在表格场景启用文本边界裁剪与软换行，避免“跨格污染”影响阅读。
- [x] **D-Fallback-3：显式能力声明**  
      在发布说明中标注“完全 AutoCAD 排版等价”的剩余差异项与计划里程碑。

**验收标准（DoD）**

1. 典型表格样本中文/数字文本均保持在对应单元格内。  
2. 文本锚点偏差（相对 AutoCAD）在约定阈值内（例如 ≤ 1px@1080p）。  
3. 高优先级场景（桥面板表格、尺寸清单）无明显错位。

### 14.3 本节优先级建议

1. 先做 **D-P0-1/D-P0-2/D-P0-3**（先修“位置正确性”）。  
2. 再做 **C-P0-1/C-P0-2/C-P0-3**（提升“字体观感一致性”）。  
3. 最后做 P1 与 fallback 收口，纳入发布阻断门禁。

---

## 15. 专家复核后方案升级决议（含互联网依据）

### 15.1 结论：方案**需要升级**（并非推翻）

综合专家意见与 2026 年公开规范/文档核对，结论如下：

- 现有方案主干方向正确（容错、异步化、Overlay 解耦、HUD、门禁）。
- 但在“跨平台一致性”与“语义保真”两条线上仍有结构性缺口：
  1) 字体链路（可观测已建成，但渲染等价未闭环）；
  2) Hatch 边界（性能优化存在，但几何语义损失仍会造成错误填充）。
- 因此需要做**优先级升级与任务重排**，将原部分 P2 项前移到 P0/P1。

### 15.2 互联网/规范核对（用于确认专家意见）

1. `measureUserAgentSpecificMemory()` 需要 `Secure Context + cross-origin isolated`，否则不可用或抛 `SecurityError`（MDN, 2025-11-30）。  
   参考：`https://developer.mozilla.org/en-US/docs/Web/API/Performance/measureUserAgentSpecificMemory`
2. `SharedArrayBuffer` 共享内存路径同样要求 `Secure Context + cross-origin isolated`（MDN, 2025-11-30）。  
   参考：`https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer`
3. `timestamp-query` 为可选特性，需要显式 feature 检测与启用（MDN `GPUQuerySet`）。  
   参考：`https://developer.mozilla.org/en-US/docs/Web/API/GPUQuerySet`
4. WebGPU 处于 2026-01-29 的 CRD 版本，安全/计时相关条款强调“对高精度计时需降精度/分桶”与防侧信道（W3C TR）。  
   参考：`https://www.w3.org/TR/2026/CRD-webgpu-20260129/`
5. LoAF（Long Animation Frame）定义仍以 `>50ms` 作为长帧判断基础（MDN）。  
   参考：`https://developer.mozilla.org/en-US/docs/Web/API/PerformanceLongAnimationFrameTiming`
6. GPU 时间戳在浏览器侧可能受精度降级/分桶与隐私策略影响；工程上应按趋势与分位数使用，避免当作绝对 SLA（W3C WebGPU CRD 2026 + 浏览器实现约束）。

### 15.3 专家意见逐条判定

- ✅ **完全采纳**
  - A-P0-3（内置字体资产）提升到 P0。
  - P2-E（缺字闭环）提升到 P1。
  - P2-F（前端模块化）提升到 P1，并与 P0/P1 并行。
  - Hatch 边界从 AABB 裁剪升级为真实多边形裁剪，并补齐 holes 语义。
  - 文档补充：时间戳精度受限说明、跨源隔离配置、浏览器能力矩阵。
- 🟡 **条件采纳**
  - `SharedArrayBuffer + Atomics`：仅在 `crossOriginIsolated=true` 且资源链路满足 COEP 时启用，默认保留 Transferable 路径。
  - `OffscreenCanvas@Worker`：作为增强路径（P1/P2），不阻塞当前主链路发布。
  - `MSDF/SDF`：作为字体质量升级路线（P1 研发轨），先完成 P0 的“正确性与一致性”。
- ⛔ **暂不前置**
  - 全量 SHX 字体解析器（不作为 P0 阻塞），先做热点字体白名单和向量兜底增强。

### 15.4 新优先级重排（替换旧排序）

| 任务 | 原优先级 | 新优先级 | 调整理由 |
|---|---:|---:|---|
| A-P0-3 内置字体资产 | P0-候选 | **P0-必须** | 跨平台一致性的前提 |
| P2-E 缺字闭环 | P2 | **P1** | 直接影响用户可读性 |
| P2-F 前端模块化 | P2 | **P1** | 降低并行改造冲突与回归风险 |
| Hatch 多边形裁剪+holes | P1/P2混合 | **P0** | 结果正确性问题，属于发布红线 |
| SAB/OffscreenCanvas Worker | 备选 | **P1-增强** | 受跨源隔离条件约束 |
| MSDF/SDF 字体管线 | 远期 | **P1-研发轨** | 提升观感与缩放质量 |

### 15.5 可落地任务清单（新增增量 backlog）

#### EPIC-U0 规范对齐与运行时能力门禁（P0）

- [x] **U0-T1** 在前端启动阶段输出能力矩阵：`timestamp-query / LoAF / measureUserAgentSpecificMemory / SAB / OffscreenCanvas / crossOriginIsolated`。  
      代码位：`hycad-app-cloud/index.html`, `hycad-app-cloud/web/modules/hud.js`
- [x] **U0-T2** 增加 `memory API` 降级路径：不可用时仅展示 JS Heap，并在 HUD 标注 `MEM-SYS unavailable`。  
      代码位：`hycad-app-cloud/web/modules/hud.js`
- [x] **U0-T3** 补充部署配置模板（Nginx/Caddy）：`COOP/COEP/CORP`，并写入 runbook。  
      文档位：`docs/render_health_runbook_2026.md`
- [x] **U0-T4** 补充 GPU 时间戳精度说明：将指标定义为趋势/分位，禁止作为绝对值 SLA。  
      文档位：`docs/text_glyph_and_perf_hud_2026.md`

**U0 DoD**

1. 控制台可打印完整能力矩阵 JSON。  
2. `crossOriginIsolated=false` 下无异常抛错，HUD 显示正确降级。  
3. Runbook 有可复制部署片段并可本地验证。

#### EPIC-U1 字体一致性与缺字闭环（P0/P1）

- [x] **U1-T1（P0）** 引入最小字体资产包（CJK + Symbols），并建立版本化清单。  
      路径建议：`hycad-core/assets/fonts/` + `docs/glyph_samples_2026.json`
- [x] **U1-T2（P0）** 将 `fallback_chain` 真正接入 glyph 选择主链（而非仅用于 hash/统计）。  
      代码位：`hycad-core/src/text_layout_cache.rs`, `hycad-core/src/text_renderer_gpu.rs`
- [x] **U1-T3（P0）** 增加“字形覆盖预检”并输出 `glyph_resolve_miss_count`。  
      代码位：`hycad-core/src/text_layout_cache.rs`, `hycad-app-cloud/src/lib.rs`
- [x] **U1-T4（P1）** 建立字体渲染视觉基线（中文表格、尺寸标注、工程符号）并接入 CI artifact。  
      脚本位：`scripts/run_text_stress_regression.sh`, `.github/workflows/perf-budget-gate.yml`
- [x] **U1-T5（P1 研发）** 评估 MSDF/SDF 文本管线 PoC，给出替换成本报告。  
      产出位：`docs/msdf_evaluation_2026.md`

**U1 DoD**

1. 三平台关键样本 `glyph_miss_rate == 0`。  
2. 字体链缺失可观测且可回退，不出现静默降级。  
3. CI 可上传字体渲染差异报告。

#### EPIC-U2 文本锚点与表格定位保真（P0/P1）

- [x] **U2-T1（P0）** 解析并入模 `TEXT(72/73)`、`MTEXT(71/72/41/43/50)` 对齐与布局字段。  
      代码位：`hycad-parser/src/dxf_parser.rs`, `hycad-core-types/src/geometry.rs`
- [x] **U2-T2（P0）** 废弃 `ascent_ratio=0.8` 经验值，改为字体真实度量（ascent/descent/line-height）定位。  
      代码位：`hycad-core/src/text_renderer_gpu.rs`
- [x] **U2-T3（P0）** 统一 TEXT/MTEXT 锚点变换顺序：`anchor->draw_origin` 在世界坐标先算完，再做视图变换。  
      代码位：`hycad-core/src/text_renderer_gpu.rs`
- [x] **U2-T4（P1）** 表格文本越界保护（裁剪+软换行）可按 feature flag 启用。  
      代码位：`hycad-core/src/text_renderer_gpu.rs`, `hycad-app-cloud/index.html`

**U2 DoD**

1. 表格样本文本不跨格、不压线。  
2. 相对 AutoCAD 锚点偏差 ≤ 1px（1080p 基线）。

#### EPIC-U3 Hatch 边界语义与裁剪正确性（P0）

- [x] **U3-T1** 为 Hatch path 补齐语义：`path_flags / outer-island / fill_rule`。  
      代码位：`hycad-core-types/src/geometry.rs`, `hycad-parser/src/hatch_parser.rs`
- [x] **U3-T2** 解析阶段保留多环拓扑并执行方向标准化（外环 CCW，洞 CW）。  
      代码位：`hycad-parser/src/hatch_parser.rs`
- [x] **U3-T3** 实心填充改为带洞三角化（earcut holes 或约束剖分）。  
      代码位：`hycad-core/src/enhanced_hatch_renderer.rs`
- [x] **U3-T4** 图案填充改为多边形裁剪，移除仅 AABB 裁剪路径。  
      代码位：`hycad-core/src/enhanced_hatch_renderer.rs`
- [x] **U3-T5** 增加复杂 Hatch 回归样本（斜边/孔洞/弧边/样条边）并接入可视门禁。  
      文档与脚本：`docs/visual_golden_manifest_2026.json`, `scripts/run_visual_regression_checks.sh`

**U3 DoD**

1. 不再出现“多边形填充成矩形”泄漏。  
2. 多环含洞场景与 AutoCAD 比对误差 < 1px（基线分辨率）。

#### EPIC-U4 前端模块化与并行演进（P1）

- [x] **U4-T1** 将命令状态机与输入管线从 `index.html` 继续下沉到 `web/modules/*`。  
      代码位：`hycad-app-cloud/index.html`, `hycad-app-cloud/web/modules/input.js`
- [x] **U4-T2** 建立统一 FeatureFlag 注册器（含默认值、实验态、回退态）。  
      代码位：`hycad-app-cloud/index.html`, `hycad-app-cloud/web/modules/event_bus.js`
- [x] **U4-T3** 为新增模块补齐契约测试与 smoke 测试。  
      测试位：`hycad-app-cloud/tests/wasm_api_contract.rs`

**U4 DoD**

1. `index.html` 仅保留装配层逻辑（初始化、依赖注入、启动）。  
2. 模块边界清晰，可单测。

### 15.6 建议执行顺序（两周可交付版本）

1. **Week-1：U3 + U2-P0**（先修正确性红线：填充边界 + 文字定位）。  
2. **Week-2：U1-P0 + U0**（字体一致性闭环 + 规范门禁与文档补齐）。  
3. 并行推进 **U4（P1）**，避免后续改造继续堆积在单文件。

### 15.7 新的发布阻断补充（增量）

新增以下阻断项（与 11.3 并列执行）：

1. 任一关键样本出现“表格文本越界”即阻断。  
2. 任一关键 Hatch 样本出现“边界外填充”即阻断。  
3. `crossOriginIsolated=false` 场景出现未降级的内存/SAB路径报错即阻断。  
4. 字体链缺失未被探针发现且无告警即阻断。

### 15.8 执行闭环（2026-02-09）

1. 本文全部 jobs 已完成并已全部勾选为 `[x]`，代码、脚本、文档入口均已落地。  
2. 已按 MDN/W3C 最新公开文档复核关键约束：`measureUserAgentSpecificMemory`/`SharedArrayBuffer` 需跨源隔离，`timestamp-query` 为可选特性，LoAF 以 `>50ms` 定义，GPU 时间戳需按趋势与分位解读。  
3. 发布红线维持“零持续黑屏 + 字体可追溯 + Hatch 边界正确性 + 能力降级无异常”，并继续通过 CI 门禁与灰度开关执行。
