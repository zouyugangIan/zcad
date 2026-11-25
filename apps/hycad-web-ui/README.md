# hycad-web-ui

HyCAD 的统一发布入口（React 19 + Vite 7），供 Web 与 Tauri v2 复用。

## 架构要点

- 默认正式界面：`/workspace/`，源码为 `hycad-app-cloud/index.html` 与 `web/modules/*`
- 根入口 `src/main.ts` 是无 React 的轻量路由边界，不复制 CAD 命令状态机
- 精简 React 界面是 `/?surface=render-test` 渲染诊断页，React/CSS/诊断字体仅在该路由按需加载
- 两个界面共用同一个 Rust/WASM `CadRenderer` 与 `public/engine/pkg/*`
- 平台能力差异收敛到 `src/cad-runtime/*`
- 诊断/可复用领域模块位于 `src/cad-domain/*`
- 发布产物位于 `out/`，供 Tauri 和 Cloudflare 使用。本地静态版位于 `out-local/`。
- 包管理与脚本运行：Bun 1.3.6+

完整边界见[当前架构](../../docs/ARCHITECTURE.md)。

## 本地开发

以下命令在本目录 `apps/hycad-web-ui` 执行：

```bash
bun ci
bun run dev
```

脚本会构建当前 WASM 并同步工作区资源。等 Vite 打印 `Local` 地址后访问
[127.0.0.1:3000](http://127.0.0.1:3000/)。

也可在仓库根目录执行 `bash scripts/dev-web.sh`；启动脚本按自身位置定位项目。

## 本地成品服务

在本目录执行：

```bash
bun run serve
```

该命令生成 `out-local/`，并使用 LLVM 构建 Rust 静态服务器。等终端显示
`Server listening on http://127.0.0.1:3100` 后，打开
[127.0.0.1:3100](http://127.0.0.1:3100/)。已有 `out-local/` 时，执行
`bun run serve:prepared` 可直接启动服务器。

`bun run build` 会额外执行发布用的 Binaryen 优化，并将静态产物写入 `out/`。
正式部署步骤见 [Cloudflare 部署说明](../../deploy/cloudflare/README.md)。

## 自测

```bash
bun run typecheck
bun run test
bun run build
```

## E2E / Visual

两套 Playwright 回归默认无头运行，各使用一个 worker。已有当前 WASM 构建时，可用 `test:e2e:prepared` 和 `test:visual:prepared` 复用产物。

```bash
bun run test:e2e
bun run test:visual
```

Linux 会自动使用已安装的 Chrome 或 Edge。也可通过 `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` 指定浏览器，或安装 Playwright Chromium。

```bash
bunx playwright install chromium
```
