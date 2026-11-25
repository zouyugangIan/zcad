# Hy-CAD

Rust/WASM/WGPU CAD 工作区，使用 Vite 分发 Web 界面，Tauri 提供桌面壳。
命令和文档统一由 `hycad-runtime` 中固定版本的 CADCraft 核心执行；旧命令、控制器和文档链路已退役。
开发约束和排障见[当前架构](docs/ARCHITECTURE.md)。CADCraft 对比、改进优先级和 GPUI 桌面路线见[升级计划](docs/UPGRADE.md)。

正式工作区可从本机打开 DWG 和 DXF。DWG 用本地 Worker 解码，打开报告列出已识别的兼容性问题，编辑后可保存为 DXF 副本。见[版本与验收](docs/benchmarks/dwg-open-2026-11.md)。

除单独说明外，命令均在仓库根目录执行。

## 在本机打开 HyCAD

准备 Bun 1.3.6 或更高版本，以及通过 `rust-toolchain.toml` 安装的 Rust nightly。
项目脚本使用固定版本的 `wasm-pack`。首次安装用下面的命令。

```bash
cargo install wasm-pack --locked --version 0.15.0
```

### 浏览器开发版

```bash
bash scripts/dev-web.sh
```

脚本会安装缺失的前端依赖，构建主引擎和 DWG 解码器。保留终端，等 Vite 打印
`Local` 地址，再打开 [127.0.0.1:3000](http://127.0.0.1:3000/)。
仓库根目录没有 `package.json`。如果已进入 `apps/hycad-web-ui`，可用下面两条命令。

```bash
bun ci
bun run dev
```

### 桌面开发版

Linux 首次使用可运行 `bash scripts/install_tauri_linux_deps.sh` 安装 GTK 和 WebKitGTK。
桌面启动会自动启动 3000 端口的 Vite，所以先结束单独运行的 Web 开发命令。

```bash
bun ci --cwd apps/hycad-web-ui
bun ci --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

终端显示 `Running … hycad-desktop-tauri` 后会打开桌面窗口。桌面 Rust 构建使用 LLVM，
以兼容 Tauri 插件用到的 SIMD 指令。见[桌面构建说明](apps/hycad-desktop-tauri/README.md)。

### 本地静态版与临时分享

```bash
bun ci --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui serve
```

`serve` 构建 WASM 与本地静态产物 `apps/hycad-web-ui/out-local`，然后启动 Rust 服务。
等终端显示 `Server listening on http://127.0.0.1:3100`，再打开
[127.0.0.1:3100](http://127.0.0.1:3100/)。构建过程中提前访问会收到
`ERR_CONNECTION_REFUSED`。已有本地静态产物时，运行
`bun run --cwd apps/hycad-web-ui serve:prepared` 可直接启动服务。

临时分享需要安装 `cloudflared`。先确认 3100 已能本地访问，再保持本地服务运行，
在另一个终端启动 Quick Tunnel。访问命令输出的 `trycloudflare.com` 地址。
[Cloudflare Quick Tunnels](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)

```bash
cloudflared tunnel --url http://127.0.0.1:3100
```

## 打包并部署到 Cloudflare

正式部署需要 Node.js 22.12 或更高版本。先构建并检查 Wrangler 发布包。
Binaryen 优化 WASM 可能需要几分钟，终端会显示正在优化的模块。

```bash
./scripts/deploy-cloudflare.sh --dry-run
```

本地检查通过后，登录 Wrangler，确认账号，再上传同一份已校验的产物。

```bash
./scripts/wrangler.sh login
./scripts/wrangler.sh whoami
./scripts/deploy-cloudflare.sh --skip-build
```

`Cloudflare package:` 表示本地打包完成。正式部署成功后会显示线上地址和
`Current Version ID:`。产物与 SHA256 位于 `artifacts/release/`。
账号配置、8787 本地预览与验证见 [Cloudflare 部署说明](deploy/cloudflare/README.md)。

## 打包并部署到 homelab

正式 Linux 包强制使用 LLVM、fat LTO 和 LLD，默认生成无 glibc 依赖的静态
musl 包，并包含 Web 静态资源、服务端
二进制、systemd 单元及校验文件：

```bash
./scripts/package-homelab.sh
HYCAD_SSH_PORT=22 ./scripts/deploy-homelab.sh user@192.168.1.10
```

完整的首次安装、反向代理、升级和回滚说明见
[`deploy/homelab/README.md`](deploy/homelab/README.md)。
