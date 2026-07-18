# ADR-0007: Render Frame Transactions and Canvas Coordinate Contract

- Status: Accepted
- Date: 2026-07-15
- Scope: `hycad-core` frame lifecycle and Cloud canvas input boundary

## Context

The on-demand RAF loop stops when `CloudApp::needs_render()` becomes false. Two
renderer paths requested a follow-up frame from inside `CadRenderer::render()`:
deferred zoom rebuild and blank-frame direct-draw recovery. The successful frame
then called `RenderState::mark_clean()` and erased those new invalidations.

Deferred rebuild also ran after GPU culling/indirect preparation, allowing one
frame to mix rebuilt buffers with stale derived draw state. Separately, the
browser sized the canvas backing store in physical pixels while wheel and pan
events supplied CSS pixels. On HiDPI displays, zoom therefore used the wrong
anchor and could move the drawing out of the viewport.

## Decision

1. A render captures an invalidation generation at frame start. Successful frame
   completion only clears dirty flags when no newer invalidation was raised.
2. Finite deferred renderer work is explicit state and participates directly in
   `CadRenderer::needs_render()` until it converges.
3. Deferred buffer/tessellation rebuild runs before culling, AABB upload, and
   indirect command preparation for that frame. Buffer recreation requests one
   finite follow-up presentation frame, which is required by the WebGL fallback
   and removes the historical dependency on a later pointer event.
4. Browser coordinates cross the WASM boundary only in canvas backing-store
   pixels. Conversion uses `canvas.width / rect.width` and
   `canvas.height / rect.height`, not raw `devicePixelRatio`.
5. CI builds the current `hycad-app-cloud` WASM before browser tests and runs the
   `hycad-core` renderer lifecycle suite. A committed Bun lockfile is required.
   Web, Tauri, E2E, and visual entry points generate WASM themselves; only an
   explicitly named `*:prepared` step may reuse output built earlier in the same
   pipeline.

## Invariants

- An invalidation raised during a frame survives that frame's completion.
- Pending renderer work keeps RAF alive for a finite number of frames and then
  returns to a truly idle state.
- A frame never prepares culling/indirect state from an older buffer generation
  than a deferred rebuild applied in that frame.
- Wheel, pan, selection, snap, and command input use one coordinate adapter.
- Browser tests must execute the WASM produced from the same source revision.

## Consequences

Continuous zoom retains input coalescing and idle rendering remains stopped.
After zoom settles, the configured stabilization frames plus one presentation
confirmation frame are added. The transaction also makes blank-frame recovery
reliable without special-case post-`mark_clean` invalidation.

ADR-0008 subsequently made this complete command workspace the canonical UI.
Its on-demand RAF loop remains a thin presentation adapter over
`CloudApp::needs_render()`; the TypeScript `ViewRenderScheduler` is diagnostic
infrastructure and must not become a parallel product scheduler.

## Verification

- Pure RenderState tests cover in-frame invalidation preservation.
- Deferred rebuild tests cover scheduler visibility and finite convergence.
- Canvas coordinate tests cover DPR 2, non-uniform backing ratios, and the 8192px
  backing-store cap scenario.
- Cloud module smoke tests prevent direct DPR conversion from returning.
- CI runs current WASM build, Rust core/cloud tests, frontend unit tests, and
  Playwright suites.
