# Frontend Unification Runbook (2026)

## Scope

This runbook governs migration from compatibility-shell `hycad-app-cloud/index.html` business logic
to canonical `apps/hycad-web-ui`.

Goals:

- one frontend feature trunk (`apps/hycad-web-ui`)
- cloud-first delivery
- desktop reuse through runtime adapters
- compatibility shell as compatibility facade only

## Migration Window Policy

1. Compatibility window: 1 release cycle.
2. During window:
   - compatibility shell may proxy/forward only
   - no new business state machine in compatibility shell
   - no new decode schema branch in compatibility shell
3. End of window:
   - remove compatibility shim for the migrated scope
   - keep rollback tags for one additional release

## Rollout Sequence

1. `canary`: internal + synthetic scenes
2. `10%`: low-risk tenants
3. `50%`: mixed tenants
4. `100%`: global rollout

Progression requirement:

- parity checks pass for cloud/desktop
- error budget not exhausted
- no unresolved critical blank-frame incidents

## Mandatory Gates

Before promoting each stage:

- `cargo test -p hycad-app-cloud --tests`
- `python3 scripts/generate_web_desktop_parity_report.py`
- `python3 scripts/check_web_desktop_parity_report.py artifacts/unified-frontend/web-desktop-parity-report-latest.json 0.9999`
- `python3 scripts/check_release_slo_canary_gate.py <real-canary-metrics.json>`
- `python3 scripts/check_unified_version_sync.py`
- `python3 scripts/check_frontend_duplication_guard.py`
- `python3 scripts/check_architecture_docs_guard.py`
- `python3 scripts/check_no_egui_runtime_path.py`

Notes:

- `docs/benchmarks/release_canary_metrics_2026.sample.json` is contract sample only and must not be used for rollout promotion.

## Emergency Rollback

Rollback order:

1. Disable `selectionWorker`
2. Disable `selectionOverlay`
3. Force GL safety profile
4. Route affected entry back to compatibility-shell adapter

Incident payload:

- `get_render_stats` dump
- active feature flags
- scene hash/path
- runtime profile/backend information

## Ownership

- Canonical frontend: `apps/hycad-web-ui`
- Runtime adapters: `apps/hycad-web-ui/src/cad-runtime/*`
- Render core: `hycad-core/src/renderer.rs`
- Compatibility facade: `hycad-app-cloud/index.html`
- Governance: `.github/CODEOWNERS` + ADR updates
