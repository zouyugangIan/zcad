# HyCAD

[English](README.md) · **简体中文**

HyCAD 是一款可在浏览器和桌面运行的二维 CAD 编辑器。你可以打开本机的 DXF 和 DWG
图纸，通过功能区或命令行编辑图形，再将结果保存为 DXF。两个版本共用编译为
WebAssembly 的 Rust 引擎，使用 wgpu 渲染。桌面版通过 Tauri v2 加载同一套 Web 工作区。

## 快速开始

安装 Bun 1.3.6 或更高版本以及 rustup。仓库的
[`rust-toolchain.toml`](rust-toolchain.toml) 指定了 Rust stable 和
`wasm32-unknown-unknown` 编译目标。以下命令均在仓库根目录执行。

首次使用时安装指定版本的 `wasm-pack`，然后启动 Web 开发版。

```bash
cargo install wasm-pack --locked --version 0.15.0
bash scripts/dev-web.sh
```

脚本会安装缺失的前端依赖，构建主引擎和 DWG 解码器。保持终端运行，等 Vite 打印
`Local` 地址后，打开 [http://127.0.0.1:3000](http://127.0.0.1:3000/)。

### 打开第一张图纸

按 **Ctrl+O**（macOS 上按 **⌘O**）选择文件，也可以将文件拖入浏览器。
试着打开仓库根目录的 [test_colors.dxf](test_colors.dxf)，画布上应显示不同颜色图层上的
六条水平线和两个圆。

| 格式 | 输入大小上限 | 打开与保存 |
| --- | ---: | --- |
| DXF | 256 MiB | 可以打开、编辑、保存和重新打开图纸。 |
| [DWG 示例](hycad-dwg/tests/fixtures/dimassoc-perpendicular.dwg) | 64 MiB | 后台 Worker 在本机解码。打开后可查看兼容性报告，编辑结果可另存为 DXF 副本。 |

**目前不支持写回 DWG。** 已验证的版本、转换限制和性能数据见
[DWG 兼容性与验收记录](docs/benchmarks/dwg-open-2026-11.md)。

## 其他运行方式

### 桌面开发版

先停止占用 3000 端口的开发服务。Tauri 会自行启动 Vite，Rust 编译完成后打开桌面窗口。
Linux 首次使用可运行 `bash scripts/install_tauri_linux_deps.sh` 安装 GTK 和 WebKitGTK。
各平台依赖和打包方法见[桌面构建说明](apps/hycad-desktop-tauri/README.md)。

```bash
bun ci --cwd apps/hycad-web-ui
bun ci --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

### 本地静态服务

```bash
bun ci --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui serve
```

等终端显示 `Server listening` 后，打开 [http://127.0.0.1:3100](http://127.0.0.1:3100/)。
如果已有 `apps/hycad-web-ui/out-local/` 构建产物，可运行
`bun run --cwd apps/hycad-web-ui serve:prepared` 直接启动服务。

如需临时分享，安装 `cloudflared`，保持本地服务运行，在另一个终端执行以下命令。
[Quick Tunnel](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)
会输出一个可公开访问的 `trycloudflare.com` 地址。

```bash
cloudflared tunnel --url http://127.0.0.1:3100
```

## 部署

两种打包方式都会将发布包和 SHA-256 校验文件写入 `artifacts/release/`。

### Cloudflare Workers 静态资源

每次推送到 `main` 都会触发 Cloudflare Workers Builds。发布成功后可打开
[HyCAD 测试站](https://hycad.q276238590.workers.dev/) 并通过
[线上版本](https://hycad.q276238590.workers.dev/version.json) 核对提交号。

如需手动发布，先用 Node.js 22.12 或更高版本在本地构建并检查发布包。

```bash
./scripts/deploy-cloudflare.sh --dry-run
```

检查通过后，登录 Wrangler，核对账号，再发布同一份产物。
本地预览和上线验证见 [Cloudflare 部署说明](deploy/cloudflare/README.md)。

```bash
./scripts/wrangler.sh login
./scripts/wrangler.sh whoami
./scripts/deploy-cloudflare.sh --skip-build
```

### 自托管 Linux 服务器

默认发布包包含静态链接的 x86-64 musl 服务端、Web 静态资源和 systemd 单元。
按照 [homelab 部署说明](deploy/homelab/README.md) 准备主机，将示例中的
`user@192.168.1.10` 换成实际的 SSH 用户名和主机地址。

```bash
./scripts/package-homelab.sh
HYCAD_SSH_PORT=22 ./scripts/deploy-homelab.sh user@192.168.1.10
```

## 开发文档

| 文档 | 内容 |
| --- | --- |
| [Web 开发](apps/hycad-web-ui/README.md) | Vite、构建产物、单元测试和浏览器测试 |
| [当前架构](docs/ARCHITECTURE.md) | `hycad-runtime` 如何通过固定版本的 CADCraft 核心管理图纸、命令和撤销历史 |
| [升级计划](docs/UPGRADE.md) | 编辑功能优先级、CADCraft 对比和 GPUI 桌面端规划 |
| [许可证说明](LICENSING.md) | 项目许可、商业模块、字体和第三方代码 |
