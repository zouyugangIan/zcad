# Share HyCAD for remote testing
cloudflared tunnel --protocol http2 --url http://127.0.0.1:3100# Hy-CAD

以下命令均在仓库根目录执行。

本机开发和测试默认使用 Cranelift；浏览器 WASM 构建使用 LLVM。

## 编译云 CAD

```bash
cargo build -p hycad-app-cloud
wasm-pack build hycad-app-cloud --target web --out-dir pkg
```

第一条使用 Cranelift 快速编译 Rust 包；第二条由 Cargo/LLVM 生成浏览器 WASM。

## 启动 Web 版

```bash
bun install --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui dev
```

启动时会自动重新编译云 CAD，无需提前执行上面的编译命令。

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
