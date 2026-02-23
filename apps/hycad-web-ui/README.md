# hycad-web-ui

统一前端入口（React 19 + Vite 7），供 Web 与 Tauri v2 复用。

## 架构要点

- 单一 UI 代码库：`src/*`
- 平台差异收敛到 `src/cad-runtime/*`
- 领域层拆分：`src/cad-domain/{command,selection,snap,view,capability}`
- 静态产物目录：`out/`（供 Tauri `frontendDist` 使用）
- Playwright 启动器：`scripts/run-playwright.cjs`（兼容 Bun `node` shim）
- Cloud-first：新功能先进入本仓 `apps/hycad-web-ui`，再由 desktop runtime 复用
- Compat shell (`hycad-app-cloud/index.html`) 仅兼容代理，不新增业务状态机/解码逻辑

## 本地开发

```bash
cd apps/hycad-web-ui
npm install
npm run dev
```

## 自测

```bash
npm run typecheck
npm run test
npm run build
```

## E2E / Visual

```bash
npm run test:e2e
npm run test:visual
```

如首次运行 Playwright，先安装浏览器：

```bash
node ./node_modules/playwright/cli.js install chromium
```
