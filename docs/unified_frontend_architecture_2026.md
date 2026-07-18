# Unified Frontend Architecture 2026 / 统一前端架构 2026

- Status / 状态: Active baseline
- Last updated / 最后更新: 2026-07-18
- Product surface / 正式产品界面: `hycad-app-cloud/index.html` + `web/modules/*`
- Distribution owner / 发布入口: `apps/hycad-web-ui`
- Render diagnostics / 渲染诊断页: `apps/hycad-web-ui/src/RenderTestApp.tsx`
- Render authority / 渲染权威: Rust `CadRenderer` (`hycad-core`)
- Decision / 决策: ADR-0008 supersedes the frontend-surface parts of ADR-0004/0005

## 1. One product, one default / 单一产品默认入口

The complete command workspace is the product UI. Its historical package name,
`hycad-app-cloud`, is a source-directory name only; it no longer means
“compatibility shell”. The workspace owns the ribbon, CAD commands, command
line, layers, selection tools, viewport HUD and production input behavior.

完整命令工作区是唯一正式 UI。`hycad-app-cloud` 只是历史源码目录名，不再表示
“兼容界面”。Ribbon、CAD 命令、命令行、图层、选择工具、视口 HUD 与正式输入行为
均由该工作区承载。

Published routes:

| Route | Role | Availability |
| --- | --- | --- |
| `/` | Distribution bootstrap; immediately replaces the URL with `/workspace/` | Default |
| `/workspace/index.html` | Complete command workspace | Product |
| `/?surface=render-test` | Minimal renderer/font diagnostics | Test-only, explicit |

There is no `/cloud-shell/` route, compatibility query, migration banner or
compatibility-window metadata. The diagnostic surface must not become a second
product UI and must link back to `/workspace/`.

## 2. Build and packaging ownership / 构建与发布边界

```text
hycad-app-cloud/index.html + web/modules/*
              │
              ├─ sync-workspace-assets.cjs ──> public/workspace/*
              │
hycad-app-cloud/pkg/* (current wasm-pack output)
              └──────────────────────────────> public/engine/pkg/*

Fontsource packages ─────────────────────────> public/ui-fonts/*

Vite distribution ───────────────────────────> out/*
```

Rules:

- `apps/hycad-web-ui` owns packaging, the root route, same-origin UI fonts,
  Playwright coverage and the Tauri `frontendDist`.
- `sync-workspace-assets.cjs` validates command-workspace markers and always
  rewrites the workspace and parse worker to the same canonical WASM package.
- Generated `public/workspace`, `public/engine` and `public/ui-fonts` directories
  are disposable build outputs and are never hand-edited.
- `main.ts` is a framework-free route boundary only. Product CAD commands are
  not duplicated into the diagnostic React surface; React, diagnostic styles,
  fonts and `RenderTestApp` load only when the explicit query is present.

## 3. Runtime and rendering authority / 运行时与渲染权威

Both product and diagnostic surfaces instantiate the same Rust/WASM engine.
All CAD geometry, selection overlays and CAD text are encoded by `CadRenderer`
into one WGPU frame graph and one command submission.

Required invariants:

- No Canvas 2D CAD-text overlay and no independent browser text-coordinate
  system.
- No rectangle placeholder, legacy SDF atlas or parallel glyph shader.
- Frontends request presentation; Rust `CloudApp::needs_render()` is the source
  of truth for whether finite renderer work remains.
- Canvas input is converted with the actual backing-store/CSS ratios, not an
  assumed `devicePixelRatio`.
- Feature fallback may change backend policy, but must not create another scene
  or selection state machine.

## 4. CAD text coordinate contract / CAD 文字坐标契约

Text uses one explicit two-stage transform:

```text
DXF insertion/alignment point --camera--> screen anchor
local layout offset ---------------------> draw origin
glyph quad --rotate about screen anchor--> final screen position
```

- The insertion/alignment point alone passes through the camera transform.
  Horizontal and vertical justification offsets remain local text-space pixel
  offsets; this prevents Y-sign errors and camera rotation from moving titles.
- Final screen rotation is `-(entity_rotation + camera_rotation)` because DXF
  uses a Y-up coordinate system while screen coordinates are Y-down.
- TEXT `Aligned`/`Fit` derive their angle from the two alignment points; TEXT
  `Middle` centers on its second alignment point.
- MTEXT uses its serialized X-axis direction vector (groups 11/21); group 50
  is a radians-only fallback for records that retain the legacy angle form.
- Screen culling uses the conservative rotated four-corner bounds. Rotated text
  is viewport-clipped after transform and must not be discarded by an
  axis-aligned pre-rotation clip.

See ADR-0006 for fonts, caching, atlas recovery and scaling invariants.

## 5. UI/domain boundaries / UI 与领域边界

The existing TypeScript domain and runtime-adapter modules remain reusable
contracts for Web/Tauri capabilities and diagnostic tooling:

- `cad-domain/*` must not contain platform checks.
- `cad-runtime/*` must not implement CAD command semantics.
- `hycad-app-cloud/web/modules/*` owns the command-workspace browser adapters
  and must not implement geometry or text rasterization.
- Selection result decoding and feature-flag application have one owner per
  surface; shared Rust state remains authoritative.

## 6. Change and cleanup policy / 修改与清理规则

Before merge:

1. Root navigation must resolve to `/workspace/`; the test surface must require
   `surface=render-test`.
2. Any renderer, text-coordinate or frontend-boundary change must update an ADR
   or this document.
3. Retired route tokens (`cloud-shell`, `compat-shell`) and retired text-pipeline
   files are forbidden in active source and build scripts.
4. Rust unit tests cover parser semantics, placement, rotation and conservative
   culling; browser tests cover both default workspace and explicit diagnostics.
5. Required gates include `cargo test`, frontend typecheck/unit tests,
   architecture guards, WASM build, production Vite build and Playwright smoke.

Mandatory governance commands:

- `python3 scripts/check_frontend_duplication_guard.py`
- `python3 scripts/check_architecture_docs_guard.py`
- `python3 scripts/check_unified_version_sync.py`
- `cargo test -p hycad-app-cloud --tests`
