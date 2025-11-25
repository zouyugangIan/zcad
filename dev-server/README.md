# HyCAD HTTPS Development Server

基于 Rust 和 Warp 的轻量级跨平台 HTTPS 开发服务器，用于调试和启动 HyCAD Cloud 应用。

## 特性

- ✅ 完整的 HTTPS/TLS 支持（使用 rustls + ring，跨平台兼容）
- ✅ 自动降级到 HTTP（当证书不存在时）
- ✅ 命令行参数和环境变量配置
- ✅ 结构化日志记录
- ✅ SPA 路由支持（自动回退到 index.html）
- ✅ Windows 11 和 macOS (M4 Air) 完全兼容
- ✅ 无需额外的系统依赖（纯 Rust 实现）

## 快速开始

### 1. 生成 TLS 证书

使用 mkcert（推荐）：

```bash
# 安装 mkcert
# Windows: choco install mkcert
# macOS: brew install mkcert
# Linux: 参考 https://github.com/FiloSottile/mkcert

# 安装本地 CA
mkcert -install

# 在项目根目录生成证书
mkcert localhost 127.0.0.1 ::1
```

或使用 OpenSSL：

```bash
openssl req -x509 -newkey rsa:4096 -nodes \
  -keyout localhost+2-key.pem -out localhost+2.pem \
  -days 365 -subj '/CN=localhost'
```

### 2. 启动服务器

```bash
# 从项目根目录
cargo run --bin dev-server
cargo run -p dev-server -- --host 0.0.0.0
# 或从 dev-server 目录
cd dev-server
cargo run
```

服务器将在 `https://127.0.0.1:3000` 启动。

## 配置选项

### 命令行参数

```bash
cargo run --bin dev-server -- [OPTIONS]

选项：
  -s, --serve-dir <SERVE_DIR>  要服务的静态文件目录 [默认: hycad-app-cloud]
  -p, --port <PORT>            监听端口 [默认: 3000]
      --host <HOST>            绑定的主机地址 [默认: 127.0.0.1]
      --cert <CERT>            TLS 证书文件路径 [默认: localhost+2.pem]
      --key <KEY>              TLS 私钥文件路径 [默认: localhost+2-key.pem]
  -h, --help                   打印帮助信息
  -V, --version                打印版本信息
```

### 环境变量

```bash
# 设置端口
PORT=8443 cargo run --bin dev-server

# 设置服务目录
SERVE_DIR=hycad-app-cloud cargo run --bin dev-server

# 设置主机
HOST=0.0.0.0 cargo run --bin dev-server

# 设置证书路径
TLS_CERT=my-cert.pem TLS_KEY=my-key.pem cargo run --bin dev-server
```

### 日志级别

```bash
# 启用详细日志
RUST_LOG=debug cargo run --bin dev-server

# 只显示错误
RUST_LOG=error cargo run --bin dev-server

# 自定义日志过滤
RUST_LOG=dev_server=info,tower_http=debug cargo run --bin dev-server
```

## 使用示例

### 基本使用

```bash
cargo run --bin dev-server
```

### 自定义端口和目录

```bash
cargo run --bin dev-server -- --port 8443 --serve-dir hycad-app-cloud
```

### 网络访问（局域网）

```bash
# Windows
cargo run -p dev-server -- --host 0.0.0.0 --port 8443

# macOS/Linux
cargo run -p dev-server -- --host 0.0.0.0 --port 8443
```

然后在其他设备上访问 `https://你的IP:8443`

### 测试服务器

```bash
# Windows (PowerShell)
.\dev-server\test-server.ps1

# macOS/Linux
chmod +x dev-server/test-server.sh
./dev-server/test-server.sh
```

### 使用自定义证书

```bash
cargo run --bin dev-server -- --cert my-cert.pem --key my-key.pem
```

## 故障排除

### 证书文件未找到

如果看到证书文件未找到的错误，服务器会自动降级到 HTTP 模式：

```
⚠️  TLS certificates not found, starting HTTP server
🚀 Server listening on http://0.0.0.0:3000
```

生成证书后重新启动即可使用 HTTPS。

### 端口已被占用

使用 `--port` 参数指定不同的端口：

```bash
cargo run -p dev-server -- --port 8443
```

### 浏览器显示证书警告

这是正常的，因为使用的是自签名证书。点击"高级" → "继续访问"即可。

如果使用 mkcert 生成的证书，浏览器不会显示警告。

### Windows 特定问题

如果遇到编译错误，确保：
- 使用最新的 Rust 工具链：`rustup update`
- 清理构建缓存：`cargo clean`
- 本项目使用纯 Rust 实现，不需要 Visual Studio 或其他 C/C++ 工具链

### macOS 特定问题

在 M4 Air 或其他 Apple Silicon 设备上：
- 确保使用 ARM64 版本的 Rust：`rustup show`
- 如果需要交叉编译，使用：`cargo build --target aarch64-apple-darwin`

### 防火墙问题

如果无法从其他设备访问服务器：

**Windows:**
```powershell
# 允许端口 3000
New-NetFirewallRule -DisplayName "HyCAD Dev Server" -Direction Inbound -LocalPort 3000 -Protocol TCP -Action Allow
```

**macOS:**
```bash
# macOS 通常不需要额外配置，但可以检查防火墙设置
sudo /usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate
```

## 开发

### 构建

```bash
cargo build --bin dev-server
```

### 发布构建

```bash
cargo build --bin dev-server --release
```

可执行文件位于 `target/release/dev-server`

## 技术栈

- **Warp** - 轻量级 Web 框架
- **Tokio** - 异步运行时
- **Rustls + Ring** - 纯 Rust TLS 实现（跨平台兼容）
- **Clap** - 命令行参数解析
- **Tracing** - 结构化日志

## 跨平台兼容性

此服务器使用纯 Rust 实现，无需任何外部系统依赖：

- ✅ **Windows 11**: 完全支持，无需 Visual Studio 或 OpenSSL
- ✅ **macOS (M4 Air)**: 原生支持 Apple Silicon
- ✅ **Linux**: 所有主流发行版

使用 `rustls` + `ring` 加密后端，避免了：
- Windows 上的 `aws-lc-sys` 编译问题（需要 CMake 和 C11 编译器）
- Windows 上的 `openssl-sys` 依赖问题（需要预编译的 OpenSSL）
- macOS 上的交叉编译问题
