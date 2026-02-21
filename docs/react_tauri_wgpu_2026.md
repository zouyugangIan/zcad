# React + Tauri + Rust/WGPU (2026) Architecture Guardrails

## 1) Ownership Boundaries

- Rust (`hycad-core`, `hycad-app-cloud`): geometry model, command execution, render loop, culling, text batching.
- React (`apps/hycad-web-ui/src`): shell layout, command panel, layer/property UI, diagnostics UI.
- Runtime adapters (`apps/hycad-web-ui/src/cad-runtime/*`): environment-specific bridge only (web vs tauri).

Rule: React must not own per-frame render state.

## 2) State Design

- Keep large CAD payloads out of React component state.
- Store IDs and lightweight projections in React state; fetch detail on demand.
- Use immutable snapshots for UI, but send batched deltas to Rust.
- Keep selection, active command, and viewport metadata in a thin UI store.

Rule: render data stays in Rust, UI metadata stays in React.

## 3) Input/Event Pipeline

- Collect pointer events at high frequency, batch by `requestAnimationFrame`.
- Avoid direct `setState` on every mouse move.
- Send compact payloads (`command + numeric args`), avoid large JSON blobs.
- Prefer explicit command envelopes over ad-hoc string parsing for new APIs.

Rule: throttle at UI edge, execute in Rust core.

## 4) React Pitfalls To Avoid

- Do not recreate runtime singletons in component render paths.
- Keep effect dependencies minimal and deterministic.
- Avoid deep object dependencies in `useEffect`; use stable IDs/timestamps.
- Memoize expensive selectors and derived lists.
- Virtualize large lists (layers, properties, entity lists).

Rule: React handles intent and presentation, not CAD compute.

## 5) Performance Baseline

- Target stable frame budget from Rust renderer first.
- Measure:
  - input-to-render latency
  - command round-trip latency
  - React commit duration
  - wasm memory growth over long sessions
- Fail CI if regressions exceed agreed thresholds.

Rule: enforce budgets with tests, not manual inspection.

## 6) Release Strategy

- Keep desktop shell and cloud frontend on the same React codebase.
- Version runtime adapter contracts with explicit schema version fields.
- Introduce new frontend features behind capability flags when Rust API evolves.

Rule: one UI codebase, versioned runtime contracts.
