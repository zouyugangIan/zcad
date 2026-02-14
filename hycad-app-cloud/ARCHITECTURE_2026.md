# HyCAD Cloud Architecture (2026)

## Design goals
- Keep a single stable entry crate (`src/lib.rs`) for `CloudApp` lifecycle/state.
- Move high-churn API surfaces out of the monolith into focused modules.
- Remove historical parallel implementations to avoid divergence.

## Current module boundaries
- `src/lib.rs`
  - CloudApp type/lifecycle, state coordination, renderer integration, shared utilities.
  - Minimal wasm bootstrap (`create_cloud_app`, `initialize_app`, etc.).
- `src/cloud_app/core.rs`
  - Responsive mode orchestration and runtime error reporting.
- `src/cloud_app/export.rs`
  - Export orchestration and format key exposure.
- `src/cloud_app/commands.rs`
  - Drawing command execution pipeline (`line/circle/arc/rectangle/polyline/point/hatch`).
  - Selection-based hatch boundary extraction and hatch command orchestration.
- `src/cloud_app/selection.rs`
  - Selection interaction orchestration (`pick/select/box-preview/clear`) and measurement API.
- `src/cloud_app/editing.rs`
  - Editing command orchestration (`move/copy/rotate/scale/mirror/delete/trim/offset/fillet/chamfer`).
- `src/cloud_app/selection_geometry.rs`
  - Shared selection geometry kernel (window/crossing hit tests for line/arc/ellipse/polyline/bulge).
  - Selection mode primitives (`SelectionRect`, `SelectionModifier`, `BoxSelectionMode`).
- `src/wasm_api/view.rs`
  - View and coordinate conversion exports.
- `src/wasm_api/selection.rs`
  - Selection/pick/box-selection exports.
- `src/wasm_api/drawing.rs`
  - Drawing command exports and preview exports.
- `src/wasm_api/editing.rs`
  - Editing command exports (`move/copy/rotate/scale/mirror/trim/offset/fillet/chamfer/delete`).
- `src/wasm_api/export.rs`
  - Export and rkyv parsing exports.
- `src/wasm_api/app.rs`
  - App/runtime/layer orchestration exports.
- `src/wasm_api/command.rs`
  - Command lifecycle/history/feedback/lineweight-overlay exports.
- `src/wasm_api/osnap.rs`
  - Object-snap exports and settings.

## Legacy cleanup
- Deleted obsolete parallel entry files:
  - `src/lib_full.rs`
  - `src/lib_minimal.rs`
  - `src/minimal.rs`

These files were not part of the active build path and created long-term maintenance ambiguity.
