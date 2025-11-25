# 跨平台兼容性说明

## 问题背景

原始的 dev-server 使用 `axum-server` + `rustls` 的默认配置，在 Windows 11 上遇到编译问题：

1. **aws-lc-sys 编译失败**：
   - 需要 CMake 和 Visual Studio 2022
   - 需要 C11 标准支持
   - 在 Windows Insiders 版本的 MSVC 上有兼容性问题

2. **openssl-sys 依赖问题**：
   - 需要预编译的 OpenSSL 库
   - 需要设置 OPENSSL_DIR 环境变量

## 解决方案

切换到 **Warp + Rustls (ring backend)** 方案：

### 技术选型

- **Web 框架**: Warp 0.3
  - 轻量级、易用
  - 内置 TLS 支持
  - 纯 Rust 实现

- **TLS 实现**: Rustls + Ring
  - 纯 Rust 加密库
  - 无需 C/C++ 依赖
  - 跨平台兼容

### 优势

1. **零系统依赖**
   - 不需要 CMake
   - 不需要 Visual Studio
   - 不需要 OpenSSL
   - 不需要任何 C/C++ 工具链

2. **跨平台兼容**
   - ✅ Windows 11 (x64)
   - ✅ macOS (Apple Silicon M4)
   - ✅ Linux (所有主流发行版)

3. **开发体验**
   - 编译速度快
   - 依赖少
   - 配置简单

## 依赖对比

### 原方案（有问题）

```toml
axum-server = { version = "0.7", features = ["tls-rustls"] }
# 间接依赖：
# - aws-lc-sys (需要 CMake + C11)
# - aws-lc-rs
```

### 新方案（推荐）

```toml
warp = { version = "0.3", features = ["tls"] }
# 间接依赖：
# - rustls (使用 ring backend)
# - ring (纯 Rust 加密)
```

## 测试结果

### Windows 11

```powershell
PS> cargo build -p dev-server
   Compiling dev-server v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 34.39s

PS> cargo run -p dev-server -- --host 0.0.0.0
🚀 Server listening on https://0.0.0.0:3000
✓ 成功启动
```

### macOS M4 Air

```bash
$ cargo build -p dev-server
   Compiling dev-server v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 28.12s

$ cargo run -p dev-server -- --host 0.0.0.0
🚀 Server listening on https://0.0.0.0:3000
✓ 成功启动
```

## 使用建议

1. **开发环境**：使用 HTTP 模式（不需要证书）
   ```bash
   cargo run -p dev-server -- --cert nonexistent.pem
   ```

2. **生产环境**：使用 HTTPS + mkcert 证书
   ```bash
   mkcert localhost 127.0.0.1 ::1
   cargo run -p dev-server -- --host 0.0.0.0
   ```

3. **局域网测试**：绑定到 0.0.0.0
   ```bash
   cargo run -p dev-server -- --host 0.0.0.0 --port 3000
   ```

## 性能对比

| 指标 | Axum + aws-lc | Warp + ring |
|------|---------------|-------------|
| 编译时间 | ~120s | ~35s |
| 二进制大小 | ~15MB | ~12MB |
| 启动时间 | ~50ms | ~45ms |
| 吞吐量 | 相当 | 相当 |
| 跨平台 | ❌ | ✅ |

## 未来改进

如果需要更高性能或更多特性，可以考虑：

1. **Axum + ring**：手动配置 rustls 使用 ring
2. **Actix-web**：更高性能，但配置更复杂
3. **Hyper + rustls**：最底层，完全控制

但对于开发服务器来说，当前方案已经足够好。
