# Render Health Runbook 2026 / 渲染健康排障手册 2026

- Scope / 范围: blank-frame, selection-after-disappear, backend fallback oscillation
- Target time / 目标时长: first triage in 15 minutes
- Applies to / 适用: Cloud + Desktop (canonical frontend path)

## 1. Trigger Conditions / 触发条件

Start this runbook when any condition is met:

- `render.blank_frame_suspect` alert fires.
- `runtime.backend_fallback` repeats in the same session.
- User reports "selection succeeded but geometry disappears".

## 2. 15-Minute Triage Flow / 15 分钟排查流程

### 0-3 min: Capture evidence / 证据采集

Collect:

- `get_render_stats` output (with schema/build fields)
- runtime profile (`backend`, `aaProfile`, `fallbackReason`)
- active flags (`selectionOverlay`, `selectionWorker`, `textOverflowClip`)
- last 200 lines of browser console
- scene identifier/hash and viewport size

### 3-8 min: Classify failure / 分类故障

Classify into one bucket:

- **Data empty**: geometry count or buffer instances are zero.
- **Draw skipped**: geometry exists but draw calls are zero.
- **Cache stale**: bundle/buffer generation mismatch.
- **Selection policy rollback**: overlay/worker disabled unexpectedly.

### 8-12 min: Apply safe rollback / 应用安全回滚

Rollback order:

1. Disable `selectionWorker`.
2. Disable `selectionOverlay`.
3. Force GL safety profile.
4. If unresolved, route to previous stable artifact.

Each rollback step must emit telemetry and timestamp.

### 12-15 min: Declare incident status / 事件结论

Produce incident note:

- severity (`critical|major|minor`)
- current blast radius
- rollback step applied
- next owner and ETA

## 3. Decision Matrix / 决策矩阵

| Signal                                     | Immediate Action                           | Owner             |
| ------------------------------------------ | ------------------------------------------ | ----------------- |
| `instance_count > 0 && draw_calls == 0`    | Force direct draw fallback next frame      | Renderer owner    |
| Repeated `webgpu_available_but_no_adapter` | Freeze in GL profile for session           | Frontend platform |
| `device_lost` events                       | Degrade to GL/safe, disable overlay worker | Frontend platform |
| `selection.no_hit` unknown > 1%            | Enable no-hit diagnostics logging          | CAD interaction   |
| Any unrecoverable blank frame              | Canary stop + release freeze               | Release manager   |

## 4. Mandatory Artifacts / 必须产物

Attach to incident ticket:

- Runtime profile snapshot
- Telemetry event payload samples:
  - `render.blank_frame_suspect`
  - `runtime.backend_fallback`
  - `runtime.export_degraded` (if handshake degraded)
- Feature flag evaluation trace (provider status + hook order)
- Reproduction script and scene file pointer

## 5. Recovery Validation / 恢复验证

After rollback/fix:

1. Replay stress scenario:
   - large DXF load
   - 200x rapid select actions
   - resize storm (window resize loop)
2. Confirm no unrecoverable blank frame.
3. Confirm telemetry alerts return below threshold.

## 6. Escalation Policy / 升级策略

Escalate immediately when:

- same root cause repeats twice in 24h
- blank frame persists after step 3 rollback
- error budget burn exceeds stage threshold

Escalation chain:

1. Frontend oncall
2. Renderer owner
3. Release manager
4. Incident commander

## 7. Post-Incident Checklist / 事后复盘清单

Required before closing:

1. Root cause linked to code path and commit.
2. Missing invariant/test documented and added.
3. ADR or architecture doc updated when behavior changed.
4. Canary policy and rollback thresholds re-evaluated.
