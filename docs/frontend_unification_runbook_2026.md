# Frontend Release Runbook (2026)

## Scope

This runbook governs the single HyCAD distribution defined by ADR-0008:

- default product route: `/workspace/index.html`
- complete command-workspace source: `hycad-app-cloud/index.html` and `web/modules/*`
- distribution/build owner: `apps/hycad-web-ui`
- explicit diagnostics route: `/?surface=render-test`
- shared renderer: Rust/WASM `CadRenderer`

The former compatibility migration is closed. `/cloud-shell/`, compatibility
queries and compatibility banners are not rollback mechanisms.

## Rollout Sequence

1. `canary`: internal users and synthetic/known DXF scenes
2. `10%`: low-risk tenants
3. `50%`: mixed tenants and desktop package smoke
4. `100%`: global rollout

Progression requires product-route smoke, text/parser regressions, Cloud/Desktop
runtime parity, and an unexhausted error budget.

## Mandatory Gates

- `cargo test -p hycad-parser -p hycad-core -p hycad-app-cloud`
- `cargo test --manifest-path third-party/glyphon/Cargo.toml`
- `bun run --cwd apps/hycad-web-ui typecheck`
- `bun run --cwd apps/hycad-web-ui test`
- `bun run --cwd apps/hycad-web-ui build`
- `bun run --cwd apps/hycad-web-ui test:e2e:prepared`
- `python3 scripts/generate_web_desktop_parity_report.py`
- `python3 scripts/check_web_desktop_parity_report.py artifacts/unified-frontend/web-desktop-parity-report-latest.json 0.9999`
- `python3 scripts/check_unified_version_sync.py`
- `python3 scripts/check_frontend_duplication_guard.py`
- `python3 scripts/check_architecture_docs_guard.py`
- `python3 scripts/check_no_egui_runtime_path.py`

`docs/benchmarks/release_canary_metrics_2026.sample.json` is a contract sample,
not rollout evidence.

## Emergency Rollback

Rollback changes renderer policy, not the UI ownership model:

1. Disable `selectionWorker`.
2. Disable `selectionOverlay`.
3. Force the GL safety profile if WebGPU is the incident source.
4. Roll back to the previous known-good artifact while retaining the complete
   command workspace as the default route.

Incident payload:

- `get_render_stats` dump, including text candidate/render/rejection counters
- active feature flags
- scene hash/path and reproduction viewport
- runtime backend and fallback reason
- browser/GPU/device-pixel/backing-store information

## Ownership

- Product workflow: `hycad-app-cloud/index.html`, `hycad-app-cloud/web/modules/*`
- Distribution and diagnostics: `apps/hycad-web-ui`
- Runtime adapters: `apps/hycad-web-ui/src/cad-runtime/*`
- Render core and CAD text: `hycad-core`
- DXF semantics: `hycad-parser`
- Governance: architecture guards and ADR updates
