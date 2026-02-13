# hycad-web-ui

统一前端入口（Web + Tauri 复用）。

## 目标

- 单一 UI 代码库（TypeScript + React）
- 通过 `CadRuntime` 适配 Web/Tauri 平台差异
- 与 `hycad-app-cloud` WASM API 保持契约稳定

## 快速开始

```bash
cd apps/hycad-web-ui
npm install
npm run dev
```

## 校验

```bash
npm run typecheck
npm run test
```

`src/cad-runtime/index.test.ts` 用于验证 Web/Tauri 运行时适配路由。
