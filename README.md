# Hy-CAD（2026）

本仓库当前前端路线：**React 19 + Vite + Tauri v2**。  
目标：一套前端代码覆盖 Web + Desktop。

## 1. 最简启动（推荐）

### 云 CAD（Unified）

```bash
cd /media/zyg/OpenV1/Projects/zcad
cd apps/hycad-web-ui
npm install
npm run build
cd ../..
./start-dev-server.sh 3100 127.0.0.1
```

访问：`https://127.0.0.1:3100`

### 桌面版（Tauri）

```bash
cd /media/zyg/OpenV1/Projects/zcad/apps/hycad-desktop-tauri
npm install
npm run dev
```

## 2. 环境要求

- Rust stable
- Node.js 20+
- npm
- Python 3

Linux 首次跑桌面端（Tauri）如果缺依赖：

```bash
bash scripts/install_tauri_linux_deps.sh
```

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

## 4. 入口开关与升级约束

- 默认（不设置）: `HYCAD_FRONTEND_ENTRY=unified` -> `apps/hycad-web-ui/out`
- 显式兼容回退: `HYCAD_FRONTEND_ENTRY=legacy` -> `hycad-app-cloud`
- `hycad-ui-egui` / `hycad-app-desktop` 代码保留但已退出 workspace 主构建，不参与 Cloud/Desktop 主链路。

## 5. 相关文档

- `docs/react_tauri_wgpu_2026.md`
- `docs/unified_frontend_architecture_2026.md`
