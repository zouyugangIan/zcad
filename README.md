# Hy-CAD

Rust/WASM/WGPU CAD 工作区，使用 Vite 分发 Web 界面，Tauri 提供桌面壳。
命令和文档统一由 `hycad-runtime` 中固定版本的 CADCraft 核心执行；旧命令、控制器和文档链路已退役。
开发约束和排障见[当前架构](docs/ARCHITECTURE.md)。CADCraft 对比、改进优先级和 GPUI 桌面路线见[升级计划](docs/UPGRADE.md)。

正式工作区可从本机打开 DWG 和 DXF。DWG 用本地 Worker 解码，打开报告列出已识别的兼容性问题，编辑后可保存为 DXF 副本。见[版本与验收](docs/benchmarks/dwg-open-2026-11.md)。

除单独说明外，命令均在仓库根目录执行。

本机开发和测试默认使用 Cranelift；浏览器 WASM 构建使用 LLVM。

## 编译云 CAD

```bash
cargo build -p hycad-app-cloud
wasm-pack build hycad-app-cloud --target web --out-dir pkg
```

第一条使用 Cranelift 快速编译 Rust 包；第二条由 Cargo/LLVM 生成浏览器 WASM。

## 启动 Web 版

```bash
bash scripts/dev-web.sh
```

脚本自动定位前端目录、补装缺失依赖并重新编译云 CAD。启动后访问
`http://127.0.0.1:3000`。

如果终端已经在 `apps/hycad-web-ui`，直接执行：

```bash
bun install
bun run dev
```

此时不要再加 `--cwd apps/hycad-web-ui`，该相对路径只适用于仓库根目录。

## 启动桌面版

```bash
bun install --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

## 启动本地成品服务

```bash
bun install --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui serve
```

`serve` 会先生成 `apps/hycad-web-ui/out`，再启动 Rust 静态服务器。访问
`http://127.0.0.1:3100`。

需要临时分享给远端测试时，在服务启动后执行：

```bash
cloudflared tunnel --protocol http2 --url http://127.0.0.1:3100
```

## 打包并部署到 Cloudflare

浏览器版采用 LLVM 最高优化等级、fat LTO 和单代码生成单元构建，部署为
Cloudflare 静态资源，CAD 引擎在浏览器运行。下面的命令可从仓库内的任意目录整段执行。

```sh
cd "$(git rev-parse --show-toplevel)" &&
  ./scripts/package-cloudflare.sh &&
  bun run --cwd apps/hycad-web-ui wrangler login &&
  ./scripts/deploy-cloudflare.sh --skip-build
```

`Cloudflare package:` 表示本地打包完成。Wrangler 部署成功后会显示线上地址和 `Current Version ID:`。

产物与 SHA256 位于 `artifacts/release/hycad-cloudflare.tar.gz` 及其 `.sha256`
文件。账号配置、缓存与验证说明见 [Cloudflare 部署说明](deploy/cloudflare/README.md)。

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
