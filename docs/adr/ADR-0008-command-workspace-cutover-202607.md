# ADR-0008: Complete Command Workspace as the Canonical UI / 完整命令工作区作为正式界面

- Date / 日期: 2026-07-18
- Status / 状态: Accepted / 已采纳
- Scope / 范围: `apps/hycad-web-ui`, `hycad-app-cloud`, `hycad-core`, desktop packaging
- Supersedes / 取代: ADR-0004 and the frontend-surface/cutover portions of ADR-0005
- Complements / 补充: ADR-0006 (font and CAD-text renderer)

## Context / 背景

The previous cutover made a minimal React renderer workspace the default while
the complete ribbon, command line, layers and CAD-command interface was exposed
as a “compatibility” route. That inverted product ownership: new renderer/font
work was visible in the minimal surface, while the established product workflow
was demoted despite already consuming the same Rust/WASM engine.

上一次切换把精简 React 渲染页设为默认，并把包含 Ribbon、命令行、图层和 CAD 命令
的完整界面标记为“兼容入口”。这与产品职责相反：两者本就使用同一 Rust/WASM 引擎，
却让测试页成为默认、正式工作流被降级。

## Decision / 决策

1. `hycad-app-cloud/index.html` and its `web/modules/*` are the canonical,
   complete command workspace.
2. The Vite root is a packaging bootstrap and defaults to
   `/workspace/index.html?source=canonical-workspace`.
3. The minimal React UI is renamed `RenderTestApp` and is reachable only through
   `?surface=render-test`. It is retained for engine, font, HiDPI and telemetry
   diagnostics, not as a second product trunk.
4. `/cloud-shell/`, `compat=1`, compatibility banners, sunset metadata and their
   sync/build names are retired immediately.
5. Both surfaces consume one current `hycad_app_cloud.wasm` package and the same
   Rust `CadRenderer`. Product UI ownership does not permit a browser text
   overlay or a second renderer.
6. CAD-text anchoring and rotation land in the shared Rust renderer/parser so
   the complete command workspace receives the feature automatically.
7. File selection/drop remains owned by the command workspace's single
   JavaScript-to-WASM load boundary. The unused Rust `WebFileHandler` and
   no-op preview exports, legacy `public/fonts` directory, PWA manifest and
   service-worker cache path are removed instead of competing for browser
   events or serving stale bundles.

## Consequences / 结果

- Opening HyCAD preserves all established CAD commands by default.
- Renderer/font fixes have one implementation and are exercised through both
  product and diagnostic entrypoints.
- The source tree has no ambiguous “new UI vs compatibility UI” language.
- File I/O and cache ownership have one active browser path; no hidden body
  drop listener or service worker can retain an older workspace.
- The historical `hycad-app-cloud` directory name remains for package stability;
  renaming it is unrelated churn and is explicitly not a runtime distinction.
- Future work may modularize the command workspace, but it must preserve the
  route and behavior contract and must not recreate parallel state machines.

## Verification / 验证

- Architecture tests assert the default route and absence of retired markers.
- Parser tests cover MTEXT direction-vector rotation and TEXT Middle/Aligned
  alignment semantics.
- Renderer tests cover local alignment offsets, screen-space pivot rotation and
  conservative rotated bounds.
- Production WASM/Vite builds and Playwright smoke load the command workspace as
  `/` and the diagnostic surface only by explicit query.
