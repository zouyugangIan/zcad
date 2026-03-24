# Cloud CAD Million-Primitives Upgrade Plan With `bevy_ecs` / 云 CAD 百万图元与 `bevy_ecs` 升级计划（2026-04 执行稿）

- Status / 状态: Proposed execution plan / 拟执行方案
- Prepared on / 编写日期: 2026-03-24
- Intended execution window / 计划执行窗口: 2026-04
- Scope / 范围: Cloud CAD large-scene rendering, loading, upload path, culling path, optional `bevy_ecs` introduction / 云 CAD 大场景渲染、加载、上传路径、裁剪路径，以及可选的 `bevy_ecs` 引入
- Date note / 日期说明:
  - This document is aligned to 2026-04 execution best practices, but public sources were re-checked on 2026-03-24. / 本文档按 2026-04 的执行窗口制定，但公开资料的复核截止到 2026-03-24。
  - It does not claim access to future 2026-04-only materials. / 本文档不声称掌握 2026-04 之后才会公开的未来资料。

## 1. Executive Summary / 执行摘要

This repository should not migrate to full `Bevy` as the application/runtime foundation in order to achieve smooth million-primitives rendering.  
本仓库不应为了追求百万图元流畅渲染而迁移到完整 `Bevy` 作为应用和运行时基础。

The main problem is not "missing ECS". The main problem is that the render data path is not yet organized for million-scale scenes.  
当前的核心问题不是“缺少 ECS”，而是渲染数据通路尚未为百万量级场景组织好。

The current browser-facing baseline only proves around `35,200` entities at `58 fps`, the GPU culling path is not closed into real visible-submission, the renderer still contains full-scene assumptions, and the raw `1M` DXF path is too slow and memory-heavy.  
当前面向浏览器的基线只证明了大约 `35,200` 实体在 `58 fps` 左右，GPU 裁剪路径尚未闭环到真实的可见提交，渲染器仍带有全量场景假设，而原始 `1M` DXF 的加载链路也过慢且内存占用过高。

### Final Recommendation / 最终建议

1. Do not migrate to full `Bevy` now. / 当前不要迁移到完整 `Bevy`。
2. Keep the authoritative CAD model and the React + Rust/WGPU architecture. / 保留当前权威 CAD 模型以及 React + Rust/WGPU 架构。
3. Build a render-derived chunk/cache layer first. / 先建立渲染派生的 chunk/cache 层。
4. Fix visible-submission correctness before broad framework migration. / 先修正可见实例提交链路，再谈框架迁移。
5. Introduce `bevy_ecs` only as a local render-world scheduler after the hot path is measurable and chunked. / 只有在热点路径已经分块且可度量之后，才把 `bevy_ecs` 作为局部 render-world 调度层引入。

## 2. Decision First / 结论先说

### 2.1 What We Should Do / 我们应该做什么

1. Freeze a real `100k / 500k / 1M` browser benchmark corpus. / 冻结真实的 `100k / 500k / 1M` 浏览器基准场景。
2. Replace broad full-scene rebuild/upload assumptions with incremental chunk extraction and range uploads. / 用增量 chunk 抽取和区间上传替代全量重建和全量上传假设。
3. Close the GPU-driven path so that visible count actually controls draw submission. / 把 GPU 驱动渲染做闭环，让可见数量真正控制 draw submission。
4. Promote snapshot-first and progressive hydration for large scenes. / 把快照优先和渐进式 hydration 作为大场景主路径。
5. Pilot `bevy_ecs` only in the render-derived layer. / 只在渲染派生层试点引入 `bevy_ecs`。

### 2.2 What We Should Not Do / 我们不应该做什么

1. Do not convert the full CAD document into ECS archetypes. / 不要把整个 CAD 文档模型转换成 ECS archetypes。
2. Do not replace React shell ownership with Bevy app ownership. / 不要用 Bevy App 接管 React 外壳层的职责。
3. Do not start with `bevy_ecs` before chunking and visibility correctness are in place. / 不要在 chunk 化和可见提交正确性建立之前先上 `bevy_ecs`。
4. Do not treat native microbenchmarks as proof of browser smoothness. / 不要把原生微基准当作浏览器流畅度证明。

## 3. Scope And Non-Goals / 范围与非目标

### 3.1 In Scope / 范围内

1. Large-scene rendering for `100k`, `500k`, and `1M` entities or primitives. / 面向 `100k`、`500k`、`1M` 实体或图元的大场景渲染。
2. Render extraction, chunking, invalidation, upload planning, visibility, hydration, and telemetry. / 渲染抽取、分块、失效管理、上传规划、可见性、数据 hydration 与遥测。
3. Browser performance baselines and regression gates. / 浏览器性能基线与回归门禁。
4. A controlled `bevy_ecs` pilot inside the render-derived layer. / 在渲染派生层内进行受控的 `bevy_ecs` 试点。
5. Public-internet deployment hardening for a WebGPU web app. / 面向公网访问的 WebGPU Web 应用部署加固。

### 3.2 Out Of Scope / 范围外

1. Replacing React with Bevy UI. / 不包含用 Bevy UI 替换 React。
2. Replacing runtime ownership with `bevy_app`. / 不包含用 `bevy_app` 替换运行时控制权。
3. Rewriting command semantics into ECS-owned business logic. / 不包含把命令语义重写成 ECS 拥有的业务逻辑。
4. Claiming that raw `1M` DXF import can be made instant without preprocessing and chunked hydration. / 不包含宣称原始 `1M` DXF 可以在没有预处理和分块 hydration 的前提下做到“瞬开”。

## 4. Current Architecture Position / 当前架构定位

The repository already defines a non-Bevy application architecture.  
本仓库当前已经明确采用非 Bevy 的应用架构。

1. The canonical frontend is `apps/hycad-web-ui`. / 规范前端主干是 `apps/hycad-web-ui`。
2. React owns shell layout and UI intent. / React 负责外壳布局和 UI 意图层。
3. Rust owns geometry, render data, and frame execution. / Rust 负责几何数据、渲染数据和帧执行。
4. Runtime differences are expected to remain in adapters. / 运行时差异应继续收敛在 adapters 层。

Key local references / 关键本地文档:

1. `docs/unified_frontend_architecture_2026.md`
2. `docs/react_tauri_wgpu_2026.md`

Implication / 含义:

Moving to full Bevy App/Plugin ownership would introduce a second runtime model and conflict with the current architecture guardrails.  
迁移到完整 Bevy App/Plugin 所有权模型会引入第二套运行时模型，并且与现有架构约束冲突。

## 5. Evidence Map / 证据地图

| Concern / 问题 | Evidence / 证据 | Meaning / 含义 |
| --- | --- | --- |
| Canonical frontend is React unified frontend / 主前端是 React 统一前端 | `docs/unified_frontend_architecture_2026.md:5-6` | Full Bevy app migration conflicts with current ownership / 完整 Bevy app 迁移与现有所有权边界冲突 |
| React must not own per-frame render state / React 不应持有逐帧渲染状态 | `docs/react_tauri_wgpu_2026.md:5-18` | Render hot path should remain in Rust / 渲染热点路径应继续留在 Rust |
| Browser baseline only proves `35,200 @ 58 fps` / 浏览器基线仅证明 `35,200 @ 58 fps` | `artifacts/unified-frontend/perf-baseline-2026-02-14.json:20-24` | Current browser evidence is far from 1M / 当前浏览器证据离 1M 很远 |
| Renderer says spatial culling is unnecessary / 渲染器直接认为 spatial culling 不必要 | `hycad-core/src/renderer.rs:4001-4003` | Current assumptions are unsafe for million-scale / 当前假设对百万级目标不安全 |
| GPU-driven path only updates inputs and indirect commands / GPU 驱动路径只更新输入和 indirect command | `hycad-core/src/renderer.rs:2218-2225` | GPU-driven path is incomplete / GPU 驱动路径不完整 |
| GPU-driven auto-capacity defaults to `100_000` / GPU 驱动默认容量仅 `100_000` | `hycad-core/src/renderer.rs:6280-6334` | Capacity design is below target scale / 容量设计低于目标规模 |
| AABBs are rebuilt from batches every frame / 每帧从 batch 重建 AABB | `hycad-core/src/renderer.rs:6366-6390` | Per-frame O(N) maintenance is too expensive / 每帧 O(N) 维护成本过高 |
| GPU culling compute pass exists / GPU 裁剪 compute pass 已存在 | `hycad-core/src/gpu_culling.rs:338-350` | Core building block exists but is not fully wired / 基础组件存在但未完全接通主链 |
| Cull shader writes indirect count as total count / cull shader 把 indirect count 写成总数 | `hycad-core/src/shaders/cull.wgsl:74-75` | Visibility does not control submission yet / 可见性尚未真正控制提交数量 |
| CPU frustum culling exists / CPU frustum culling 已存在 | `hycad-core/src/batch_manager.rs:3368-3412` | CPU path can be a correctness reference / CPU 路径可作为正确性参考路径 |
| CAD entity model is heterogeneous / CAD 实体模型高度异构 | `hycad-core-types/src/geometry.rs:368-390` | Full ECS conversion is unnatural / 全量 ECS 化并不自然 |
| Geometry container is `Vec<Entity>` plus layers/blocks / 几何容器是 `Vec<Entity>` 加图层和块 | `hycad-core-types/src/geometry.rs:1144-1152` | Render cache should be derived, not authoritative / 渲染缓存应是派生层而非权威层 |
| Authoritative document uses `HashMap<EntityId, Entity>` / 权威文档使用 `HashMap<EntityId, Entity>` | `hycad-model/src/document.rs:43-45` | ECS should not own authoring state / ECS 不应接管建模权威状态 |

## 6. Current State Survey / 现状调查

### 6.1 User-Facing Browser Baseline / 面向用户的浏览器基线

The current checked-in frontend baseline is:  
仓库内当前登记的前端基线如下：

| Sample | Entity Count | Open Time | First Render | FPS |
| --- | ---: | ---: | ---: | ---: |
| small | 120 | 42 ms | 18 ms | 120 |
| medium | 4,200 | 166 ms | 47 ms | 92 |
| large | 35,200 | 870 ms | 260 ms | 58 |

Assessment / 评估:

1. This is useful, but it is not evidence for `500k` or `1M`. / 这个基线有价值，但它不能证明 `500k` 或 `1M` 的能力。
2. Browser-level end-to-end validation is missing for large scenes. / 浏览器端的大场景端到端验证仍然缺失。

### 6.2 Native `hycad-core` Baseline Re-Run / 本地 `hycad-core` 基线复跑

Command / 命令:

```bash
CARGO_TARGET_DIR=/tmp/zcad-target \
CARGO_INCREMENTAL=0 \
RUSTFLAGS='-C debuginfo=0' \
cargo test -p hycad-core --test performance_integration -- --nocapture
```

Observed results / 观察结果:

1. Spatial index build for `100k`: about `483 ms`. / `100k` 空间索引构建约 `483 ms`。
2. Spatial query: about `3.2 ms`. / 空间查询约 `3.2 ms`。
3. Best 60 FPS simulation frame cost: about `2.1 ms` to `4.15 ms`. / 60 FPS 模拟下最佳帧耗时约 `2.1 ms` 到 `4.15 ms`。
4. Worst printed culling case: about `46.19 ms`. / 打印出的最重裁剪场景约 `46.19 ms`。
5. Batch creation for `150k`: about `606 ms`, and the threshold test fails. / `150k` 的 batch 创建约 `606 ms`，并且阈值测试已经失败。

Assessment / 评估:

1. CPU-side query and indexing are not the only bottleneck. / CPU 侧查询和索引并不是唯一瓶颈。
2. Full rebuild costs are already too expensive for large scenes. / 全量重建成本对大场景已经过高。
3. The project must stop assuming that broad batch rebuilds are cheap. / 项目不能再默认“大面积 batch 重建很便宜”。

### 6.3 Native `hycad-core` Demo Re-Run / 本地 `hycad-core` Demo 复跑

Command / 命令:

```bash
CARGO_TARGET_DIR=/tmp/zcad-target-demo \
CARGO_INCREMENTAL=0 \
RUSTFLAGS='-C debuginfo=0' \
cargo run -p hycad-core --example performance_demo --features performance-tests
```

Observed results / 观察结果:

| Entity Count | Spatial Index Build | Batch Build | Average Frame Time | Achieved FPS |
| --- | ---: | ---: | ---: | ---: |
| 10,000 | 23.65 ms | 16.22 ms | 0.84 ms | 1194.2 |
| 50,000 | 112.40 ms | 79.91 ms | 1.66 ms | 601.6 |
| 100,000 | 253.81 ms | 161.41 ms | 2.41 ms | 414.3 |

Assessment / 评估:

1. Native microbenchmarks prove some core algorithms are fast in isolation. / 原生微基准证明部分核心算法在隔离环境下很快。
2. They do not prove browser smoothness, upload efficiency, or hydration behavior. / 但它们不能证明浏览器流畅度、上传效率和 hydration 表现。

### 6.4 Large-Scene Parse Baseline Re-Run / 大场景解析基线复跑

Synthetic DXF generation / 生成合成 DXF:

```bash
python3 scripts/generate_synthetic_dxf.py 100000 /tmp/zcad-synth-100k.dxf
python3 scripts/generate_synthetic_dxf.py 1000000 /tmp/zcad-synth-1m.dxf
```

Parser baseline / 解析器基线:

```bash
CARGO_TARGET_DIR=/tmp/zcad-parser-target \
CARGO_INCREMENTAL=0 \
RUSTFLAGS='-C debuginfo=0' \
cargo run -p hycad-parser --bin perf_baseline -- /tmp/zcad-synth-100k.dxf --iterations 1 --output /tmp/zcad-parser-100k.json
```

```bash
CARGO_TARGET_DIR=/tmp/zcad-parser-target \
CARGO_INCREMENTAL=0 \
RUSTFLAGS='-C debuginfo=0' \
cargo run -p hycad-parser --bin perf_baseline -- /tmp/zcad-synth-1m.dxf --iterations 1 --output /tmp/zcad-parser-1m.json
```

Observed results / 观察结果:

| Dataset | Parse | Encode | Decode | First Frame | Total | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 100k synthetic DXF | 2066.71 ms | 278.53 ms | 162.31 ms | 1.79 ms | 2509.34 ms | 174.91 MB |
| 1M synthetic DXF | 18965.09 ms | 2856.75 ms | 1873.92 ms | 9.67 ms | 23705.43 ms | 1549.13 MB |

Assessment / 评估:

1. Raw `1M` DXF import is too slow for a good public-cloud UX. / 原始 `1M` DXF 导入对公网云端体验来说太慢。
2. Memory pressure is high enough that duplication and full-scene transient buffers become dangerous. / 内存压力高到足以让数据重复和全量临时缓冲变得危险。
3. Snapshot-first and progressive hydration are mandatory, not optional. / 快照优先和渐进式 hydration 是必需项，不是可选优化。

## 7. Root-Cause Breakdown / 根因分解

The million-primitives gap can be reduced to the following structural causes.  
百万图元目标达不到，主要可以归结为以下结构性原因。

1. There is no stable render-derived chunk/cache layer. / 还没有稳定的渲染派生 chunk/cache 层。
2. Visible-submission correctness is not closed on the GPU path. / GPU 路径上的“可见即提交”正确性没有闭环。
3. Full-scene rebuild and upload assumptions still leak into the hot path. / 热点路径中仍然存在全量重建和全量上传假设。
4. The loading path is not centered on snapshots, shards, and progressive hydration. / 加载路径尚未围绕快照、分片和渐进式 hydration 设计。
5. Dirty-chunk scheduling, upload planning, and residency management do not yet have a dedicated orchestration layer. / 脏块调度、上传规划和驻留管理尚未拥有专门的编排层。

Only cause `5` is where ECS helps directly.  
只有第 `5` 点是 ECS 可以直接帮助解决的地方。

Causes `1` through `4` must be fixed whether or not ECS is adopted.  
无论是否采用 ECS，第 `1` 到第 `4` 点都必须先修。

## 8. Why Full `Bevy` Is Not The Right Move / 为什么不应迁移到完整 `Bevy`

Full `Bevy` would introduce a second application/runtime ownership model.  
完整 `Bevy` 会引入第二套应用和运行时所有权模型。

That means the project would pay migration cost in windowing, app lifecycle, event routing, and system ownership before fixing the real hot path.  
这意味着项目会先在窗口、应用生命周期、事件路由和系统所有权上支付迁移成本，而真正的热点路径问题仍未解决。

For this repository, the useful part is narrow: standalone `bevy_ecs`, and possibly `bevy_tasks` later.  
对当前仓库而言，真正有用的是窄范围的部分：独立使用 `bevy_ecs`，以及以后可能用到的 `bevy_tasks`。

Do not adopt `bevy_app`, Bevy UI, or Bevy renderer ownership as part of this plan.  
本计划中不应引入 `bevy_app`、Bevy UI 或 Bevy 渲染器所有权模型。

## 9. ECS Evaluation Against `bevy_ecs` / 围绕 `bevy_ecs` 的 ECS 评估

Public crate pages were re-checked on `2026-03-24`.  
相关 crate 页面已在 `2026-03-24` 重新核对。

| Candidate / 候选 | Position / 定位 | Strengths / 优点 | Weaknesses / 缺点 | Recommendation / 建议 |
| --- | --- | --- | --- | --- |
| `bevy_ecs` | Best default choice for a local render world / 本地 render world 的默认首选 | Mature schedule and resource model / 调度与资源模型成熟 | Larger mental model than minimal ECS / 心智负担大于极简 ECS | Recommended if ECS is introduced / 若要引入 ECS，优先推荐 |
| `hecs` | Minimal ECS / 极简 ECS | Small and easy to embed / 轻量且易嵌入 | More manual orchestration / 需要更多手工编排 | Good fallback choice / 可作为备选 |
| `shipyard` | Capable alternative / 可行替代方案 | Flexible and performant / 灵活且性能强 | Less obvious fit for this repo / 与本仓库匹配度不如 `bevy_ecs` 直接 | Not first choice / 非首选 |
| `legion` | Older path / 偏旧路线 | Historically nice API / 历史 API 设计不错 | Not a good fresh adoption target now / 现在不适合作为新投入对象 | Do not adopt / 不采用 |
| `specs` | Older-generation ECS / 更老一代 ECS | Mature historical references / 历史资料多 | Wrong strategic timing / 战略时机不对 | Do not adopt / 不采用 |
| `edict` | Interesting but higher risk / 有意思但风险更高 | Rich features / 功能较丰富 | Less conservative than needed / 稳妥性不足 | Do not use as core path / 不作为核心路径 |
| `evenio` | Event-oriented / 事件导向 | Good for event flow / 适合事件流 | Not a render-residency solution / 不是渲染驻留管理方案 | Do not use as core path / 不作为核心路径 |

### Decision / 结论

1. If ECS is introduced, prefer `bevy_ecs`. / 如果要引入 ECS，优先选择 `bevy_ecs`。
2. If the team wants the thinnest possible layer, choose `hecs`. / 如果团队只需要最薄的一层，可以选 `hecs`。
3. Do not convert the authoritative CAD model to ECS. / 不要把权威 CAD 模型改造成 ECS。
4. Use ECS only for render-derived state, scheduling, and upload planning. / ECS 只用于渲染派生状态、调度和上传规划。

## 10. Proposed Role Of `bevy_ecs` / `bevy_ecs` 的建议角色

`bevy_ecs` should only own a local render world.  
`bevy_ecs` 只应接管一个局部的 render world。

### 10.1 What Goes Into The Render World / 哪些内容进入 render world

1. `RenderChunk` / 渲染块
2. `ChunkBounds` / 块边界
3. `ChunkDirtyFlags` / 块脏标记
4. `ChunkGpuResidency` / GPU 驻留状态
5. `ChunkUploadRange` / 上传区间
6. `ChunkVisibilityState` / 可见性状态
7. `ChunkPriority` / 优先级
8. `ChunkSourceRevision` / 源修订号
9. `FrameBudget` / 帧预算
10. `UploadBudget` / 上传预算
11. `HydrationBudget` / Hydration 预算
12. `AdapterCaps` / 设备能力
13. `ScenePerfCounters` / 场景性能计数器

### 10.2 What Must Stay Out / 哪些内容必须留在外面

1. `Document` / 权威文档
2. CAD command semantics / CAD 命令语义
3. collaboration source of truth / 协作权威状态
4. React shell state / React 外壳状态
5. authoring model ownership / 建模权威所有权

### 10.3 Suggested Initial Module Layout / 建议的初始模块布局

1. `hycad-core/src/render_world/mod.rs`
2. `hycad-core/src/render_world/components.rs`
3. `hycad-core/src/render_world/resources.rs`
4. `hycad-core/src/render_world/schedules.rs`
5. `hycad-core/src/render_world/systems/extract.rs`
6. `hycad-core/src/render_world/systems/upload.rs`
7. `hycad-core/src/render_world/systems/hydration.rs`
8. `hycad-core/src/render_world/systems/visibility.rs`
9. `hycad-core/src/render_world/bridge.rs`

Dependency policy / 依赖策略:

1. Add `bevy_ecs` as an optional dependency in `hycad-core`. / 在 `hycad-core` 中把 `bevy_ecs` 作为可选依赖引入。
2. Add a feature flag such as `render-ecs`. / 增加类似 `render-ecs` 的 feature flag。
3. Do not add `bevy_app` in this phase. / 这个阶段不要引入 `bevy_app`。
4. Keep renderer frame submission outside ECS. / 让最终的 renderer 帧提交逻辑保持在 ECS 外部。

## 11. Target Architecture / 目标架构

```text
Document / GeometryData / Commands / Collaboration
  -> revisioned extraction events
  -> render chunk builder
  -> render cache store
  -> optional bevy_ecs render world
  -> upload planner
  -> persistent GPU buffers + suballocation
  -> GPU culling + visible compaction + indirect draws
  -> frame submission
```

### 11.1 Required Properties / 必须具备的性质

1. Authoritative data remains authoritative. / 权威数据必须继续保持权威地位。
2. Render chunks are stable across frames and update only when dirty. / 渲染块必须跨帧稳定，仅在脏时更新。
3. AABB maintenance is incremental rather than full-scene per frame. / AABB 维护必须是增量的，而不是每帧全场景重建。
4. Visible count must control submitted draw count. / 可见数量必须控制最终提交的 draw 数量。
5. Loading must support snapshot-first and progressive hydration. / 加载必须支持快照优先和渐进式 hydration。
6. Telemetry must expose total vs visible vs submitted counts. / 遥测必须暴露 total、visible、submitted 三组计数。

## 12. Performance And Memory Targets / 性能与内存目标

These targets are execution targets for the 2026-04 plan and must be validated in browser, not only natively.  
这些目标是 2026-04 计划的执行目标，必须在浏览器端验证，而不能只看本地 native。

| Tier / 档位 | First Useful Render / 首个可用渲染 | Steady Pan/Zoom P95 / 平移缩放 P95 | Layer Toggle P95 / 图层切换 P95 | Notes / 说明 |
| --- | ---: | ---: | ---: | --- |
| `100k` | `<= 1000 ms` from snapshot / 快照打开 `<= 1000 ms` | `<= 16.6 ms` | `<= 120 ms` | Full-fidelity target / 全保真目标 |
| `500k` | `<= 1500 ms` from snapshot / 快照打开 `<= 1500 ms` | `<= 16.6 ms` on capable GPU, `<= 25 ms` fallback / 高配 GPU `<= 16.6 ms`，回退模式 `<= 25 ms` | `<= 180 ms` | Chunked submission required / 必须采用分块提交 |
| `1M` | `<= 2000 ms` first useful render from snapshot / 快照首个可用渲染 `<= 2000 ms` | `<= 20 ms` on capable GPU, `<= 33 ms` fallback / 高配 GPU `<= 20 ms`，回退模式 `<= 33 ms` | `<= 250 ms` | Requires chunking, compaction, residency control / 必须具备 chunk、compaction、residency 控制 |

Memory principles / 内存原则:

1. Avoid holding duplicate full-scene CPU arrays once chunks are GPU-resident. / 一旦 chunk 已经驻留 GPU，应避免同时保留重复的全场景 CPU 数组。
2. Bound working set through chunk residency rather than full duplication. / 通过 chunk residency 控制工作集，而不是靠全量复制。
3. Treat raw `1M` DXF import as a background pipeline, not the fast-open path. / 把原始 `1M` DXF 导入视为后台流程，而不是快打开路径。

## 13. Public Internet Deployment On A PC / 在 PC 上公网部署 WebGPU 程序

### 13.1 Short Answer / 直接回答

Yes, it needs improvements.  
需要改进。

The most important point is this: if this project is served as a web app, WebGPU rendering happens on the visitor's browser and GPU, not on the PC that hosts the site.  
最重要的一点是：如果这个项目以 Web 应用形式发布，那么 WebGPU 渲染发生在访问者自己的浏览器和 GPU 上，而不是部署站点的那台 PC 的 GPU 替所有人渲染。

If you expect the host PC GPU to render frames for remote users, that is a different architecture such as remote rendering or streaming, and it is not the current architecture.  
如果你的预期是让部署机器的 GPU 为远端用户统一渲染，那就是另一套架构，例如远程渲染或流式传输，而不是当前这套架构。

### 13.2 Must-Have Improvements / 必做改进项

1. Serve the site over HTTPS with a valid certificate, because WebGPU is a secure-context feature on the web. / 必须使用带有效证书的 HTTPS 发布，因为 WebGPU 在 Web 上要求安全上下文。
2. Use a reverse proxy such as Caddy or Nginx for TLS termination, static asset caching, compression, and MIME correctness for `.wasm`. / 使用 Caddy 或 Nginx 之类的反向代理做 TLS 终止、静态资源缓存、压缩以及 `.wasm` 的 MIME 配置。
3. Use `WSS` for collaboration or realtime APIs when exposed publicly. / 若要公网开放协作或实时 API，必须使用 `WSS`。
4. Add compatibility gating and fallback paths, because browser support still varies in practice even if WebGPU coverage has improved. / 必须加入兼容性门控和回退路径，因为虽然 WebGPU 支持度在提升，但实际浏览器能力仍有差异。
5. If you plan to use `SharedArrayBuffer`, WASM threads, or aggressive worker paths, enable cross-origin isolation with `COOP` and `COEP`. / 如果计划使用 `SharedArrayBuffer`、WASM 线程或更激进的 worker 路径，就必须启用 `COOP` 和 `COEP` 形成跨源隔离。
6. Add auth, rate limiting, logging, and restart supervision if the PC is exposed to the public internet. / 如果这台 PC 需要暴露在公网，就必须补齐鉴权、限流、日志和进程守护。
7. Plan for firewall, NAT, domain, and dynamic DNS or static IP. / 需要规划防火墙、NAT、域名以及动态 DNS 或固定公网 IP。
8. Prefer cloud or VPS hosting for public production traffic; a single PC host is acceptable for demos or small internal deployments, but it is fragile for public production. / 面向公网正式流量时，优先使用云或 VPS；单台 PC 更适合 demo 或小规模内部环境，不适合作为脆弱但长期的生产公网源站。

### 13.3 Practical Deployment Recommendation / 实际部署建议

For internal demo or limited beta / 对内部演示或小范围测试:

1. Put Caddy/Nginx in front. / 前置 Caddy 或 Nginx。
2. Terminate HTTPS there. / 在代理层终止 HTTPS。
3. Serve static web assets with compression and cache headers. / 为静态资源开启压缩和缓存头。
4. Proxy API and websocket traffic with `WSS`. / 通过 `WSS` 代理 API 和 websocket。
5. Use a service manager for the backend process. / 用服务管理器托管后端进程。

For public production / 对正式公网生产:

1. Separate static assets, API, and collaboration services. / 将静态资源、API 和协作服务拆分部署。
2. Put static assets on CDN or at least behind a hardened reverse proxy. / 静态资源放到 CDN，至少也要经过加固的反向代理。
3. Keep browser compatibility fallback active. / 保持浏览器兼容回退逻辑始终有效。
4. Add structured logs, metrics, health checks, and restart policies. / 加入结构化日志、指标、健康检查和重启策略。

### 13.4 Current Best-Practice Notes Re-Checked / 已复核的当前最佳实践说明

1. MDN still documents WebGPU as secure-context-only and not baseline everywhere. / MDN 仍然把 WebGPU 标为仅安全上下文可用，且并非所有环境都属于基线能力。
2. `SharedArrayBuffer` usage on the web still requires cross-origin isolation in modern browsers. / 在现代浏览器中，`SharedArrayBuffer` 的使用仍然要求跨源隔离。

## 14. Job Checklist Overview / Job 执行清单总览

The following job groups are written in the same operational style as the checklist-style docs already present in `docs/`.  
下面的 Job 分组按现有 `docs/` 目录中常见的 checklist 风格编写，便于直接执行和勾选。

## JOB-P0 Baseline And Telemetry / 基线与观测

- [ ] `JOB-P0-001` Freeze benchmark scene matrix / 冻结基准场景矩阵
- [ ] `JOB-P0-002` Build browser large-scene perf runner / 建立浏览器大场景性能执行器
- [ ] `JOB-P0-003` Add render-path telemetry counters / 增加渲染路径遥测计数器

## JOB-P1 Render Chunk Layer / 渲染分块层

- [ ] `JOB-P1-001` Define `RenderChunk` contract / 定义 `RenderChunk` 契约
- [ ] `JOB-P1-002` Add incremental extraction from `Document` / 从 `Document` 增量抽取
- [ ] `JOB-P1-003` Introduce explicit `RenderCache` ownership / 引入显式的 `RenderCache` 所有权层

## JOB-P2 Upload Path And Buffers / 上传路径与缓冲策略

- [ ] `JOB-P2-001` Replace full-scene uploads with range uploads / 用区间上传替代全量上传
- [ ] `JOB-P2-002` Standardize staging strategy / 标准化 staging 策略
- [ ] `JOB-P2-003` Add explicit capacity planning / 加入显式容量规划

## JOB-P3 Visibility And Submission / 可见性与提交链路

- [ ] `JOB-P3-001` Fix indirect count semantics / 修正 indirect count 语义
- [ ] `JOB-P3-002` Dispatch GPU culling in frame path / 在主帧路径中调度 GPU culling
- [ ] `JOB-P3-003` Add visible-instance compaction / 增加可见实例 compaction
- [ ] `JOB-P3-004` Make AABB maintenance incremental / 将 AABB 维护改为增量方式

## JOB-P4 Loading And Hydration / 加载与 Hydration

- [ ] `JOB-P4-001` Promote snapshot-first open path / 推进快照优先打开路径
- [ ] `JOB-P4-002` Add chunked hydration / 增加分块 hydration
- [ ] `JOB-P4-003` Move raw DXF import to background pipeline / 将原始 DXF 导入迁移到后台流程

## JOB-P5 Controlled `bevy_ecs` Pilot / 受控 `bevy_ecs` 试点

- [ ] `JOB-P5-001` Add optional `bevy_ecs` dependency / 增加可选 `bevy_ecs` 依赖
- [ ] `JOB-P5-002` Define render-world components and resources / 定义 render-world 组件和资源
- [ ] `JOB-P5-003` Implement ECS schedules for extraction and upload planning / 为抽取和上传规划实现 ECS schedules
- [ ] `JOB-P5-004` Bridge existing invalidations into ECS / 将现有失效事件桥接到 ECS
- [ ] `JOB-P5-005` Compare ECS and non-ECS paths / 比较 ECS 与非 ECS 路径

## JOB-P6 QA, Gates, And Rollback / QA、门禁与回滚

- [ ] `JOB-P6-001` Build large-scene correctness suite / 建立大场景正确性测试套件
- [ ] `JOB-P6-002` Add performance regression gates / 增加性能回归门禁
- [ ] `JOB-P6-003` Add rollback switches / 增加回滚开关

## JOB-D0 Public Deployment Hardening / 公网部署加固

- [ ] `JOB-D0-001` Add HTTPS and reverse proxy fronting / 增加 HTTPS 与反向代理
- [ ] `JOB-D0-002` Harden public API and websocket access / 加固公网 API 与 websocket 访问
- [ ] `JOB-D0-003` Enable cross-origin isolation where needed / 在需要时启用跨源隔离
- [ ] `JOB-D0-004` Add operations, observability, and restart policies / 增加运维、可观测性与重启策略

## 15. Detailed Job Specifications / 详细 Job 说明

### `JOB-P0-001` Freeze benchmark scene matrix / 冻结基准场景矩阵

- Goal / 目标:
  - Build a canonical `100k / 500k / 1M` benchmark corpus. / 建立规范化的 `100k / 500k / 1M` 基准场景语料。
- Why / 原因:
  - Without a fixed corpus, performance discussions become anecdotal. / 没有固定语料，性能讨论就会沦为口头印象。
- Steps / 步骤:
  1. Use `scripts/generate_synthetic_dxf.py` to generate synthetic scenes. / 使用 `scripts/generate_synthetic_dxf.py` 生成合成场景。
  2. Add one or more real-world anonymized scenes if licensing allows. / 若许可允许，加入一到多个匿名化真实场景。
  3. Record hardware and browser metadata alongside reports. / 在报告中记录硬件和浏览器元数据。
- Deliverables / 交付物:
  1. Benchmark manifest under `artifacts/perf-large-scenes/`. / `artifacts/perf-large-scenes/` 下的基准清单。
  2. Scene naming convention document. / 场景命名规范文档。
- Acceptance / 验收标准:
  1. The same corpus can be reproduced locally and in CI. / 本地和 CI 都可以复现同一套语料。
  2. Every report includes scene ID, entity count, browser, GPU, and timestamp. / 每份报告都包含场景 ID、实体数、浏览器、GPU 和时间戳。

### `JOB-P0-002` Build browser large-scene perf runner / 建立浏览器大场景性能执行器

- Goal / 目标:
  - Measure open, first render, pan, zoom, and layer toggle in browser. / 在浏览器中测量打开、首帧、平移、缩放和图层切换。
- Why / 原因:
  - Native measurements are not enough for a cloud CAD product. / 对云 CAD 产品来说，native 测量远远不够。
- Steps / 步骤:
  1. Add a browser perf harness or route. / 增加浏览器性能测试入口或专用路由。
  2. Capture P50, P95, and worst-frame spikes. / 采集 P50、P95 和最差帧尖峰。
  3. Store reports in `artifacts/unified-frontend/`. / 将报告存入 `artifacts/unified-frontend/`。
- Deliverables / 交付物:
  1. Browser perf script. / 浏览器性能脚本。
  2. Large-scene report schema. / 大场景报告结构定义。
- Acceptance / 验收标准:
  1. A single command can produce `100k / 500k / 1M` reports. / 单条命令可生成 `100k / 500k / 1M` 报告。
  2. Reports can be diffed over time. / 报告可做时序对比。

### `JOB-P0-003` Add render-path telemetry counters / 增加渲染路径遥测计数器

- Goal / 目标:
  - Make the hot path observable. / 让热点路径变得可观测。
- Why / 原因:
  - The team must know total instances, visible instances, submitted instances, upload bytes, and hydration backlog every run. / 团队必须知道每次运行中的总实例数、可见实例数、提交实例数、上传字节数和 hydration backlog。
- Steps / 步骤:
  1. Add counters for extracted chunks, dirty chunks, uploaded bytes, visible count, submitted count, and evictions. / 增加抽取块数、脏块数、上传字节数、可见数、提交数和驱逐数等计数器。
  2. Expose them in logs and diagnostics UI. / 在日志和诊断 UI 中暴露这些计数器。
- Deliverables / 交付物:
  1. Telemetry schema. / 遥测结构定义。
  2. Diagnostics rendering panel or export. / 诊断面板或导出接口。
- Acceptance / 验收标准:
  1. Every frame can explain why cost is high. / 每帧都能解释为什么耗时高。
  2. GPU-driven path can be audited without guesswork. / GPU 驱动路径无需猜测即可审计。

### `JOB-P1-001` Define `RenderChunk` contract / 定义 `RenderChunk` 契约

- Goal / 目标:
  - Create a stable render-facing unit smaller than the whole scene. / 建立比全场景更小、且稳定的渲染单元。
- Why / 原因:
  - Million-primitives cannot be managed effectively as one monolithic batch. / 百万图元不能用单一大 batch 有效管理。
- Steps / 步骤:
  1. Define chunk identity, revision, bounds, primitive counts, and layer mask. / 定义 chunk 身份、修订号、边界、图元计数和图层掩码。
  2. Keep chunk payloads POD-friendly for upload. / 保持 chunk 负载适合 POD 上传。
  3. Split line, circle, and text data explicitly. / 显式区分 line、circle 和 text 数据。
- Deliverables / 交付物:
  1. Chunk structs and serialization shape. / Chunk 结构体和序列化形态。
  2. Design note in code comments or module docs. / 代码注释或模块文档中的设计说明。
- Acceptance / 验收标准:
  1. Chunks can be rebuilt independently. / Chunk 可以独立重建。
  2. Chunks have stable IDs and revision semantics. / Chunk 具备稳定 ID 和修订语义。

### `JOB-P1-002` Add incremental extraction from `Document` / 从 `Document` 增量抽取

- Goal / 目标:
  - Rebuild only dirty chunks instead of rebuilding global batches. / 只重建脏块，而不是重建全局 batch。
- Why / 原因:
  - Large-scene editing must not force broad invalidation. / 大场景编辑不能触发大面积失效。
- Steps / 步骤:
  1. Introduce revision tracking for entity, layer, and block changes. / 为实体、图层和块变更引入修订跟踪。
  2. Map changes to affected chunks. / 将变更映射到受影响的 chunk。
  3. Rebuild only the dirty chunk set. / 只重建脏块集合。
- Deliverables / 交付物:
  1. Invalidation graph or mapping layer. / 失效图或映射层。
  2. Dirty extraction code path. / 脏块抽取代码路径。
- Acceptance / 验收标准:
  1. Small edits produce bounded rebuild work. / 小范围编辑产生有界的重建成本。
  2. Unrelated chunks remain untouched. / 不相关的块不会被触碰。

### `JOB-P1-003` Introduce explicit `RenderCache` ownership / 引入显式的 `RenderCache` 所有权层

- Goal / 目标:
  - Separate authoritative geometry from render-derived storage. / 将权威几何数据与渲染派生存储分离。
- Why / 原因:
  - The renderer needs disposable, rebuildable state. / 渲染器需要可丢弃、可重建的状态层。
- Steps / 步骤:
  1. Add a `RenderCache` or equivalent manager. / 增加 `RenderCache` 或等价管理器。
  2. Move large temporary arrays under cache ownership. / 把大临时数组纳入缓存层所有权。
  3. Document cache lifecycle. / 文档化缓存生命周期。
- Deliverables / 交付物:
  1. Render cache module. / 渲染缓存模块。
  2. Cache statistics API. / 缓存统计 API。
- Acceptance / 验收标准:
  1. Cache can be torn down independently of `Document`. / 缓存可以独立于 `Document` 销毁和重建。
  2. Renderer no longer conflates authoritative state and derived state. / 渲染器不再混淆权威状态与派生状态。

### `JOB-P2-001` Replace full-scene uploads with range uploads / 用区间上传替代全量上传

- Goal / 目标:
  - Upload only changed data ranges. / 只上传变更的数据区间。
- Why / 原因:
  - Full-scene uploads do not scale to `500k` and `1M`. / 全量上传无法扩展到 `500k` 和 `1M`。
- Steps / 步骤:
  1. Introduce suballocation for line, circle, and text buffers. / 为 line、circle、text buffer 引入子分配。
  2. Track chunk-to-buffer offsets. / 跟踪 chunk 到 buffer 的偏移关系。
  3. Upload dirty ranges only. / 只上传脏区间。
- Deliverables / 交付物:
  1. Buffer layout plan. / Buffer 布局方案。
  2. Dirty-range upload path. / 脏区间上传路径。
- Acceptance / 验收标准:
  1. Local edits no longer upload the entire scene. / 局部编辑不再上传整个场景。
  2. Upload bytes per frame become measurable and bounded. / 每帧上传字节数变得可度量且有上界。

### `JOB-P2-002` Standardize staging strategy / 标准化 staging 策略

- Goal / 目标:
  - Use an explicit staging policy for many small writes. / 为大量小写入建立明确的 staging 策略。
- Why / 原因:
  - Ad-hoc queue writes become a hidden bottleneck. / 零散的 queue 写入会成为隐蔽瓶颈。
- Steps / 步骤:
  1. Adopt `wgpu::util::StagingBelt` or a documented equivalent. / 采用 `wgpu::util::StagingBelt` 或文档化的等价方案。
  2. Batch staging per frame. / 以帧为单位批处理 staging。
  3. Record staging flush cost in telemetry. / 在遥测中记录 staging flush 成本。
- Deliverables / 交付物:
  1. Upload policy note. / 上传策略说明。
  2. Staging instrumentation. / Staging 监测代码。
- Acceptance / 验收标准:
  1. The upload path is deterministic and auditable. / 上传路径可预测且可审计。
  2. Small writes do not explode queue overhead. / 大量小写入不会放大 queue 开销。

### `JOB-P2-003` Add explicit capacity planning / 加入显式容量规划

- Goal / 目标:
  - Remove hidden capacity ceilings such as `100_000`. / 清除类似 `100_000` 这种隐含容量上限。
- Why / 原因:
  - Large scenes need explicit planning and fallback. / 大场景需要显式的容量规划和回退逻辑。
- Steps / 步骤:
  1. Replace hardcoded default capacity with config-driven sizing. / 用配置驱动的容量替代硬编码默认值。
  2. Derive capacities from benchmark tiers. / 基于基准场景档位推导容量。
  3. Log adapter limits and fallback decisions. / 记录设备限制和回退决策。
- Deliverables / 交付物:
  1. Capacity config. / 容量配置。
  2. Adapter-capability logging. / 设备能力日志。
- Acceptance / 验收标准:
  1. The renderer never silently falls back due to hidden limits. / 渲染器不会因为隐藏上限而静默退化。
  2. Capacity decisions are visible in diagnostics. / 容量决策在诊断中可见。

### `JOB-P3-001` Fix indirect count semantics / 修正 indirect count 语义

- Goal / 目标:
  - Make visible count control submitted draw count. / 让可见数量控制实际 draw 提交数量。
- Why / 原因:
  - Current shader logic writes total count into indirect args. / 当前 shader 逻辑把总数写入 indirect 参数。
- Steps / 步骤:
  1. Change culling shader to produce visible count. / 修改 culling shader 产出可见数量。
  2. Stop writing total instance count into indirect commands in the main render path. / 停止在主渲染路径中用总实例数写 indirect command。
  3. Add correctness tests for `total`, `visible`, and `submitted`. / 增加 `total`、`visible`、`submitted` 的正确性测试。
- Deliverables / 交付物:
  1. Updated shader logic. / 更新后的 shader 逻辑。
  2. Visibility correctness tests. / 可见性正确性测试。
- Acceptance / 验收标准:
  1. Hidden instances do not count toward submitted draw work. / 不可见实例不计入最终提交工作量。
  2. Telemetry clearly shows `total >= visible == submitted` in the filtered pass. / 遥测中清晰体现过滤后 `total >= visible == submitted`。

### `JOB-P3-002` Dispatch GPU culling in frame path / 在主帧路径中调度 GPU culling

- Goal / 目标:
  - Make GPU culling part of the authoritative frame path. / 让 GPU culling 成为权威帧路径的一部分。
- Why / 原因:
  - The compute pass exists but is not fully wired into frame submission. / Compute pass 已经存在，但并未真正接入帧提交流程。
- Steps / 步骤:
  1. Dispatch `GpuCullingSystem::cull()` when GPU-driven mode is enabled. / 开启 GPU-driven 模式时调度 `GpuCullingSystem::cull()`。
  2. Ensure encoder ordering is correct. / 确保 encoder 顺序正确。
  3. Keep CPU culling as a fallback and correctness reference. / 保留 CPU culling 作为回退和正确性参考。
- Deliverables / 交付物:
  1. Integrated GPU culling dispatch path. / 已集成的 GPU culling 调度路径。
  2. Capability-gated fallback path. / 基于能力门控的回退路径。
- Acceptance / 验收标准:
  1. GPU culling work is visible in logs or traces. / GPU culling 工作在日志或 trace 中可见。
  2. GPU and CPU paths match visually. / GPU 与 CPU 路径在视觉上保持一致。

### `JOB-P3-003` Add visible-instance compaction / 增加可见实例 compaction

- Goal / 目标:
  - Reduce downstream work to visible instances only. / 将后续处理工作量压缩到仅可见实例。
- Why / 原因:
  - Visibility masks alone do not necessarily reduce submission cost enough. / 只有 visibility mask 并不一定足以大幅降低提交成本。
- Steps / 步骤:
  1. Implement visible-index or visible-instance compaction. / 实现可见索引或可见实例 compaction。
  2. Choose a path compatible with adapter support. / 选择与设备能力兼容的实现路径。
  3. Measure compaction cost versus submission savings. / 衡量 compaction 成本与提交收益。
- Deliverables / 交付物:
  1. Compaction path implementation. / Compaction 路径实现。
  2. A/B measurements. / A/B 对比测量结果。
- Acceptance / 验收标准:
  1. Off-screen large scenes materially reduce submitted work. / 大量离屏场景会实质降低提交工作量。
  2. Frame cost correlates with visible set more than total set. / 帧耗时与可见集合的相关性高于与总集合的相关性。

### `JOB-P3-004` Make AABB maintenance incremental / 将 AABB 维护改为增量方式

- Goal / 目标:
  - Remove per-frame full AABB rebuilds. / 去掉每帧全量 AABB 重建。
- Why / 原因:
  - Full AABB rebuild is O(N) work that scales poorly. / 全量 AABB 重建是 O(N) 工作，扩展性很差。
- Steps / 步骤:
  1. Cache chunk bounds by revision. / 以修订号缓存 chunk 边界。
  2. Update bounds only when geometry changes. / 仅在几何变化时更新边界。
  3. Upload changed AABB ranges only. / 只上传变化的 AABB 区间。
- Deliverables / 交付物:
  1. Incremental bounds path. / 增量边界维护路径。
  2. AABB update telemetry. / AABB 更新遥测。
- Acceptance / 验收标准:
  1. Steady pan/zoom does not rebuild all AABBs. / 稳态平移缩放不会重建全部 AABB。
  2. Only dirty chunks trigger bounds updates. / 只有脏块会触发边界更新。

### `JOB-P4-001` Promote snapshot-first open path / 推进快照优先打开路径

- Goal / 目标:
  - Make snapshot open the default repeat-open path. / 让快照打开成为重复打开的默认路径。
- Why / 原因:
  - Re-parsing raw DXF every time is too expensive. / 每次重新解析原始 DXF 代价过高。
- Steps / 步骤:
  1. Persist snapshot or shard outputs after import. / 导入后持久化快照或分片产物。
  2. Prefer snapshot open when available. / 一旦存在快照则优先使用快照打开。
  3. Version the snapshot schema. / 为快照结构加版本。
- Deliverables / 交付物:
  1. Snapshot schema and versioning policy. / 快照结构与版本策略。
  2. Snapshot-first open path. / 快照优先打开路径。
- Acceptance / 验收标准:
  1. Repeat opens no longer default to raw DXF parse. / 重复打开不再默认重新解析原始 DXF。
  2. Schema mismatches are explicit and safe. / 模式版本不匹配时行为明确且安全。

### `JOB-P4-002` Add chunked hydration / 增加分块 hydration

- Goal / 目标:
  - Render useful content before all data is fully hydrated. / 在全部数据完成 hydration 之前先渲染出可用内容。
- Why / 原因:
  - Million-scale scenes need progressive availability. / 百万级场景必须支持渐进式可用。
- Steps / 步骤:
  1. Decode snapshots in chunk batches. / 以 chunk 批次解码快照。
  2. Make early chunks visible as soon as possible. / 尽早让首批 chunk 可见。
  3. Continue hydration asynchronously in the background. / 在后台异步继续 hydration。
- Deliverables / 交付物:
  1. Hydration scheduler. / Hydration 调度器。
  2. Progress and backlog telemetry. / 进度和 backlog 遥测。
- Acceptance / 验收标准:
  1. First useful render happens before full hydration completes. / 首个可用渲染先于完整 hydration 完成。
  2. Progress is visible to the user and to diagnostics. / 进度对用户和诊断均可见。

### `JOB-P4-003` Move raw DXF import to background pipeline / 将原始 DXF 导入迁移到后台流程

- Goal / 目标:
  - Prevent large imports from blocking the UI thread. / 避免大导入阻塞 UI 线程。
- Why / 原因:
  - Raw `1M` DXF import is measured in tens of seconds today. / 当前原始 `1M` DXF 导入已达到十几秒量级。
- Steps / 步骤:
  1. Move parse and snapshot generation into worker/background paths where supported. / 在支持的平台上把解析和快照生成移动到 worker 或后台路径。
  2. Stream progress to the frontend. / 将进度流式反馈给前端。
  3. Produce reusable snapshot shards as output. / 产出可复用的快照分片。
- Deliverables / 交付物:
  1. Background import path. / 后台导入路径。
  2. Progress reporting API. / 进度上报接口。
- Acceptance / 验收标准:
  1. UI remains responsive during import. / 导入期间 UI 保持响应。
  2. Import artifacts can be reopened through the snapshot path. / 导入产物可以通过快照路径再次打开。

### `JOB-P5-001` Add optional `bevy_ecs` dependency / 增加可选 `bevy_ecs` 依赖

- Goal / 目标:
  - Introduce ECS without changing the application foundation. / 在不改变应用基础架构的前提下引入 ECS。
- Why / 原因:
  - The team needs a local scheduler experiment, not a platform migration. / 团队需要的是局部调度实验，而不是平台迁移。
- Steps / 步骤:
  1. Add `bevy_ecs` as an optional dependency in `hycad-core`. / 在 `hycad-core` 中把 `bevy_ecs` 作为可选依赖。
  2. Gate it behind `render-ecs` or an equivalent feature. / 用 `render-ecs` 或等价 feature 做门控。
  3. Keep `bevy_app` out. / 不引入 `bevy_app`。
- Deliverables / 交付物:
  1. Cargo feature and module skeleton. / Cargo feature 和模块骨架。
  2. Kill switch for ECS path. / ECS 路径的 kill switch。
- Acceptance / 验收标准:
  1. Workspace still builds without application-lifecycle migration. / workspace 在不迁移应用生命周期的前提下仍可构建。
  2. ECS path can be disabled cleanly. / ECS 路径可以干净关闭。

### `JOB-P5-002` Define render-world components and resources / 定义 render-world 组件和资源

- Goal / 目标:
  - Represent render-derived state inside ECS. / 在 ECS 内部表达渲染派生状态。
- Why / 原因:
  - ECS is useful only if it organizes dirty-state transitions and planning. / 只有当 ECS 能组织脏状态转移和规划时，它才有价值。
- Steps / 步骤:
  1. Define chunk components, bounds components, visibility components, and residency components. / 定义块组件、边界组件、可见性组件和驻留组件。
  2. Define resources for budgets, adapter caps, and telemetry sinks. / 定义预算、设备能力和遥测汇聚资源。
  3. Document ownership boundaries. / 文档化所有权边界。
- Deliverables / 交付物:
  1. Component and resource modules. / 组件和资源模块。
  2. Ownership contract note. / 所有权契约说明。
- Acceptance / 验收标准:
  1. No authoritative CAD data is moved into ECS unnecessarily. / 权威 CAD 数据不会被无意义地搬入 ECS。
  2. Every component has a clear source-of-truth mapping. / 每个组件都能映射到明确的 source of truth。

### `JOB-P5-003` Implement ECS schedules for extraction and upload planning / 为抽取和上传规划实现 ECS schedules

- Goal / 目标:
  - Use ECS where it reduces coordination complexity. / 在能够降低协调复杂度的地方使用 ECS。
- Why / 原因:
  - Render extraction, upload planning, and hydration are scheduling-heavy. / 渲染抽取、上传规划和 hydration 都是调度密集型问题。
- Steps / 步骤:
  1. Add schedules for dirty extraction. / 增加脏块抽取 schedule。
  2. Add schedules for upload planning and hydration planning. / 增加上传规划和 hydration 规划 schedule。
  3. Keep final frame submission in the existing renderer. / 最终帧提交保留在现有 renderer 中。
- Deliverables / 交付物:
  1. ECS schedules and systems. / ECS schedules 和 systems。
  2. Bridge layer from renderer/cache to ECS world. / renderer/cache 到 ECS world 的桥接层。
- Acceptance / 验收标准:
  1. ECS output matches the non-ECS reference path. / ECS 输出与非 ECS 参考路径一致。
  2. ECS does not regress frame cost. / ECS 不得造成帧耗时回退。

### `JOB-P5-004` Bridge existing invalidations into ECS / 将现有失效事件桥接到 ECS

- Goal / 目标:
  - Feed ECS from existing authoritative invalidation events. / 让 ECS 消费现有权威层的失效事件。
- Why / 原因:
  - ECS must stay downstream of `Document`, not become the new source of truth. / ECS 必须位于 `Document` 下游，不能成为新的 source of truth。
- Steps / 步骤:
  1. Convert document/layer/block changes into render-world updates. / 把 document、layer、block 变更转换成 render-world 更新。
  2. Keep data flow one-way into the render layer. / 保持数据单向流入渲染层。
  3. Add traceability in diagnostics. / 在诊断中增加可追踪性。
- Deliverables / 交付物:
  1. Event bridge. / 事件桥接层。
  2. Diagnostics traces or logs. / 诊断 trace 或日志。
- Acceptance / 验收标准:
  1. ECS never mutates `Document` directly. / ECS 永远不直接修改 `Document`。
  2. Upstream and downstream ownership remain clear. / 上下游所有权边界清晰。

### `JOB-P5-005` Compare ECS and non-ECS paths / 比较 ECS 与非 ECS 路径

- Goal / 目标:
  - Avoid adopting ECS for aesthetics rather than value. / 避免因为“看起来先进”而采用 ECS。
- Why / 原因:
  - ECS adds complexity and must justify itself. / ECS 会增加复杂度，必须证明其价值。
- Steps / 步骤:
  1. A/B test ECS and non-ECS schedulers on the same corpus. / 在相同语料上对 ECS 和非 ECS 调度器做 A/B 测试。
  2. Compare frame cost, code complexity, and maintainability. / 比较帧耗时、代码复杂度和可维护性。
  3. Write a go/no-go decision memo. / 写出 go/no-go 决策备忘录。
- Deliverables / 交付物:
  1. Comparative benchmark report. / 对比基准报告。
  2. Adoption decision record. / 采用决策记录。
- Acceptance / 验收标准:
  1. `bevy_ecs` stays only if it improves orchestration without hurting budgets. / 只有当 `bevy_ecs` 能改善编排且不伤害预算时才保留。
  2. The team can explain why ECS is kept or removed. / 团队能清楚说明为何保留或放弃 ECS。

### `JOB-P6-001` Build large-scene correctness suite / 建立大场景正确性测试套件

- Goal / 目标:
  - Prevent optimization from corrupting rendering correctness. / 防止优化破坏渲染正确性。
- Why / 原因:
  - Million-scale optimization raises correctness risk sharply. / 百万级优化会显著提高正确性风险。
- Steps / 步骤:
  1. Add golden or reference tests for line, circle, text, layer visibility, and selection overlays. / 为 line、circle、text、图层可见性和选择覆盖层增加 golden 或参考测试。
  2. Compare GPU-driven and CPU reference outputs. / 比较 GPU 驱动与 CPU 参考输出。
  3. Include extreme zoom and degenerate geometry cases. / 包含极端缩放和退化几何情况。
- Deliverables / 交付物:
  1. Correctness suite. / 正确性测试套件。
  2. Failure diagnostics. / 失败诊断输出。
- Acceptance / 验收标准:
  1. Visual equivalence is enforced within tolerance. / 在容差内强制保证视觉等价。
  2. Regressions fail loudly and reproducibly. / 回归能稳定且明确地失败。

### `JOB-P6-002` Add performance regression gates / 增加性能回归门禁

- Goal / 目标:
  - Stop silent performance regressions. / 防止性能静默回退。
- Why / 原因:
  - Large-scene performance must be defended continuously. / 大场景性能必须持续防守。
- Steps / 步骤:
  1. Gate first useful render, steady frame cost, upload bytes, and hydration backlog. / 为首个可用渲染、稳态帧耗时、上传字节数和 hydration backlog 建立门禁。
  2. Track P50, P95, and worst-case spikes. / 跟踪 P50、P95 和最差尖峰。
  3. Store reports with artifacts. / 将报告与 artifacts 一起存档。
- Deliverables / 交付物:
  1. Regression scripts and thresholds. / 回归脚本和阈值。
  2. Artifact report format. / Artifact 报告格式。
- Acceptance / 验收标准:
  1. Merge cannot silently degrade large-scene performance. / 合并流程不能静默引入大场景性能回退。
  2. Failures point to the right metric group. / 失败时能定位到正确的指标组。

### `JOB-P6-003` Add rollback switches / 增加回滚开关

- Goal / 目标:
  - Keep releases safe while the new path stabilizes. / 在新路径稳定前保持发布安全。
- Why / 原因:
  - GPU-driven and ECS-based paths may need staged rollout. / GPU 驱动和 ECS 路径可能需要分阶段发布。
- Steps / 步骤:
  1. Keep CPU culling fallback. / 保留 CPU culling 回退。
  2. Keep non-ECS scheduling fallback. / 保留非 ECS 调度回退。
  3. Keep non-GPU-driven fallback when adapter caps are insufficient. / 在设备能力不足时保留非 GPU-driven 回退。
- Deliverables / 交付物:
  1. Runtime or build-time feature switches. / 运行时或构建时特性开关。
  2. Rollback documentation. / 回滚文档。
- Acceptance / 验收标准:
  1. New paths can be disabled without emergency rewrites. / 新路径可以在不紧急改代码的情况下关闭。
  2. Rollback behavior is testable. / 回滚行为可测试。

### `JOB-D0-001` Add HTTPS and reverse proxy fronting / 增加 HTTPS 与反向代理

- Goal / 目标:
  - Make public WebGPU hosting viable. / 让 WebGPU 在公网托管可用。
- Why / 原因:
  - WebGPU on the web requires secure context. / Web 上的 WebGPU 要求安全上下文。
- Steps / 步骤:
  1. Put Caddy or Nginx in front of the app. / 在应用前加 Caddy 或 Nginx。
  2. Configure TLS with a valid certificate. / 配置有效证书的 TLS。
  3. Serve `.wasm`, `.js`, and static assets with proper MIME and caching. / 为 `.wasm`、`.js` 和静态资源配置正确的 MIME 与缓存。
- Deliverables / 交付物:
  1. Reverse proxy config. / 反向代理配置。
  2. HTTPS deployment note. / HTTPS 部署说明。
- Acceptance / 验收标准:
  1. Public clients can open the app over HTTPS. / 公网客户端能通过 HTTPS 打开应用。
  2. WebGPU can initialize on supported browsers. / 支持的浏览器上 WebGPU 能成功初始化。

### `JOB-D0-002` Harden public API and websocket access / 加固公网 API 与 websocket 访问

- Goal / 目标:
  - Make public access operationally safe. / 让公网访问在运维上可控安全。
- Why / 原因:
  - A public PC-hosted service without rate limiting or auth is fragile. / 暴露在公网的 PC 服务如果没有鉴权和限流，非常脆弱。
- Steps / 步骤:
  1. Add auth where required. / 在需要的地方增加鉴权。
  2. Use `WSS` for websocket endpoints. / websocket 端点使用 `WSS`。
  3. Add rate limiting and request logging. / 增加限流和请求日志。
- Deliverables / 交付物:
  1. Hardened proxy or backend config. / 加固后的代理或后端配置。
  2. Security checklist. / 安全清单。
- Acceptance / 验收标准:
  1. Public endpoints are not exposed without basic controls. / 公网端点不会在缺少基础防护的情况下暴露。
  2. Abuse or failure patterns are visible in logs. / 滥用和异常模式在日志中可见。

### `JOB-D0-003` Enable cross-origin isolation where needed / 在需要时启用跨源隔离

- Goal / 目标:
  - Prepare for worker-heavy and threaded fast paths. / 为 worker 密集和线程化快速路径做好准备。
- Why / 原因:
  - `SharedArrayBuffer` and some high-performance web patterns require cross-origin isolation. / `SharedArrayBuffer` 以及部分高性能 Web 模式要求跨源隔离。
- Steps / 步骤:
  1. Audit whether WASM threads, `SharedArrayBuffer`, or related paths are planned. / 审计是否计划使用 WASM 线程、`SharedArrayBuffer` 或相关路径。
  2. If yes, configure `Cross-Origin-Opener-Policy` and `Cross-Origin-Embedder-Policy`. / 如果需要，则配置 `Cross-Origin-Opener-Policy` 和 `Cross-Origin-Embedder-Policy`。
  3. Verify third-party assets do not break isolation. / 验证第三方资源不会破坏隔离。
- Deliverables / 交付物:
  1. Header policy. / 响应头策略。
  2. Compatibility verification notes. / 兼容性验证记录。
- Acceptance / 验收标准:
  1. Required worker/thread features run under the intended deployment origin. / 所需的 worker 或线程特性可以在目标域名下工作。
  2. Isolation-related failures are detected before release. / 与隔离相关的失败会在发布前被发现。

### `JOB-D0-004` Add operations, observability, and restart policies / 增加运维、可观测性与重启策略

- Goal / 目标:
  - Keep a public host serviceable. / 让公网主机可维护。
- Why / 原因:
  - A public-facing PC host needs monitoring and restart discipline. / 面向公网的 PC 主机需要监控和重启纪律。
- Steps / 步骤:
  1. Add health checks and structured logging. / 增加健康检查和结构化日志。
  2. Add service supervision such as `systemd`, NSSM, or another service manager. / 增加 `systemd`、NSSM 或其他服务管理方式。
  3. Document restart, backup, and upgrade procedures. / 文档化重启、备份和升级流程。
- Deliverables / 交付物:
  1. Operations runbook. / 运维 runbook。
  2. Service restart policy. / 服务重启策略。
- Acceptance / 验收标准:
  1. The service recovers from crashes predictably. / 服务在崩溃后能够可预测地恢复。
  2. Operators can diagnose failure with logs and health endpoints. / 运维人员可以通过日志和健康端点定位故障。

## 16. Execution Order / 执行顺序

The order below is intentional and should not be inverted.  
下面的顺序是有意设计的，不应颠倒。

1. `JOB-P0` Baseline and telemetry / `JOB-P0` 基线与观测
2. `JOB-P1` Render chunk layer / `JOB-P1` 渲染分块层
3. `JOB-P2` Upload path and buffers / `JOB-P2` 上传路径与缓冲策略
4. `JOB-P3` Visibility and submission / `JOB-P3` 可见性与提交链路
5. `JOB-P4` Loading and hydration / `JOB-P4` 加载与 hydration
6. `JOB-P5` Controlled `bevy_ecs` pilot / `JOB-P5` 受控 `bevy_ecs` 试点
7. `JOB-P6` QA, gates, and rollback / `JOB-P6` QA、门禁与回滚
8. `JOB-D0` Public deployment hardening / `JOB-D0` 公网部署加固

Critical rule / 关键规则:

Do not start `JOB-P5` before `JOB-P1`, `JOB-P2`, and `JOB-P3` have established the hot-path shape.  
在 `JOB-P1`、`JOB-P2` 和 `JOB-P3` 没有建立热点路径基本形态之前，不要启动 `JOB-P5`。

## 17. Milestones / 里程碑

### `M1` Browser Baseline Visible / 浏览器基线可见

1. `100k / 500k / 1M` browser runner exists. / `100k / 500k / 1M` 浏览器执行器已经存在。
2. Telemetry exposes total, visible, and submitted counts. / 遥测暴露 total、visible、submitted 计数。
3. Benchmark corpus is frozen. / 基准语料已经冻结。

### `M2` Chunked Render Data / 分块渲染数据层建立

1. `RenderChunk` and `RenderCache` are in place. / `RenderChunk` 和 `RenderCache` 已经建立。
2. Local edits no longer cause broad rebuilds. / 局部编辑不再触发大范围重建。
3. Range uploads replace broad uploads. / 区间上传取代大范围上传。

### `M3` Visible Submission Works / 可见提交链路打通

1. GPU culling is in the authoritative frame path. / GPU culling 已进入权威帧路径。
2. Indirect draw count reflects visible instances. / indirect draw 数量反映可见实例。
3. Visible-instance compaction is measured. / 可见实例 compaction 已有测量结果。

### `M4` Large-Scene Open Path Is Practical / 大场景打开路径可用

1. Snapshot-first open path is default. / 快照优先打开成为默认路径。
2. Progressive hydration reaches first useful render early. / 渐进式 hydration 能较早到达首个可用渲染。
3. Raw `1M` import no longer blocks the UI. / 原始 `1M` 导入不再阻塞 UI。

### `M5` `bevy_ecs` Pilot Decision / `bevy_ecs` 试点决策

1. ECS and non-ECS paths are benchmarked side-by-side. / ECS 与非 ECS 路径已并行对比。
2. The team has a written go/no-go memo. / 团队产出了书面的 go/no-go 备忘录。
3. ECS is kept only if it proves operational value. / 只有证明有运营和工程价值时，ECS 才会保留。

## 18. Existing Useful Commands / 现有可用命令

```bash
cargo test -p hycad-core --test performance_integration -- --nocapture
```

```bash
cargo run -p hycad-core --example performance_demo --features performance-tests
```

```bash
bash scripts/run_large_scene_benchmark.sh 1
```

```bash
bash scripts/run_perf_baseline.sh /path/to/file.dxf 1 /tmp/report.json
```

## 19. Required New Commands / 需要新增的命令

1. One browser perf command for `100k / 500k / 1M`. / 一条面向 `100k / 500k / 1M` 的浏览器性能命令。
2. One render diagnostics export command. / 一条渲染诊断导出命令。
3. One GPU vs CPU correctness comparison command. / 一条 GPU 与 CPU 正确性对比命令。
4. One ECS vs non-ECS comparison command. / 一条 ECS 与非 ECS 对比命令。

## 20. Risks And Mitigations / 风险与缓解

| Risk / 风险 | Impact / 影响 | Mitigation / 缓解 |
| --- | --- | --- |
| Starting `bevy_ecs` too early / 过早引入 `bevy_ecs` | Architecture churn without frame wins / 产生架构震荡但没有帧收益 | Block `JOB-P5` on `JOB-P1` to `JOB-P3` / 用 `JOB-P1` 到 `JOB-P3` 作为前置条件 |
| Full-scene duplication / 全量数据重复 | Memory blow-up / 内存暴涨 | Separate authoritative model from render cache / 将权威模型与渲染缓存分离 |
| GPU culling correctness bugs / GPU 裁剪正确性问题 | Missing or flickering geometry / 丢图或闪烁 | Keep CPU reference path and correctness suite / 保留 CPU 参考路径和正确性测试套件 |
| Browser capability variance / 浏览器能力差异 | Deployment instability / 部署不稳定 | Add capability gating and fallback / 增加能力门控和回退 |
| PC public hosting fragility / PC 公网托管脆弱 | Security and operations risk / 安全与运维风险 | Use HTTPS, reverse proxy, auth, rate limiting, and service supervision / 使用 HTTPS、反向代理、鉴权、限流和服务守护 |

## 21. Recommended Decision / 推荐决策

The best current path is:  
当前最优路径是：

1. Keep the current React + Rust/WGPU product architecture. / 保持现有 React + Rust/WGPU 产品架构。
2. Build chunked render-derived data and incremental uploads first. / 先建立分块渲染派生数据层和增量上传。
3. Fix visible-submission correctness and progressive loading. / 修复可见提交正确性和渐进加载。
4. Introduce `bevy_ecs` only as a gated render-world pilot. / 只把 `bevy_ecs` 作为受控的 render-world 试点引入。
5. Harden deployment separately if the app is exposed from a PC to the public internet. / 如果应用需要从 PC 暴露到公网，则单独补齐部署加固。

This is the highest-probability path to million-primitives smoothness with controlled risk.  
这是在控制风险前提下实现百万图元流畅性的最高概率路径。

## 22. References / 参考资料

### 22.1 Local references / 本地参考

1. `docs/unified_frontend_architecture_2026.md`
2. `docs/react_tauri_wgpu_2026.md`
3. `artifacts/unified-frontend/perf-baseline-2026-02-14.json`
4. `hycad-core/src/renderer.rs`
5. `hycad-core/src/gpu_culling.rs`
6. `hycad-core/src/shaders/cull.wgsl`
7. `hycad-core/src/batch_manager.rs`
8. `hycad-core-types/src/geometry.rs`
9. `hycad-model/src/document.rs`
10. `hycad-core/tests/performance_integration.rs`
11. `hycad-parser/src/bin/perf_baseline.rs`
12. `scripts/run_large_scene_benchmark.sh`
13. `scripts/run_perf_baseline.sh`
14. `scripts/generate_synthetic_dxf.py`

### 22.2 Public references re-checked on 2026-03-24 / 2026-03-24 已复核的公开资料

1. `bevy_ecs`: https://docs.rs/crate/bevy_ecs/latest
2. `bevy_app`: https://docs.rs/crate/bevy_app/latest
3. `hecs`: https://docs.rs/crate/hecs/latest
4. `shipyard`: https://docs.rs/crate/shipyard/latest
5. `legion`: https://docs.rs/crate/legion/latest
6. `specs`: https://docs.rs/crate/specs/latest
7. `edict`: https://docs.rs/crate/edict/latest
8. `evenio`: https://docs.rs/evenio/latest/evenio/
9. `wgpu::util::StagingBelt`: https://docs.rs/wgpu/latest/wgpu/util/struct.StagingBelt.html
10. `wgpu::RenderPass`: https://docs.rs/wgpu/latest/wgpu/struct.RenderPass.html
11. `wgpu::util::DrawIndexedIndirectArgs`: https://docs.rs/wgpu/latest/wgpu/util/struct.DrawIndexedIndirectArgs.html
12. MDN WebGPU: https://developer.mozilla.org/en-US/docs/Web/API/WebGPU_API
13. MDN SharedArrayBuffer security requirements: https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer
14. web.dev WebGPU: https://web.dev/articles/webgpu
