# Hy-CAD（2026）

本仓库当前前端路线：**React 19 + Vite + Tauri v2**。  
目标：一套前端代码覆盖 Web + Desktop。

## 1. 环境要求

- Rust stable
- Node.js 20.19+（Vite 7 的最低受支持版本）
- npm
- Python 3
- wasm-pack 0.15.0（需要重编 `hycad-app-cloud` 时，与 CI 锁定版本一致）

Linux 首次跑桌面端（Tauri）如果缺依赖：

```fish
cd /run/media/zyg/OpenV/Projects/zcad; and bash scripts/install_tauri_linux_deps.sh
```

## 2. 启动命令（fish）

### 云 CAD 编译

```fish
cd apps/hycad-web-ui; and npm ci; and npm run build
```

`dev`、`build`、`test:e2e` 和 `test:visual` 都会先从当前源码生成 WASM；
`sync:cloud-shell` 不会回退到仓库中的旧版根目录 WASM。如果已经显式运行过
`prepare:cloud-shell`，内部的 `*:prepared` 脚本可用于避免同一次流水线重复编译。

```fish
cd apps/hycad-web-ui; and npm ci; and npm run dev
```

### 云 CAD 服务器启动

```fish
cd /run/media/zyg/OpenV/Projects/zcad; and cargo run -p dev-server -- --serve-dir apps/hycad-web-ui/out --host 127.0.0.1 --port 3100
```

访问地址：`https://127.0.0.1:3100`

### 桌面版本启动

```fish
cd /run/media/zyg/OpenV/Projects/zcad/apps/hycad-desktop-tauri; and npm install; and npm run dev
```

`tauri dev` 会自动拉起 `apps/hycad-web-ui` 的开发服务器。

## 3. 常用命令

### 前端检查

```bash
cd apps/hycad-web-ui
npm run typecheck
npm test
npm run build
```

### Rust 检查

```bash
cargo test --workspace
```

## 4. 主链路说明

- Cloud 静态产物目录：`apps/hycad-web-ui/out`
- Compat shell 保留目录：`hycad-app-cloud`
- `hycad-ui-egui` / `hycad-app-desktop` 代码保留但已退出 workspace 主构建，不参与 Cloud/Desktop 主链路。

## 5. 相关文档

- `docs/react_tauri_wgpu_2026.md`
- `docs/unified_frontend_architecture_2026.md`
