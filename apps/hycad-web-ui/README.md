# hycad-web-ui

HyCAD 的统一发布入口（React 19 + Vite 7），供 Web 与 Tauri v2 复用。

## 架构要点

- 默认正式界面：`/workspace/`，源码为 `hycad-app-cloud/index.html` 与 `web/modules/*`
- 根入口 `src/main.ts` 是无 React 的轻量路由边界，不复制 CAD 命令状态机
- 精简 React 界面是 `/?surface=render-test` 渲染诊断页，React/CSS/诊断字体仅在该路由按需加载
- 两个界面共用同一个 Rust/WASM `CadRenderer` 与 `public/engine/pkg/*`
- 平台能力差异收敛到 `src/cad-runtime/*`
- 诊断/可复用领域模块位于 `src/cad-domain/*`
- 静态产物目录：`out/`（供 Tauri `frontendDist` 使用）
- 包管理与脚本运行：Bun 1.3.6+

完整边界见 `docs/adr/ADR-0008-command-workspace-cutover-202607.md`。

## 本地开发

```bash
bun install --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui dev
```

## 本地成品服务

在仓库根目录执行：

```bash
bun run --cwd apps/hycad-web-ui serve
```

该命令会先生成 `out/`，再通过 Rust `dev-server` 在
`http://127.0.0.1:3100` 提供服务。

## 自测

```bash
bun run typecheck
bun run test
bun run build
```

## E2E / Visual

```bash
bun run test:e2e
bun run test:visual
```

如首次运行 Playwright，先安装浏览器：

```bash
bunx playwright install chromium
```
