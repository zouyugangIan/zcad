# Hy-CAD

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
bun run --cwd apps/hycad-web-ui build
cargo run -p dev-server -- --serve-dir apps/hycad-web-ui/out --host 127.0.0.1 --port 3100
```

访问 `http://127.0.0.1:3100`。
