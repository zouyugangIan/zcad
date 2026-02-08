# Render Health Runbook (2026)

## 1. Scope

This runbook covers production troubleshooting and rollout controls for:

- Selection overlay pipeline (`selection mask + overlay pass`)
- Selection worker preview pipeline
- Render recovery loop (`surface timeout/lost/outdated/oom`)
- Text glyph miss observability

## 2. Health Signals

Primary dashboard metrics (frontend health board + `get_render_stats`):

- `health.score` (0-100)
- `health.black_frame_rate` (%)
- `health.recovery_latency_ms`
- `health.loaf_count_30s`
- `health.command_failure_rate` (%)
- `text_cache.glyph_miss_rate`
- `recovery.consecutive_surface_errors`
- `recovery.last_recovery_action`
- `flags.selection_overlay`

## 3. Triage Order

1. Confirm whether issue is global or scene-specific.
2. Check `recovery.last_recovery_action` and `consecutive_surface_errors`.
3. Check feature flags (`selectionOverlay`, `selectionWorker`).
4. Check text path (`glyph_miss_count/rate`, sample list).
5. If still unclear, switch to stable fallback path and capture logs.

## 4. Fast Recovery Actions

### 4.1 Browser Runtime Toggle

From browser devtools console:

```js
setFeatureFlag("selectionWorker", false)
setFeatureFlag("selectionOverlay", false)
```

One-shot rollback:

```js
rollbackSelectionPipeline()
```

### 4.2 URL Override (No Console)

Append to URL query:

- Disable worker: `?ff_selection_worker=0`
- Disable overlay: `?ff_selection_overlay=0`
- Disable health board: `?ff_health_board=0`
- Enable state debug panel: `?ff_state_debug=1`

### 4.3 Fault Injection Validation

```bash
scripts/run_surface_fault_injection_checks.sh
```

## 5. Glyph Miss Investigation

Run probe and inspect failed samples:

```bash
cargo run -p hycad-core --bin glyph_miss_probe -- docs/glyph_samples_2026.json --output artifacts/text-regression/glyph-miss-manual.json
python3 scripts/check_glyph_miss_budget.py artifacts/text-regression/glyph-miss-manual.json 0.00
```

Failure output includes:

- missing character/codepoint
- font family + fallback chain
- suspect scene sample label

## 6. Release and Rollback Strategy

Rollout phases:

1. `canary`: internal + synthetic scenes only
2. `10%`: low-risk tenants
3. `50%`: mixed tenants
4. `100%`: global enable

Rollback triggers (any one):

- `health.score < 80` for 5+ minutes
- `black_frame_rate > 0.2%`
- `command_failure_rate > baseline + 1.0%`
- `glyph_miss_rate > 0`

Rollback sequence:

1. Disable `selectionWorker`
2. Disable `selectionOverlay`
3. Keep degraded mode telemetry on
4. Open incident ticket with attached `get_render_stats` payload

## 7. On-Call Checklist

- [ ] Capture `get_render_stats` JSON
- [ ] Capture current feature flags
- [ ] Capture current scene file path/hash
- [ ] Attempt runtime rollback
- [ ] Verify recovery (`<= 3` frames)
- [ ] File postmortem note with action items

## 8. Cross-Origin Isolation Deployment Templates

`SharedArrayBuffer` and `measureUserAgentSpecificMemory()` require cross-origin isolation.
Use one of the following server templates.

### 8.1 Nginx

```nginx
location / {
    add_header Cross-Origin-Opener-Policy "same-origin" always;
    add_header Cross-Origin-Embedder-Policy "require-corp" always;
    add_header Cross-Origin-Resource-Policy "same-origin" always;
    try_files $uri $uri/ /index.html;
}
```

### 8.2 Caddy

```caddyfile
header {
    Cross-Origin-Opener-Policy "same-origin"
    Cross-Origin-Embedder-Policy "require-corp"
    Cross-Origin-Resource-Policy "same-origin"
}
```

### 8.3 Local Validation

1. Open browser console and check `window.crossOriginIsolated === true`.
2. Confirm capability log includes `"sharedArrayBuffer":true`.
3. Confirm HUD `MEM` section no longer shows `MEM-SYS unavailable` (when browser supports API).
