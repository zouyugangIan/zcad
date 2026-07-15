# Unified Frontend Architecture 2026 / 统一前端架构 2026

- Status / 状态: Active baseline
- Last updated / 最后更新: 2026-07-15
- Canonical frontend / 唯一主干前端: `apps/hycad-web-ui`
- Compatibility shell / 兼容壳层: `hycad-app-cloud/index.html` (no new business logic)

## 1. Scope / 范围

English:

- One frontend domain model for Cloud and Desktop.
- Desktop runtime differences are limited to adapters in `cad-runtime/*`.
- Compatibility shell only proxies compatibility features and rollout flags.
- `hycad-ui-egui` and `hycad-app-desktop` remain as retained code only; they are excluded from workspace runtime/build path.

中文：

- Cloud 与 Desktop 共用同一前端域模型。
- 桌面端差异仅允许出现在 `cad-runtime/*` adapter。
- 兼容壳层仅保留兼容代理与发布回滚开关，不允许新增业务状态机。
- `hycad-ui-egui` 与 `hycad-app-desktop` 仅保留代码，不参与 workspace 主链路构建与运行。

## 2. Layered Model / 分层模型

```text
UI Shell (React app, compatibility-host redirect)
  -> cad-domain/command
  -> cad-domain/selection
  -> cad-domain/view
  -> cad-domain/offline
  -> cad-domain/capability
  -> cad-domain/wasm
  -> cad-runtime adapters (web/tauri)
  -> wasm package APIs
```

Mandatory boundaries:

- `cad-domain/*` must not contain platform checks (`__TAURI__`, browser plugin names).
- `cad-runtime/*` must not implement CAD business rules.
- `cloud-shell/index.html` must not add new selection/render state machines.

## 3. Module Contracts / 模块契约

| Module                                         | Responsibility                                                                              | Must Not Do                                            | Owner             |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------- | ------------------------------------------------------ | ----------------- |
| `cad-domain/capability/parallelMode.ts`        | Runtime profile resolution (`backend`, `AAProfile`, fallback reason), one-time apply latch  | Direct DOM mutations, direct wasm calls                | Frontend Platform |
| `cad-domain/capability/featureFlagProvider.ts` | OpenFeature-style provider/hook lifecycle; deterministic fallback when provider unavailable | Feature-specific side effects                          | Frontend Platform |
| `cad-domain/capability/wasmHandshake.ts`       | Export manifest handshake and degrade contract (`runtime.export_degraded`)                  | Throw startup-fatal errors on missing optional exports | Frontend Platform |
| `cad-domain/wasm/bridge.ts`                    | Typed decode for object/map payloads                                                        | Runtime policy decisions                               | Frontend Platform |
| `cad-domain/selection/selectionController.ts`  | Unified selection state machine (`idle/drag_preview/commit/cancel`)                         | Rendering scheduling                                   | CAD Interaction   |
| `cad-domain/selection/overlayPolicy.ts`        | Selection overlay/worker rollback policy with runtime profile inputs                        | Direct feature-flag transport integration              | CAD Interaction   |
| `cad-domain/offline/offlinePolicy.ts`          | Offline 2D capability tiering and security-aware feature gates                              | Persisting queue state or mutating runtime adapters    | CAD Platform      |
| `cad-domain/offline/operationJournal.ts`       | Deterministic local operation journal and sync batch handoff                                | Conflict resolution policy owned by backend            | CAD Platform      |
| `cad-domain/view/viewScheduler.ts`             | Single frame invalidation queue and RAF coalescing                                          | Selection mutation                                     | CAD Interaction   |
| `cad-runtime/webRuntime.ts`                    | Browser capabilities (file picker, clipboard, download)                                     | CAD command semantics                                  | Runtime Adapter   |
| `cad-runtime/tauriRuntime.ts`                  | Tauri plugin bridge with web fallback                                                       | CAD command semantics                                  | Runtime Adapter   |

## 4. Runtime Policy Standard / 运行时策略标准

Runtime profile resolver output must be a single immutable object per session:

- `profileId`: `webgpu_primary | gl_fallback | safe_mode`
- `backend`: `webgpu | gl | safe`
- `aaProfile`: `msaa | post_aa | off`
- `fallbackReason`: `none | webgpu_available_but_no_adapter | device_lost | webgpu_unavailable | webgl_unavailable`
- `selectionOverlay`: `full | degraded | disabled`
- `selectionWorker`: `enabled | disabled`

Rules:

- Apply profile once through `RuntimePolicyLatch` at startup.
- On WebGPU adapter missing or device lost, degrade deterministically to GL or safe mode.
- Recovery window for degraded mode is fixed at 2 seconds for stabilization telemetry.

## 5. Selection State Machine Standard / 选择状态机标准

States:

- `idle`
- `drag_preview`
- `commit`
- `cancel`

Events:

- `pick`
- `drag.start`
- `drag.preview`
- `drag.commit`
- `cancel`
- `clear`
- `settle`

Invariants:

- Preview updates are generation-safe: stale generation must be ignored.
- `drag.commit` with empty IDs must follow explicit `clearOnNoHit` policy.
- `settle` resets transient states to `idle` without mutating committed selection.

## 6. Render Scheduling Standard / 渲染调度标准

`ViewRenderScheduler` is the target sole frame invalidation source in the
canonical React runtime. During the compatibility window, the compatibility
shell temporarily owns the equivalent RAF loop; the cutover must replace that
loop atomically rather than introduce a second scheduler.

The Rust renderer is the source of truth for whether another frame is required.
After every frame, the frontend must consult `CloudApp::needs_render()`; this
includes both dirty state and finite deferred renderer work. Renderer frame
completion is transactional: invalidations raised during a frame cannot be
cleared with the work consumed at frame start. Deferred buffer rebuild must run
before culling and indirect-draw preparation for that frame, then request one
finite presentation-confirmation frame.

Required API semantics:

- `invalidate(reason)` queues reasons.
- `request(render, reason?)` coalesces into one RAF frame.
- `requestIfNeeded(render)` schedules only when invalidated.
- `cancel()` cancels RAF but keeps invalidation reasons for retry.
- Canvas input sent to Rust uses backing-store pixels from the actual
  backing/CSS ratio; raw `devicePixelRatio` is not a coordinate contract.

Reason priority:

1. `runtime_fallback`
2. `resize`
3. `selection`
4. `command`
5. `view`
6. `hover`
7. `manual`

Follow-up: resize/MSAA stabilization is still frame-count based. Before the
canonical scheduler cutover, it must become explicit finite pending work so an
on-demand RAF cannot stop before quality restoration converges.

## 7. Feature Flag Lifecycle Standard / Feature Flag 生命周期标准

Provider statuses:

- `ready`
- `not_ready`
- `error`

Hook lifecycle order:

1. `before`
2. provider evaluation
3. `error` (only when needed)
4. `after`
5. `finally`

Determinism rules:

- Provider missing or not ready must return default value.
- Provider errors must return default value and include `errorMessage`.
- Hook order must be stable and test-covered.

## 8. Telemetry Contract Hooks / 可观测性契约钩子

Canonical frontend emits:

- `runtime.export_degraded` when wasm handshake fails required exports.
- `runtime.backend_fallback` when runtime profile degrades backend.
- `sync.offline_queue_flushed` when offline journal batches are committed.
- `security.offline_license_blocked` when a feature is denied by offline policy.

Field rules:

- High-cardinality fields are log-only (`missing_exports` details).
- Metrics tags must keep low cardinality (`backend`, `fallback_reason`, `aa_profile`).

## 9. Compatibility Shell Constraints / 兼容壳层约束

Allowed in `hycad-app-cloud/index.html`:

- Startup compatibility checks
- Feature rollout toggles
- Redirect/proxy behavior
- Compatibility-window deprecation notice (`[compat-shell]`) and migration banner

Forbidden in `hycad-app-cloud/index.html`:

- New selection or render state machines
- New map/object decode branches for business logic
- New canonical runtime policy branches

Compatibility window contract:

- Unified shell must load cloud shell via explicit query: `?compat=1&source=unified-shell&window=v2026.2-v2026.3`
- Compatibility page must expose `window.__HYCAD_COMPAT_WINDOW__`
- Compatibility page must render `data-testid="compat-shell-banner"` for migration visibility

## 10. Governance and CI Gates / 治理与 CI 门禁

Mandatory gates:

- `scripts/check_unified_version_sync.py`
- `scripts/check_frontend_duplication_guard.py`
- `scripts/check_architecture_docs_guard.py`
- `scripts/check_error_budget_policy.py`

Required tests:

- `cad-domain/capability/*.test.ts`
- `cad-domain/offline/*.test.ts`
- `cad-domain/selection/*.test.ts`
- `cad-domain/view/*.test.ts`
- `hycad-app-cloud/tests/frontend_module_smoke.rs`
- `hycad-app-cloud/tests/wasm_api_contract.rs`

## 11. Change Checklist / 变更检查清单

Before merge:

1. Does the change keep `apps/hycad-web-ui` as the single business trunk?
2. Are runtime policy/selection/scheduler changes covered by unit tests?
3. If core module changed, was ADR/architecture docs updated?
4. Does the change avoid new logic in compatibility shell?
5. Are fallback and telemetry semantics still deterministic?
