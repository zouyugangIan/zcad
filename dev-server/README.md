# HyCAD HTTPS Development Server

基于 Rust 和 Axum 的高性能 HTTPS 开发服务器，用于调试和启动 HyCAD Cloud 应用。

## 特性

- ✅ 完整的 HTTPS/TLS 支持
- ✅ 命令行参数和环境变量配置
- ✅ 结构化日志记录
- ✅ 优雅关闭（Ctrl+C）
- ✅ HTTP 请求追踪
- ✅ 自动证书检测和详细的生成指南
- ✅ SPA 路由支持（自动回退到 index.html）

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
cargo run --bin dev-server -- --host 0.0.0.0 --port 8443
```

然后在其他设备上访问 `https://你的IP:8443`

### 使用自定义证书

```bash
cargo run --bin dev-server -- --cert my-cert.pem --key my-key.pem
```

## 故障排除

### 证书文件未找到

如果看到证书文件未找到的错误，服务器会自动显示如何生成证书的说明。

### 端口已被占用

使用 `--port` 参数指定不同的端口：

```bash
cargo run --bin dev-server -- --port 8443
```

### 浏览器显示证书警告

这是正常的，因为使用的是自签名证书。点击"高级" → "继续访问"即可。

如果使用 mkcert 生成的证书，浏览器不会显示警告。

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

- **Axum** - Web 框架
- **Tokio** - 异步运行时
- **Tower-HTTP** - HTTP 中间件
- **Rustls** - TLS 实现
- **Clap** - 命令行参数解析
- **Tracing** - 结构化日志
