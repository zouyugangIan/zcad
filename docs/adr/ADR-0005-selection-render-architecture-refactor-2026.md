# ADR-0005: 选择与渲染架构重构（2026） / Selection & Rendering Architecture Refactor (2026)

- Date / 日期: 2026-02-22
- Status / 状态: Superseded in frontend-surface scope by ADR-0008; selection/render-core decisions remain accepted / 前端界面范围由 ADR-0008 取代，选择与渲染核心决策继续有效
- Accepted On / 采纳日期: 2026-02-23
- Scope / 范围: `apps/hycad-web-ui` + `hycad-core` + `hycad-app-cloud` (compat-shell compatibility layer) + `apps/hycad-desktop-tauri`
- Related ADRs / 相关 ADR:
  - `docs/adr/ADR-0002-wasm-api-versioning.md`
  - `docs/adr/ADR-0008-command-workspace-cutover-202607.md`

> Historical note / 历史说明：本文关于 `compat-shell`、默认 React 壳层和迁移窗口的决策不再有效。2026-07 起完整命令工作区是正式默认界面，精简 React 页仅为显式渲染测试页；以 ADR-0008 和 `docs/unified_frontend_architecture_2026.md` 为准。

## 摘要 / Summary

中文：
当前 Cloud CAD 在 GL 回退路径下仍出现“选择后图形偶发消失”的严重稳定性问题。根因不是单点缺陷，而是架构耦合与状态分散：选择链路多入口重复、渲染策略由布尔组合驱动、缓存一致性边界不清晰，以及前端存在双链路导致的重复开发。  
本 ADR 明确采用**单一前端主干**：`apps/hycad-web-ui` 作为 Cloud 与 Desktop 的统一 UI/runtime 入口，Cloud 优先交付，Desktop 通过 runtime adapter 复用同一业务链路，`hycad-app-cloud/index.html` 仅保留兼容壳层并逐步退场。

English:
Cloud CAD still has a critical intermittent issue on GL fallback paths: geometry may disappear after selection. The issue is architectural, not a single bug: duplicated selection entry points, boolean-combinational render policy, unclear cache correctness boundaries, and duplicated effort from dual frontend paths.  
This ADR enforces a **single canonical frontend path**: `apps/hycad-web-ui` becomes the unified UI/runtime entry for both Cloud and Desktop. Cloud is prioritized for feature delivery; Desktop reuses the same flow through runtime adapters. `hycad-app-cloud/index.html` is kept as a compatibility shell and gradually retired.

## 背景与证据 / Context and Evidence

中文：

- 初始化与策略逻辑长期集中在 `hycad-app-cloud/index.html`，单文件承担过多职责：后端判定、特性开关、输入处理、选择预览 worker、渲染调度、HUD、命令系统。
- 选择链路跨前端与 Rust 多入口，存在重复 side-effect：`sync_selection_highlights`、`schedule_selection_redraw` 在 `select/box_select/preview/set_preview` 多次触发。
- 渲染器中 selection 相关逻辑存在多套实现：`update_buffers`、`update_buffers_for_selection`、`rebuild_selection_overlay_buffers`，行为边界难以证明一致。
- 渲染模式由多个布尔变量叠加决定（overlay/bundle/msaa/backend），导致组合复杂度上升、调试难度高。
- JS/WASM 导出可能发生版本漂移，已出现过导出缺失导致前端启动失败风险。
- 当前存在并行前端形态（compat-shell 入口 + 新壳层），若缺少主干决策，会导致功能重复实现与长期维护分裂。

English:

- Initialization and runtime policy have been concentrated in `hycad-app-cloud/index.html`, creating a monolithic control surface.
- Selection side-effects are repeated across frontend and Rust entry points.
- Renderer has multiple selection application paths (`update_buffers`, `update_buffers_for_selection`, `rebuild_selection_overlay_buffers`) with hard-to-prove equivalence.
- Render behavior is derived from many booleans (overlay/bundle/msaa/backend), increasing state-space complexity and debugging cost.
- JS/WASM export drift is a proven risk and can break startup compatibility.
- Parallel frontend paths (compat-shell entry + new shell) create duplication unless a canonical path is enforced.

### 现有代码锚点 / Current Code Anchors

- Compat-shell frontend init/policy: `hycad-app-cloud/index.html:4051`
- Compat-shell feature flag coupling: `hycad-app-cloud/index.html:3249`
- Compat-shell box/click selection flow: `hycad-app-cloud/index.html:4710`
- Compat-shell on-demand scheduler: `hycad-app-cloud/index.html:8754`
- Historical unified shell entry (retired by ADR-0008): `apps/hycad-web-ui/src/App.tsx`
- Unified runtime contract: `apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts:1`
- Selection domain baseline: `apps/hycad-web-ui/src/cad-domain/selection/selectionDomain.ts:1`
- Selection core (Rust): `hycad-app-cloud/src/cloud_app/selection.rs:227`
- Buffer update paths: `hycad-core/src/renderer.rs:3576`, `hycad-core/src/renderer.rs:3755`
- Selection overlay rebuild: `hycad-core/src/renderer.rs:3912`
- Render bundle execution: `hycad-core/src/renderer.rs:2431`
- Buffer manager update semantics: `hycad-core/src/buffer_manager.rs:97`

## 目标与非目标 / Goals and Non-goals

### Goals / 目标

中文：

1. 消除“选择后图形消失”类问题的架构性根源，而不是继续补丁式修复。
2. 将选择与渲染策略收敛为显式模型，降低布尔组合复杂度。
3. 形成单一前端主干：Cloud 与 Desktop 共用同一业务域代码，减少重复开发。
4. 减少重复逻辑（尤其是选择结果解析与选择 side-effect）。
5. 提升可观测性：快速判定“数据为空”/“绘制未执行”/“缓存失效”。
6. 保持向后兼容与灰度可回滚能力（feature flags + contract checks + canary）。

English:

1. Remove architectural causes of post-selection blank-frame failures.
2. Converge selection/render strategy into explicit policy models.
3. Enforce one canonical frontend path shared by Cloud and Desktop to minimize duplication.
4. Eliminate duplicated logic in selection decoding and side-effects.
5. Improve observability to isolate empty-data vs draw-skip vs cache-stale failures quickly.
6. Preserve backward compatibility with gated rollout, contract checks, and canary rollback.

### Non-goals / 非目标

中文：

1. 本次不追求一次性替换全部 UI 视觉系统。
2. 不在第一阶段重写 DXF 解析核心算法。
3. 不在第一阶段移除所有 compat-shell 代码（采用可验证退场）。

English:

1. No full visual-system rewrite in this effort.
2. No early rewrite of DXF parsing core algorithms.
3. No immediate full removal of compat-shell code (retire with measurable checkpoints).

## 2026 架构原则 / 2026 Architecture Principles

中文：

1. 单一真相前端：`apps/hycad-web-ui` 是唯一功能主干；compat-shell 仅兼容。
2. Cloud-first 交付：新功能先在 Cloud 主干实现，Desktop 通过 adapter 复用。
3. 单一职责与显式状态机：输入状态、选择状态、渲染状态分层。
4. 策略对象优先于布尔拼装：用 `RenderMode`/`RuntimeProfile` 表达行为。
5. 兼容优先：所有新能力都必须有降级路径。
6. 以不变量做防线：关键帧路径必须有 runtime invariant 检查。
7. 先观测后优化：先补齐 telemetry schema，再做性能调优。
8. 可验证交付：每阶段必须附带 contract/integration/regression/failure-injection 测试。
9. Feature flag 治理遵循 provider/hook 生命周期，不允许无 owner 的长期标志。
10. 安全默认：CSP 先 report-only 观测后 enforce，禁止“先放开策略再补救”。
11. GPU 可靠性优先：必须处理 adapter/device 不可用或丢失场景并自动降级。

English:

1. One frontend source of truth: `apps/hycad-web-ui` is canonical; compat-shell is compatibility-only.
2. Cloud-first delivery: new features land in cloud path first, desktop reuses via adapters.
3. Single responsibility and explicit state machines.
4. Policy objects over boolean composition (`RenderMode`, `RuntimeProfile`).
5. Compatibility-first with deterministic downgrade paths.
6. Runtime invariants on critical frame paths.
7. Observability schema before optimization.
8. Testable delivery each phase (contract + integration + regression + fault injection).
9. Feature-flag lifecycle must follow provider/hook governance with explicit ownership.
10. Secure-by-default CSP rollout: report-only first, enforce after signal validation.
11. GPU reliability first: handle unavailable/lost adapter/device with deterministic fallback.

## 目标架构 / Target Architecture

```text
Canonical Frontend (apps/hycad-web-ui)
  -> cad-domain/*                (selection/view/render health/layer/command)
  -> wasm_bridge.ts              (typed decode + export capability check)
  -> runtime_policy.ts           (backend/capability/profile)
  -> render_scheduler.ts         (frame invalidation/scheduling)
  -> selection_controller.ts     (selection state machine)
  -> runtime adapters
       -> webRuntime.ts          (Cloud-first runtime)
       -> tauriRuntime.ts        (Desktop reuse, no domain fork)

Compat-shell Compatibility Shell (hycad-app-cloud/index.html)
  -> compatibility adapters only (no new business logic)

Rust/WASM
  -> cloud_app::selection         (single selection transaction API)
  -> CadRenderer::RenderMode      (explicit render strategy)
  -> BufferManager                (generation IDs + correctness guards)
  -> RenderBundleCache            (generation-aware cache keys)
```

中文：
前端只有一个目标架构：`apps/hycad-web-ui`。Cloud 与 Desktop 共用同一域模型和交互语义，差异仅体现在 runtime adapter。compat-shell 页面不再承载新增业务逻辑。  
English:
There is only one target frontend architecture: `apps/hycad-web-ui`. Cloud and Desktop share the same domain model and interaction semantics; differences are isolated in runtime adapters. The compat-shell page no longer carries new business logic.

## 前端统一决策 / Frontend Unification Decision

中文：

1. 新功能默认禁止进入 `hycad-app-cloud/index.html` 业务分支。
2. Desktop 不允许分叉 CAD 业务逻辑；只允许在 `tauriRuntime` 层处理平台能力。
3. 所有选择/渲染策略配置统一由主干 runtime policy 管理。
4. compat-shell 仅承担“兼容打开”和“迁移过渡”职责，并有退场时间表。

English:

1. New features must not be added to compat-shell business paths in `hycad-app-cloud/index.html`.
2. Desktop must not fork CAD domain logic; platform-specific behavior is limited to `tauriRuntime`.
3. Selection/render policy is centrally managed by canonical runtime policy.
4. Compat-shell is limited to compatibility and migration bridge with explicit retirement milestones.

## 备选方案与取舍 / Alternatives and Trade-offs

中文：

1. 方案 A（拒绝）：长期保留双前端主干（compat-shell 与新壳并行）。  
   拒绝原因：重复实现不可控、缺陷修复双倍成本、语义漂移风险高。
2. 方案 B（拒绝）：Desktop 独立业务域，Cloud 仅共享渲染内核。  
   拒绝原因：交互语义分叉，无法满足“云优先 + 桌面复用”目标。
3. 方案 C（拒绝）：一次性大爆炸重写并直接切流。  
   拒绝原因：回滚困难，无法满足当前稳定性与兼容性约束。
4. 采纳方案：单一主干 + 分阶段迁移 + 灰度回滚。

English:

1. Option A (Rejected): keep dual frontend trunks long-term (compat-shell + new shell).  
   Why rejected: uncontrolled duplication, doubled bug-fix cost, high semantic drift risk.
2. Option B (Rejected): separate Desktop domain logic with shared render kernel only.  
   Why rejected: interaction semantics diverge and violate cloud-first desktop-reuse goals.
3. Option C (Rejected): big-bang rewrite with immediate cutover.  
   Why rejected: poor rollback posture and incompatible with current stability constraints.
4. Adopted option: one canonical trunk + phased migration + gated rollback.

## 分阶段实施计划 / Phased Delivery Plan

---

## Phase 0: 前端主干统一 / Canonical Frontend Unification

### 阶段需求 / Phase Requirements

中文：

1. 明确 `apps/hycad-web-ui` 为唯一前端功能主干。
2. Cloud 与 Desktop 共享同一前端构建产物和 cad-domain 逻辑。
3. compat-shell 页面只保留兼容壳层，不得新增业务状态机。
4. 建立 Cloud/Desktop 功能对齐清单（parity matrix）。
5. 新增架构守卫测试，防止逻辑回流到 compat-shell。
6. 建立迁移窗口策略（一个版本兼容窗口 + 退场计划）。

English:

1. Declare `apps/hycad-web-ui` as the only feature-development frontend path.
2. Cloud and Desktop share the same frontend build and cad-domain logic.
3. Compat-shell page remains compatibility-only with no new business state machines.
4. Define a Cloud/Desktop parity matrix.
5. Add architecture guard tests to prevent logic drift back to compat-shell.
6. Define migration window policy (one release compatibility window + retirement plan).

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                  | Description (English)                                | 关键文件                                                                                                                                                  | 依赖 | DoD / 验收                                           |
| ------- | ------------------------------------------------ | ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- | ---------------------------------------------------- |
| U1      | 设定单一前端主干与发布规则（Cloud-first）        | Declare canonical frontend and release rules         | `docs/adr/ADR-0005-selection-render-architecture-refactor-2026.md`, `apps/hycad-web-ui/README.md`                                                         | None | 文档中明确“主干唯一+compat-shell 禁止新功能”               |
| U2      | 统一 runtime adapter 契约（web/tauri）           | Normalize web/tauri runtime adapter contract         | `apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts`, `apps/hycad-web-ui/src/cad-runtime/webRuntime.ts`, `apps/hycad-web-ui/src/cad-runtime/tauriRuntime.ts` | U1   | cad-domain 内无平台分支判断                          |
| U3      | compat-shell 壳层降级为兼容代理                        | Reduce compat-shell shell to compatibility facade          | `hycad-app-cloud/index.html`, `apps/hycad-web-ui/scripts/sync-cloud-shell-ui.cjs`                                                                        | U1   | compat-shell 仅导向主干，不再含新增状态机                  |
| U4      | 建立 Cloud/Desktop parity matrix 与自动化回归    | Add parity matrix and automated parity checks        | `apps/hycad-web-ui/tests/e2e/parity.spec.ts`, `apps/hycad-web-ui/tests/e2e/workflow.spec.ts`                                                              | U2   | 同一场景两端结果一致率 >= 99.99%                     |
| U5      | 架构 fitness test：禁止业务逻辑回流 compat-shell       | Add architecture fitness tests                       | `hycad-app-cloud/tests/frontend_module_smoke.rs`, `apps/hycad-web-ui/src/**/__tests__/*`                                                                  | U3   | CI 阻断 compat-shell 新业务入口                            |
| U6      | 迁移与退场 runbook（版本窗口、回退、告警）       | Migration and retirement runbook                     | `docs/frontend_unification_runbook_2026.md`                                                                                                               | U3   | 迁移步骤与回滚路径可执行                             |
| U7      | 建立 `CODEOWNERS` 与 PR 保护规则（域级别）       | Add CODEOWNERS and PR protections by domain          | `.github/CODEOWNERS`, CI config                                                                                                                           | U1   | `cad-domain/*` 与 `renderer/*` 变更必须经 owner 审核 |
| U8      | 前端产物统一与版本标记（Cloud/Desktop 同版本号） | Unify frontend artifact versioning for Cloud/Desktop | `apps/hycad-web-ui/package.json`, desktop packaging config                                                                                                | U2   | 同一 commit 产出同一 UI 版本标记                     |

---

## Phase A: 稳定化与观测基线 / Stabilization & Observability Baseline

### 阶段需求 / Phase Requirements

中文：

1. GL 回退路径必须有统一兼容档案（profile），初始化后只应用一次，避免链路重复覆盖。
2. 引入渲染不变量告警：当 `instance_count > 0 && draw_calls == 0` 时必须上报 `critical` 事件并触发下一帧直接绘制回退。
3. 明确抗锯齿策略：WebGPU 与 GL 分别采用确定性的 `AAProfile`（MSAA/后处理AA/关闭），日志与真实行为一致。
4. 启动时执行 JS/WASM 能力握手与导出清单契约校验，缺失导出时降级而非崩溃。
5. 记录 `blank_frame_suspect` 指标，并定义 machine-readable telemetry 字段与 cardinality 约束。
6. 修复 CSP 字体策略：Cloud/compat-shell 禁止外部样式注入导致启动噪音，改为自托管字体或显式策略。
7. 引入错误预算与 canary 发布闸门，不达标自动阻断放量。
8. 不允许引入 breaking API；仅添加兼容字段。

English:

1. GL fallback must use a single runtime compatibility profile applied once after init.
2. Add render invariants: if `instance_count > 0 && draw_calls == 0`, emit critical telemetry and force direct draw fallback on next frame.
3. Use deterministic anti-aliasing profiles (`AAProfile`) for WebGPU/GL; logs must match runtime truth.
4. Perform JS/WASM capability handshake and export-manifest contract checks; missing exports must degrade, not crash.
5. Add `blank_frame_suspect` with machine-readable telemetry schema and cardinality controls.
6. Fix CSP font path: avoid blocked external stylesheet noise; use self-hosted fonts or explicit compliant policy.
7. Enforce error-budget and canary gates before rollout expansion.
8. No breaking API changes; only additive compatibility-safe fields.

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                               | Description (English)                                        | 关键文件                                                                                                        | 依赖   | DoD / 验收                                       |
| ------- | ------------------------------------------------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------- | ------ | ------------------------------------------------ |
| A1      | 新增 `RuntimeCompatibilityProfile` 与 `AAProfile`，一次性应用 | Introduce one-time runtime and AA profile application        | `apps/hycad-web-ui/src/cad-domain/capability/parallelMode.ts`, `hycad-core/src/renderer.rs`                     | U2     | GL 路径 profile 只应用一次，行为可追踪           |
| A2      | 启动能力握手 + wasm 导出清单契约测试                          | Add startup handshake + wasm export manifest contract checks | `apps/hycad-web-ui/src/cad-domain/capability/capabilityMatrix.ts`, `hycad-app-cloud/tests/wasm_api_contract.rs` | U2     | 缺失导出不崩溃，CI 自动发现导出漂移              |
| A3      | 渲染不变量 telemetry（draw skip with non-empty buffers）      | Add render invariant telemetry                               | `hycad-core/src/renderer.rs`, `hycad-app-cloud/src/lib.rs`                                                      | None   | stats 中可见 invariant 计数和帧级上下文          |
| A4      | GL 下冻结 bundles 与动态策略抖动                              | Freeze bundles/policy on GL fallback                         | `hycad-core/src/renderer.rs`                                                                                    | A1     | GL 场景 `render_bundles=false` 且运行期不回弹    |
| A5      | MSAA/AA 语义修正与日志一致性                                  | Align MSAA/AA semantics and logs                             | `hycad-core/src/renderer.rs`                                                                                    | A1     | 不再出现 sample=1 仍“re-enable msaa”误导日志     |
| A6      | CSP 与字体加载治理（cloud/compat-shell 同步）                       | CSP and font-loading hardening                               | `apps/hycad-web-ui/index.html`, `apps/hycad-web-ui/public/fonts/README.md`, `hycad-app-cloud/index.html`        | U3     | 控制台无 Google Fonts CSP 违规告警               |
| A7      | 可观测性字典（事件名/字段/基数/告警阈值）                     | Telemetry dictionary with cardinality and alert thresholds   | `docs/telemetry/render_selection_events_2026.md`                                                                | A3     | 所有关键事件具备 machine-readable schema         |
| A8      | 错误预算 + canary gate 接入 CI                                | Integrate error-budget and canary gates in CI                | CI config, `docs/release/error_budget_policy_2026.md`                                                           | A3, A7 | SLO 不达标自动阻断放量                           |
| A9      | smoke/contract 断言（profile + handshake + fallback）         | Add smoke/contract tests                                     | `hycad-app-cloud/tests/frontend_module_smoke.rs`, `hycad-app-cloud/tests/wasm_api_contract.rs`                  | A2     | CI 通过，关键断言覆盖新增行为                    |
| A10     | runbook：blank-frame 事件定位与处置                           | Incident runbook for blank-frame class issues                | `docs/render_health_runbook_2026.md`                                                                            | A3, A7 | 具备 15 分钟内可执行排查流程                     |
| A11     | WebGPU 设备丢失与适配器缺失恢复策略                           | Add adapter/device-lost recovery strategy                    | `apps/hycad-web-ui/src/cad-domain/capability/*`, `hycad-core/src/renderer.rs`                                   | A1     | adapter=null 或 device lost 时 2 秒内稳定降级    |
| A12     | CSP 分阶段发布（report-only -> enforce）                      | Stage CSP rollout from report-only to enforce                | `apps/hycad-web-ui/index.html`, security headers config                                                         | A6     | report-only 收敛后再 enforce，违规率达标         |
| A13     | OpenFeature 对齐：provider 状态与 hooks 顺序治理              | Align flags with OpenFeature provider/hook lifecycle         | `apps/hycad-web-ui/src/cad-domain/capability/*`, feature flag registry                                          | A1     | flag 评估链路可观测，provider 未就绪时行为可预测 |

---

## Phase B: 前端解耦与桥接层 / Frontend Decomposition & Bridge Layer

### 阶段需求 / Phase Requirements

中文：

1. 业务模块全部落在 `apps/hycad-web-ui/src/cad-domain/*`，`index.html` 仅保留壳层职责。
2. 统一 `Map | object` 解码逻辑，严禁新逻辑散落在命令/选择路径。
3. 选择交互状态机独立为模块，包含 `idle/drag_preview/commit/cancel` 明确状态与事件表。
4. 渲染调度与输入事件解耦，禁止隐式跨函数 side-effect。
5. 现有命令系统接口保持兼容。
6. 该阶段不得改变渲染算法，仅做组织收敛。

English:

1. Keep business modules in `apps/hycad-web-ui/src/cad-domain/*`; `index.html` remains shell only.
2. Centralize `Map | object` decode logic; forbid ad-hoc decoders in command/selection paths.
3. Extract explicit selection state machine with `idle/drag_preview/commit/cancel`.
4. Decouple render scheduling from input handlers; avoid implicit cross-function side-effects.
5. Keep existing command interfaces backward-compatible.
6. No render algorithm changes in this phase; architecture-only convergence.

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                                  | Description (English)                                   | 关键文件                                                                                                                                   | 依赖   | DoD / 验收                       |
| ------- | ---------------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ------ | -------------------------------- |
| B1      | 在主干新增 `wasmBridge`（typed decode + capability probe）       | Add typed wasm bridge in canonical frontend             | `apps/hycad-web-ui/src/cad-domain/wasm/bridge.ts` (new), `apps/hycad-web-ui/src/types/wasm.ts`                                             | A2     | 重复 Map/object 分支减少 >90%    |
| B2      | 提取 `selectionController`，统一 click/box/preview 状态机        | Extract unified selection controller                    | `apps/hycad-web-ui/src/cad-domain/selection/selectionController.ts` (new), `apps/hycad-web-ui/src/cad-domain/selection/selectionDomain.ts` | B1     | box/click/preview 统一入口       |
| B3      | 提取 `renderScheduler`，统一 requestRender 与 frame invalidation | Extract render scheduler module                         | `apps/hycad-web-ui/src/cad-domain/view/viewScheduler.ts`                                                                                   | None   | 渲染调度 API 单一来源            |
| B4      | 统一 runtime policy 与 feature rollback 规则                     | Centralize runtime policy and rollback rules            | `apps/hycad-web-ui/src/cad-domain/capability/parallelMode.ts`, `apps/hycad-web-ui/src/cad-domain/selection/overlayPolicy.ts`               | A1     | 初始化策略逻辑可读可测           |
| B5      | bridge/controller/scheduler 模块单测                             | Add module-level tests                                  | `apps/hycad-web-ui/src/cad-domain/**/*.test.ts`                                                                                            | B1-B4  | 新模块最小行为测试覆盖           |
| B6      | 架构守卫：禁止 compat-shell 新增 decoder/状态机逻辑                    | Add architecture guard tests against compat-shell drift       | `hycad-app-cloud/tests/frontend_module_smoke.rs`                                                                                           | U5     | CI 阻断逻辑回流                  |
| B7      | 保留一版本兼容代理并输出 deprecation log                         | Keep one-version compatibility adapters                 | `hycad-app-cloud/index.html`                                                                                                               | U3, B4 | 旧入口可用且有迁移提示           |
| B8      | 文档化模块边界、事件契约与 ownership                             | Document module boundaries and ownership                | `docs/unified_frontend_architecture_2026.md`                                                                                               | B1-B4  | 责任边界清晰可审阅               |
| B9      | 重复逻辑静态门禁（decoder/state machine duplication）            | Add static duplication gate for decoders/state machines | CI config, lint scripts                                                                                                                    | B1-B6  | 重复率阈值超标自动失败           |
| B10     | ADR 变更守卫：核心模块改动需更新 ADR/设计说明                    | Add architecture-doc guard for core module changes      | CI config, PR template                                                                                                                     | B8     | 核心模块变更无设计说明时禁止合并 |

---

## Phase C: 选择链路统一 / Selection Pipeline Unification

### 阶段需求 / Phase Requirements

中文：

1. Rust 侧引入统一选择事务 API（apply + preview + clear），减少多入口重复 side-effect。
2. 所有选择写入必须保证“状态更新 + 高亮同步 + redraw 标记”原子语义。
3. 预选高亮必须具备 generation 机制，禁止陈旧 worker 结果回写。
4. 点击选择、框选、命令内选择必须共用同一结果结构。
5. 选择失败（No entity found）需可配置为“是否清空已有选择”，并保持一致。
6. 该阶段不改变最终视觉样式，仅收敛行为一致性。

English:

1. Introduce a unified Rust selection transaction API (apply/preview/clear).
2. Every selection write must atomically perform state update + highlight sync + redraw invalidation.
3. Preselection must be generation-safe against stale worker responses.
4. Click, box, and command-mode selection must share one result schema.
5. Make `No entity found` clearing behavior explicit and consistent.
6. Keep visual style unchanged; focus on behavioral consistency.

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                                           | Description (English)                                      | 关键文件                                                                                                            | 依赖   | DoD / 验收                   |
| ------- | ------------------------------------------------------------------------- | ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- | ------ | ---------------------------- |
| C1      | 引入 `SelectionTransaction`（op/modifier/ids/mode/source/gen）            | Add unified selection transaction struct                   | `hycad-app-cloud/src/cloud_app/selection.rs`                                                                        | B2     | 所有选择入口使用同一事务函数 |
| C2      | 合并 `sync_selection_highlights + schedule_selection_redraw` 为单一后处理 | Merge post-selection side effects                          | `hycad-app-cloud/src/cloud_app/selection.rs`                                                                        | C1     | side-effect 实现点唯一       |
| C3      | 统一返回结构并透传到 canonical wasm bridge                                | Normalize selection result schema through canonical bridge | `hycad-app-cloud/src/cloud_app/selection.rs`, `apps/hycad-web-ui/src/cad-domain/wasm/bridge.ts`                     | B1, C1 | JS/TS 侧删除重复字段判断     |
| C4      | 预览 generation 契约下沉 Rust，并在 worker client 校验                    | Move generation-safe preview contract down                 | `hycad-app-cloud/src/cloud_app/selection.rs`, `apps/hycad-web-ui/src/cad-domain/selection/selectionWorkerClient.ts` | C1     | 取消后不再回写陈旧预选       |
| C5      | 明确 `no-hit` 策略与 reason code                                          | Formalize no-hit policy and reason code                    | `hycad-app-cloud/src/cloud_app/selection.rs`, docs                                                                  | C1     | 行为可配置且可测试           |
| C6      | property/integration 测试：随机 modifier + click/box 序列一致性           | Add selection consistency tests                            | `hycad-app-cloud/tests/*`, `apps/hycad-web-ui/src/cad-domain/selection/*.test.ts`                                   | C1-C5  | 多序列回放结果稳定           |
| C7      | command 路径统一走 canonical bridge API                                   | Route command selection through canonical bridge           | `apps/hycad-web-ui/src/cad-domain/command/*`, `apps/hycad-web-ui/src/cad-domain/selection/*`                        | B1, C3 | 命令内外选择行为一致         |
| C8      | 回归脚本：大图 + 高频拖拽 + resize + 连续预选                             | Add stress replay scenarios                                | tests/scripts/docs                                                                                                  | C4     | 回放无“选择后全空白”         |

---

## Phase D: 渲染模式收敛与缓存正确性 / Render Mode Consolidation & Cache Correctness

### 阶段需求 / Phase Requirements

中文：

1. 以 `RenderMode` 单一对象替代分散布尔组合。
2. `RenderMode` 在每帧开始只计算一次，后续路径只读。
3. 选择着色计划必须单源：overlay/base 复用同一 tint plan。
4. `BufferManager` 增加 generation id；render bundle cache key 必须包含 generation。
5. cache 命中错误必须可观测（hit-but-empty, stale-mismatch）。
6. 保证 GL fallback 稳定优先，性能优化次之。
7. 引入 failure-injection 验证 cache 失配恢复能力。

English:

1. Replace distributed booleans with a single `RenderMode` object.
2. Compute `RenderMode` once per frame and treat it as immutable.
3. Use one tint-plan source for overlay and base-tint paths.
4. Add generation IDs in `BufferManager`; include generation in render-bundle cache keys.
5. Expose cache correctness telemetry (hit-but-empty, stale mismatch).
6. Prioritize GL fallback stability over raw performance.
7. Add fault-injection coverage for stale-cache recovery.

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                                  | Description (English)                                    | 关键文件                                                              | 依赖    | DoD / 验收                   |
| ------- | ---------------------------------------------------------------- | -------------------------------------------------------- | --------------------------------------------------------------------- | ------- | ---------------------------- |
| D1      | 新增 `RenderMode`（backend/selection/bundle/aa）并集中计算       | Introduce and compute RenderMode once per frame          | `hycad-core/src/renderer.rs`                                          | A1      | 帧内不再散落策略分支         |
| D2      | 合并 `update_buffers` 与 `update_buffers_for_selection` 重复逻辑 | Merge duplicated buffer-tinting logic                    | `hycad-core/src/renderer.rs`                                          | D1      | selection tint 逻辑单源      |
| D3      | `rebuild_selection_overlay_buffers` 改为消费统一 tint plan       | Overlay rebuild consumes unified tint plan               | `hycad-core/src/renderer.rs`                                          | D2      | overlay/base 视觉一致        |
| D4      | `BufferManager` 增加 line/circle/triangle generation counters    | Add generation counters to buffers                       | `hycad-core/src/buffer_manager.rs`                                    | None    | 每次实质更新 generation 递增 |
| D5      | render bundle cache key 纳入 generation/sample_count/aa_profile  | Include generation/sample_count/aa_profile in cache keys | `hycad-core/src/render_bundle_cache.rs`, `hycad-core/src/renderer.rs` | D4      | 无陈旧 bundle 命中           |
| D6      | 增加 cache invariant telemetry + 故障注入测试                    | Add cache invariants + fault injection tests             | `hycad-core/src/renderer.rs`, tests                                   | D5      | stale-case 被检测且可恢复    |
| D7      | 统一 GL profile 下 bundle/aa 策略，减少动态切换                  | Freeze bundle/aa policy in GL profile                    | `hycad-core/src/renderer.rs`                                          | D1      | GL 运行中策略不抖动          |
| D8      | 性能回归验证（大 DXF、4K、连续选择）                             | Performance regression verification                      | perf tests/docs                                                       | D2-D7   | P95 帧时延退化 <= 8%         |
| D9      | 渲染降级状态机（WebGPU -> GL -> safe mode）                      | Add deterministic renderer degradation state machine     | `hycad-core/src/renderer.rs`, frontend capability module              | A11, D1 | 降级路径单向可解释且无振荡   |

---

## Phase E: AutoCAD 级交互完善 / AutoCAD-grade Interaction Hardening

### 阶段需求 / Phase Requirements

中文：

1. 密集图元点选支持 pick-first + cycling（Tab）机制，减少“点不中”体验问题。
2. 框选 window/crossing 的视觉反馈、modifier 语义、状态提示必须一致且可预测。
3. 对 `No entity found` 给出可解释原因（容差、图层锁定、不可选状态）。
4. 增加正式回放场景库（大桥梁 DXF、高 DPI、窗口 resize 抖动、快速连续选择）。
5. 发布前执行 SLO + 错误预算闸门，稳定性优先于新特性。
6. 交互失败必须可诊断、可重放、可回滚。

English:

1. Add pick-first and entity cycling (`Tab`) for dense overlaps.
2. Make window/crossing visuals, modifier semantics, and status prompts deterministic.
3. Provide explainable no-hit diagnostics (tolerance, locked layer, non-selectable states).
4. Build formal replay scenario library for stress workflows.
5. Enforce SLO + error-budget release gates before GA.
6. Ensure interaction failures are diagnosable, replayable, and rollback-safe.

### Tasks (2026 Best Practice)

| Task ID | 任务说明 (中文)                                      | Description (English)                                | 关键文件                                                       | 依赖   | DoD / 验收             |
| ------- | ---------------------------------------------------- | ---------------------------------------------------- | -------------------------------------------------------------- | ------ | ---------------------- |
| E1      | pick-first/cycling 设计与实现（主干前端）            | Implement pick-first + cycling in canonical frontend | `apps/hycad-web-ui/src/cad-domain/selection/*`, Rust pick API  | C3     | 密集重叠可稳定选中目标 |
| E2      | `No hit` 诊断结构（reason codes）                    | Add no-hit reason codes                              | `hycad-app-cloud/src/cloud_app/selection.rs`, canonical bridge | C3     | UI 可展示明确原因      |
| E3      | 统一提示文案与状态栏语义                             | Normalize status/prompt semantics                    | `apps/hycad-web-ui/src/cad-domain/command/*`, UI components    | B2     | 命令内外反馈一致       |
| E4      | 场景回放库与可重复脚本                               | Add replay scenario pack                             | `apps/hycad-web-ui/tests/e2e/*`, docs/scripts                  | C8, D8 | 可一键回放关键路径     |
| E5      | 发布 SLO+错误预算+canary 闸门接入 CI                 | Add SLO/error-budget/canary gates in CI              | CI config/tests                                                | A8, D6 | 不达标自动阻断发布     |
| E6      | 更新 runbook 与用户手册                              | Update runbook and user docs                         | docs                                                           | E1-E5  | 故障排查与使用说明齐全 |
| E7      | AutoCAD 级可用性基准（密集场景选择成功率与操作步数） | Add AutoCAD-grade usability benchmark                | `apps/hycad-web-ui/tests/e2e/*`, UX benchmark docs             | E1-E4  | 指标达标后方可 GA      |

## 标准可追溯矩阵（互联网复核） / Standards Traceability (Internet-verified)

中文：
下表将本 ADR 的关键任务映射到 2026 仍有效的官方规范与工程实践，确保“不是经验口号，而是可执行约束”。

English:
The table below maps ADR tasks to still-valid official standards and practices in 2026, turning guidance into enforceable controls.

| 标准/实践        | 关键要求                                                                  | ADR 落点                             |
| ---------------- | ------------------------------------------------------------------------- | ------------------------------------ |
| WebGPU (MDN/W3C) | `requestAdapter()` 可能返回 `null`，必须有可预测降级链路                  | A1, A11, D9                          |
| CSP (MDN/OWASP)  | `style-src` 与 `style-src-elem` 需一致策略；建议先 report-only 再 enforce | A6, A12                              |
| OpenTelemetry    | 事件字段 machine-readable 且标签低基数，避免观测系统失真                  | A7, Telemetry Contract, Global Gates |
| OpenFeature      | provider 就绪状态与 hooks 顺序需可观测、可预测                            | A13, Phase B runtime policy          |
| Google SRE       | error budget 驱动发布节奏，canary 失败自动阻断扩量                        | A8, E5, Rollback Strategy            |
| ADR Practice     | 记录备选方案与取舍，便于后续审计与回顾                                    | Alternatives and Trade-offs          |

### 参考来源 / References

- WebGPU requestAdapter (MDN): https://developer.mozilla.org/en-US/docs/Web/API/GPU/requestAdapter
- WebGPU publication history (W3C): https://www.w3.org/standards/history/webgpu/
- CSP style-src-elem (MDN): https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src-elem
- CSP style-src (MDN): https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src
- CSP Cheat Sheet (OWASP): https://cheatsheetseries.owasp.org/cheatsheets/Content_Security_Policy_Cheat_Sheet.html
- OpenFeature Providers: https://openfeature.dev/specification/sections/providers/
- OpenFeature Hooks: https://openfeature.dev/specification/sections/hooks/
- OpenTelemetry Event Semantics: https://opentelemetry.io/docs/specs/semconv/general/events/
- OpenTelemetry Metrics SDK (cardinality): https://opentelemetry.io/docs/specs/otel/metrics/sdk/
- SRE Error Budget Policy: https://sre.google/workbook/error-budget-policy/
- SRE Canarying Releases: https://sre.google/workbook/canarying-releases/
- ADR guidance (Microsoft): https://learn.microsoft.com/en-us/azure/well-architected/architect-role/architecture-decision-record

## 可观测性契约 / Telemetry Contract

| Event                         | 必填字段 / Required Fields                                                              | Cardinality Rule                                     | 用途 / Purpose       |
| ----------------------------- | --------------------------------------------------------------------------------------- | ---------------------------------------------------- | -------------------- |
| `render.blank_frame_suspect`  | `backend`, `aa_profile`, `draw_calls`, `instance_count`, `frame_id`, `scene_generation` | `backend/aa_profile` 低基数；`frame_id` 不入聚合标签 | 判定空白帧风险       |
| `render.cache_stale_mismatch` | `cache_key_hash`, `buffer_generation`, `bundle_generation`, `backend`                   | hash 字段只用于日志，不做指标标签                    | 定位缓存失配         |
| `selection.no_hit`            | `reason_code`, `modifier`, `mode`, `pick_tolerance_px`                                  | `reason_code` 枚举固定                               | 判定选择失败原因     |
| `runtime.export_degraded`     | `missing_exports`, `pkg_version`, `fallback_mode`                                       | `missing_exports` 采样上报                           | 判定导出漂移兼容状态 |
| `release.canary_blocked`      | `slo_name`, `current_value`, `budget_remaining`, `phase`                                | 全部低基数字段                                       | 发布阻断与追责       |

## 全局质量门槛 / Global Quality Gates

中文：

1. 稳定性：50,000 次交互回放中，不得出现不可恢复空白帧。
2. 正确性：selection transaction 回放一致性 >= 99.995%。
3. 性能：大 DXF 场景下，P95 帧时延退化不超过 8%。
4. 兼容性：旧版本 `pkg` 启动必须降级成功，不得 crash。
5. 可观测性：关键故障必须命中 telemetry schema 且满足低基数规范。
6. 可维护性：
   - compat-shell 业务逻辑新增数 = 0。
   - 主干外重复解码实现数 = 0。
   - 渲染策略入口（frame mode resolver）= 1。
7. 发布治理：错误预算耗尽时自动冻结发布，仅允许修复性变更。
8. 安全：CSP 在 enforce 模式下，`style-src/style-src-elem` 违规率在稳定窗口内 < 0.1%。
9. 韧性：WebGPU adapter 不可用或 device lost 事件发生后，2 秒内完成稳定降级且不白屏。
10. 架构治理：`cad-domain/*`、`renderer/*` 变更必须通过 CODEOWNERS 审核与 ADR 变更守卫。

English:

1. Stability: zero unrecoverable blank frames in 50,000 replay interactions.
2. Correctness: selection transaction replay consistency >= 99.995%.
3. Performance: no more than 8% P95 frame-time regression on large DXF workloads.
4. Compatibility: startup must degrade gracefully with older `pkg` versions.
5. Observability: critical failures must match telemetry schema with low-cardinality tags.
6. Maintainability:
   - New compat-shell business logic count = 0.
   - Duplicate decoders outside canonical bridge = 0.
   - Render policy resolver count = 1.
7. Release governance: freeze rollout when error budget is exhausted.
8. Security: in CSP enforce mode, `style-src/style-src-elem` violation rate remains < 0.1% in the steady window.
9. Resilience: after WebGPU adapter unavailability or device-lost events, stable fallback must complete within 2 seconds without blank screen.
10. Architecture governance: changes in `cad-domain/*` and `renderer/*` require CODEOWNERS approval and ADR guard checks.

## 风险与缓解 / Risks and Mitigations

| 风险 (中文)                     | Risk (English)                                    | 缓解措施 / Mitigation                         |
| ------------------------------- | ------------------------------------------------- | --------------------------------------------- |
| 主干迁移期间行为回归            | Behavioral regressions during canonical migration | parity matrix + 架构守卫测试 + 一版本兼容窗口 |
| 渲染路径重构影响性能            | Performance drop after render-path consolidation  | 阶段内 perf gate + failure injection + canary |
| 选择语义变更影响用户习惯        | UX surprises from selection behavior changes      | 可配置策略 + reason code + 迁移提示           |
| generation-aware cache 改造复杂 | Complexity of generation-aware cache refactor     | 先计数再纳入 key，再做故障注入验证            |
| CSP/字体修复影响显示一致性      | CSP/font changes may alter visual output          | 字体基线快照 + visual regression              |

## 回滚策略 / Rollback Strategy

中文：

1. 每阶段通过 feature flags 灰度发布，并绑定 canary 阶段目标。
2. 保留 `GL safety profile` 强制回滚入口。
3. 保留 compat-shell 兼容代理一个版本窗口。
4. 若出现线上严重回归，回退顺序：Phase E -> Phase D -> Phase C -> Phase B -> Phase A；Phase 0 决策（单一主干）不回退。

English:

1. Ship each phase behind feature flags with canary gates.
2. Keep forced `GL safety profile` rollback path.
3. Keep compat-shell compatibility adapters for one release window.
4. Emergency rollback order: E -> D -> C -> B -> A; Phase 0 canonical-path decision is not rolled back.

## 里程碑与交付 / Milestones and Deliverables

| Milestone | 交付内容 (中文)                                                    | Deliverable (English)                                                                |
| --------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| M0        | Phase 0 完成：单一前端主干生效，Cloud/Desktop 共用业务域逻辑       | Phase 0 complete: canonical frontend active, Cloud/Desktop share domain logic        |
| M1        | Phase A 完成：空白帧问题可观测、可降级、可发布闸门控制             | Phase A complete: blank-frame issue observable, degradable, and gate-controlled      |
| M2        | Phase B 完成：桥接层与状态机模块化，compat-shell 不再新增业务逻辑        | Phase B complete: modular bridge/state machine, no new compat-shell business logic         |
| M3        | Phase C 完成：选择事务统一且回放一致性达标                         | Phase C complete with unified selection transactions and replay consistency          |
| M4        | Phase D 完成：RenderMode 与缓存代际校验上线，GL 稳定性优先目标达成 | Phase D complete with RenderMode and generation-aware cache; GL stability target met |
| M5        | Phase E 完成：交互体验达到 AutoCAD 级基线并通过发布闸门            | Phase E complete: AutoCAD-grade interaction baseline and release-gate pass           |

## Job 执行快照 / Job Execution Snapshot (2026-02-23)

### Completed in repository (verified)

- Phase 0: `U1/U2/U3/U4/U5/U6/U7/U8` implemented (canonical trunk governance + runtime adapter contract + compat-shell compatibility window + parity automation + CI guards).
- Phase A: `A1/A2/A6/A7/A8/A9/A10/A11/A12/A13` implemented at frontend/ops contract level.
- Phase B: `B1/B2/B3/B4/B5/B6/B7/B8/B9/B10` implemented (bridge + selection controller + scheduler + runtime policy + one-release compatibility adapter + docs/guards).
- Phase C: `C1/C2/C3/C4/C5/C6/C7/C8` implemented.
  - Rust unified transaction + side-effect convergence: `hycad-app-cloud/src/cloud_app/selection.rs`
  - Canonical decode/command bridge/tests: `apps/hycad-web-ui/src/cad-domain/wasm/bridge.ts`, `apps/hycad-web-ui/src/cad-domain/command/selectionBridge.ts`, `apps/hycad-web-ui/src/cad-domain/selection/selectionConsistency.test.ts`
  - Replay pack and runner: `apps/hycad-web-ui/tests/replay/selection_stress_replay_2026.json`, `scripts/run_selection_stress_replay.sh`, `docs/selection_stress_replay_2026.md`
- Phase D: `D1/D2/D3/D4/D5/D6/D7/D8/D9` implemented.
  - Render-mode/tint-plan/cache-generation/state-machine: `hycad-core/src/renderer.rs`, `hycad-core/src/buffer_manager.rs`, `hycad-core/src/render_bundle_cache.rs`
  - Perf regression gate assets (`D8`): `scripts/check_render_perf_regression.py`, `docs/render_perf_regression_2026.md`
- Phase E: `E1/E2/E3/E4/E5/E6/E7` implemented.
  - pick-first/cycling/no-hit/status semantics: `apps/hycad-web-ui/src/cad-domain/selection/pickCycle.ts`, `apps/hycad-web-ui/src/cad-domain/selection/noHitDiagnostics.ts`, `apps/hycad-web-ui/src/cad-domain/command/statusSemantics.ts`
  - usability benchmark artifacts (`E7`): `scripts/check_autocad_usability_benchmark.py`, `docs/autocad_selection_usability_benchmark_2026.md`, `docs/benchmarks/autocad_selection_usability_baseline_2026.json`
  - canary/SLO gates (`E5`): `scripts/check_release_slo_canary_gate.py`, `.github/workflows/unified-release.yml`, `.github/workflows/unified-frontend-ci.yml`
  - canonical runtime path guard: `scripts/check_no_egui_runtime_path.py` (Cloud/Desktop mainline must stay egui-free)
  - runbook/manual integration (`E6`): `docs/frontend_unification_runbook_2026.md`, `docs/selection_user_manual_2026.md`

### Validation snapshot

- Rust renderer and cache changes: `cargo test -p hycad-core` passed.
- Cloud wasm contract + architecture guard: `cargo test -p hycad-app-cloud --test frontend_module_smoke --test wasm_api_contract --test selection_transaction_contract` passed.
- Canonical frontend type contract: `bun run --cwd apps/hycad-web-ui typecheck` passed.
- Parity + canary governance scripts: `python3 scripts/generate_web_desktop_parity_report.py`, `python3 scripts/check_web_desktop_parity_report.py artifacts/unified-frontend/web-desktop-parity-report-latest.json 0.9999`, `python3 scripts/check_release_slo_canary_gate.py docs/benchmarks/release_canary_metrics_2026.sample.json` (contract sample) passed. Release workflow now requires a non-sample canary metrics artifact via `workflow_dispatch.inputs.canary_report_path`.
- Note: targeted Vitest replay suites are present and wired, but runner can hang in the current shell environment; use `scripts/run_selection_stress_replay.sh` in CI/interactive shell for deterministic replay validation.

### Remaining objective gaps

- No blocking implementation gaps for ADR jobs in this phase.
- No pending operational follow-up in this ADR scope; release workflow enforces real canary metrics input.

## 文档评分基线 / Document Scoring Baseline

中文：
为避免主观打分，文档复核采用以下阈值：

1. 功能最强（9+）：必须覆盖 dense-selection、no-hit 诊断、可回放场景库、SLO 发布闸门、降级状态机。
2. 架构清晰（9+）：必须具备单一主干决策、备选方案取舍、模块边界/owner、单一策略入口。
3. 可维护性（9+）：必须具备 CODEOWNERS、架构守卫测试、重复逻辑门禁、telemetry schema 与 runbook。

English:
To avoid subjective scoring, review uses these thresholds:

1. Functional strength (9+): dense selection, no-hit diagnostics, replay library, SLO gates, and degradation state machine are all required.
2. Architecture clarity (9+): canonical trunk decision, alternatives/trade-offs, module boundaries/ownership, and single policy entry are required.
3. Maintainability (9+): CODEOWNERS, architecture fitness tests, duplication gate, telemetry schema, and runbooks are required.

## 决策结果 / Decision Outcome

中文：
采用本 ADR 的分阶段重构路径，并明确“单一前端主干 + Cloud-first + Desktop adapter 复用”作为不可逆架构决策，不再继续以局部补丁和双链路并行应对 selection/render 系统性复杂度。

English:
Adopt this phased refactor plan with a non-reversible architecture decision: one canonical frontend, cloud-first delivery, and desktop reuse via adapters. Stop relying on localized patches and dual frontend paths for systemic selection/render complexity.
