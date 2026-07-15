# hycad-web-ui

统一前端入口（React 19 + Vite 7），供 Web 与 Tauri v2 复用。

## 架构要点

- 单一 UI 代码库：`src/*`
- 平台差异收敛到 `src/cad-runtime/*`
- 领域层拆分：`src/cad-domain/{command,selection,snap,view,capability}`
- 静态产物目录：`out/`（供 Tauri `frontendDist` 使用）
- 包管理与脚本运行：Bun 1.3.6+
- Cloud-first：新功能先进入本仓 `apps/hycad-web-ui`，再由 desktop runtime 复用
- Compat shell (`hycad-app-cloud/index.html`) 仅兼容代理，不新增业务状态机/解码逻辑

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
