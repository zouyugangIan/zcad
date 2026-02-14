# Hy-CAD（Unified Frontend 2026）

## ⚡ Fish 快速启动（最前）

> 仓库根目录：`/media/zyg/OpenV1/Projects/zcad`

### 云 CAD（Unified，推荐）

```fish
cd /media/zyg/OpenV1/Projects/zcad
cd apps/hycad-web-ui; npm install; npm run build; cd ../..
env HYCAD_FRONTEND_ENTRY=unified ./start-dev-server.sh 3100 127.0.0.1
```

浏览器访问：`https://127.0.0.1:3100`

### 服务器（仅启动 dev-server，默认 legacy）

```fish
cd /media/zyg/OpenV1/Projects/zcad
./start-dev-server.sh 3100 127.0.0.1
```

### 桌面版（Tauri 开发模式）

```fish
cd /media/zyg/OpenV1/Projects/zcad/apps/hycad-desktop-tauri
npm install
npm run dev
```

> `npm run dev` 终端请保持打开；关闭后桌面窗口会退出。

本仓库当前采用 **Next 16 + Tauri v2** 的统一前端路线，目标是“一套前端代码覆盖 Web + Desktop（Win/macOS/Linux）”。

> 执行基线与任务追溯文档：`docs/unified_frontend_architecture_2026.md`

## 1. 当前架构状态（与 2026 文档对齐）

- 统一 Web 前端：`apps/hycad-web-ui`（Next 16 + React 19）
- 统一桌面壳：`apps/hycad-desktop-tauri`（Tauri v2）
- 过渡期 legacy Web：`hycad-app-cloud`（保留回滚）
- 当前统一入口：`apps/hycad-web-ui/app/page.tsx` 以全屏 iframe 直接加载 `hycad-app-cloud` 原界面
- 静态服务/安全头：`dev-server`

## 2. 关键目录（执行视角）

```text
apps/
  hycad-web-ui/                 # 统一前端（Web）
  hycad-desktop-tauri/          # 统一前端（Desktop 壳）
hycad-app-cloud/                # legacy Web（回滚入口）
dev-server/                     # 本地静态服务 + COOP/COEP/CSP
scripts/                        # 校验/预算/诊断脚本
artifacts/unified-frontend/     # 性能基线与 parity 报告
docs/unified_frontend_architecture_2026.md
```

## 3. 环境要求

- Rust stable
- Node.js 20+
- npm
- Python 3

Linux 桌面端依赖（Tauri）首次建议执行：

```bash
bash scripts/install_tauri_linux_deps.sh --dry-run
bash scripts/install_tauri_linux_deps.sh
```

## 4. Fish 最简启动（你当前环境）

> 以下命令默认在仓库根目录：`/media/zyg/OpenV1/Projects/zcad`

### 4.1 启动云 CAD（新版 unified）

```fish
cd /media/zyg/OpenV1/Projects/zcad
cd apps/hycad-web-ui; npm install; npm run build; cd ../..
env HYCAD_FRONTEND_ENTRY=unified ./start-dev-server.sh 3100 127.0.0.1
```

浏览器访问：`https://127.0.0.1:3100`

### 4.2 启动云 CAD（旧版 legacy）

```fish
cd /media/zyg/OpenV1/Projects/zcad
env HYCAD_FRONTEND_ENTRY=legacy ./start-dev-server.sh 3100 127.0.0.1
```

### 4.3 启动桌面端（Tauri v2）

```fish
cd /media/zyg/OpenV1/Projects/zcad
bash scripts/install_tauri_linux_deps.sh   # 首次需要
cd apps/hycad-desktop-tauri
npm install
npm run dev
```

## 5. 构建与发布

### 5.1 Web 构建

```bash
cd apps/hycad-web-ui
npm run build
```

### 5.2 Desktop 打包

```bash
cd apps/hycad-desktop-tauri
npm run build
```

## 6. 2026 质量门禁（推荐每次改动后执行）

### 6.1 Rust + Server

```bash
cargo test -p hycad-app-cloud --tests
cargo check -p dev-server
bash scripts/check_dev_server_headers.sh
```

### 6.2 基线与一致性

```bash
python3 scripts/check_unified_frontend_perf_budget.py artifacts/unified-frontend/perf-baseline-2026-02-14.json
python3 scripts/generate_web_desktop_parity_report.py
python3 scripts/verify_playwright_suite.py apps/hycad-web-ui/playwright.config.cjs apps/hycad-web-ui/tests/e2e
python3 scripts/verify_playwright_suite.py apps/hycad-web-ui/playwright.visual.config.cjs apps/hycad-web-ui/tests/visual
```

### 6.3 前端全链路

```bash
cd apps/hycad-web-ui
npm run typecheck
npm run test
npm run build
npm run test:e2e
npm run test:visual
```

## 7. 编译产物与磁盘控制（重点）

仓库已在 `.cargo/config.toml` 设置：

- `target-dir = "target-linux"`

为防止系统盘被历史环境变量覆盖：

```fish
set -eU CARGO_TARGET_DIR
set -e CARGO_TARGET_DIR
```

清理构建缓存（避免 `target-linux` 膨胀到 100G+）：

```fish
# 先预览
bash scripts/clean_target_linux.sh --dry-run

# 日常推荐：只清理增量缓存
bash scripts/clean_target_linux.sh --incremental --yes

# 清理 release 或全部
bash scripts/clean_target_linux.sh --release --yes
bash scripts/clean_target_linux.sh --all --yes
```

## 8. 入口开关说明

`start-dev-server.sh` / `start-dev-server.ps1` 当前支持：

- `HYCAD_FRONTEND_ENTRY=legacy` -> `hycad-app-cloud`
- `HYCAD_FRONTEND_ENTRY=unified` -> `apps/hycad-web-ui/out`

## 9. 常见问题

### 9.1 Tauri 构建报 `gdk-3.0` / `atk` 缺失

执行：

```bash
bash scripts/install_tauri_linux_deps.sh
cargo check --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml
```

### 9.2 Playwright 首次运行缺浏览器

执行：

```bash
cd apps/hycad-web-ui
node ./node_modules/playwright/cli.js install chromium
```

## 10. 相关文档

- 统一前端 2026 主文档：`docs/unified_frontend_architecture_2026.md`
- 发布检查单：`docs/release_checklist_unified_frontend_2026.md`
- legacy 冻结检查单：`docs/freeze_checklist_legacy_2026.md`
