# Hy-CAD System

一个基于 Rust 的混合架构 CAD 解决方案，提供云端和桌面端 CAD 功能。

## 项目简介

Hy-CAD 是一个模块化的 CAD 系统，采用 Rust Cargo 工作空间架构，具有以下特点：

- 🌐 **云端优先**：支持在浏览器中查看和编辑大型 DXF 文件
- 🖥️ **桌面支持**：提供原生桌面应用程序
- ⚡ **高性能渲染**：基于 WGPU 的 GPU 加速渲染引擎
- 📐 **DXF 解析**：支持大型 DXF 文件的流式解析
- 🔌 **插件系统**：模块化架构，支持参数化建筑设计等扩展功能
- 🎨 **基础编辑**：提供绘制、选择、移动、删除等基本 CAD 操作

## 项目结构

```
zcad/
├── hycad-core-types/      # 核心类型定义
├── hycad-core/            # 渲染引擎核心
├── hycad-parser/          # DXF 文件解析器
├── hycad-commands/        # 命令系统
├── hycad-ui-egui/         # egui 用户界面
├── hycad-plugin-api/      # 插件 API
├── hycad-plugin-designer/ # 参数化设计插件
├── hycad-app-cloud/       # 云端 Web 应用
└── hycad-app-desktop/     # 桌面应用
```

## 环境要求

- Rust 1.70 或更高版本
- Node.js 和 npm（用于云端应用）
- wasm-pack（用于构建 WebAssembly）

### 安装 Rust

```bash
# Windows
# 访问 https://rustup.rs/ 下载安装程序

# Linux/macOS
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 安装 wasm-pack

```bash
cargo install wasm-pack
```

## 快速开始

### 1. 克隆仓库

```bash
git clone <repository-url>
cd zcad
```

### 2. 构建项目

```bash
# 构建所有工作空间成员
cargo build --release
```

### 3. 运行桌面应用

```bash
# 运行桌面版 CAD 应用
cargo run --package hycad-app-desktop --release
```

### 4. 运行云端应用

```bash
# 构建 WebAssembly
cd hycad-app-cloud
wasm-pack build --target web --release

# 启动本地服务器（需要 HTTP 服务器）
# 使用 Python
python -m http.server 8080

# 或使用 Node.js http-server
npx http-server -p 8080

# 然后在浏览器中访问 http://localhost:8080
```

## 独立模块运行

### DXF 解析器

```bash
# 运行 DXF 解析器（独立测试）
cargo run --package hycad-parser --release -- <dxf-file-path>
```

### 渲染引擎

```bash
# 运行渲染引擎核心
cargo run --package hycad-core --release
```

### 性能测试

```bash
# 运行性能基准测试
cd hycad-core
cargo bench

# 运行性能集成测试
cargo test --test performance_integration --release

# 测试图形后端（Windows）
set RUST_LOG=info
cargo run --example test_backend --manifest-path hycad-core/Cargo.toml

# 测试不同后端
set WGPU_BACKEND=vulkan
set RUST_LOG=info
cargo run --example test_backend --manifest-path hycad-core/Cargo.toml
```

## 开发指南

### 运行测试

```bash
# 运行所有测试
cargo test

# 运行特定包的测试
cargo test --package hycad-parser
```

### 代码检查

```bash
# 运行 clippy 进行代码检查
cargo clippy --all-targets --all-features

# 格式化代码
cargo fmt --all
```

### 构建文档

```bash
# 生成并打开文档
cargo doc --open --no-deps
```

## 功能特性

### 云端应用 (hycad-app-cloud)

- ✅ 在浏览器中查看 DXF 文件
- ✅ 支持 50MB 以内的文件，3 秒内加载
- ✅ 流畅的平移和缩放操作（60 FPS）
- ✅ 图层可见性控制
- ✅ 支持 10 万个几何实体
- ✅ 渐进式加载和错误恢复
- ✅ 响应式设计，支持移动设备

### 桌面应用 (hycad-app-desktop)

- ✅ 原生桌面性能
- ✅ 完整的 CAD 编辑功能
- ✅ egui 用户界面

### 核心功能

- ✅ GPU 加速渲染（WGPU）
  - 智能后端选择（WebGPU/Vulkan/DX12/Metal）
  - 高性能模式优先
  - 自动降级支持
- ✅ 几何批处理优化
- ✅ 视锥剔除
- ✅ 空间索引（R-tree）
- ✅ 增量渲染
- ✅ 命令系统（撤销/重做）

## 开发路线图

### Phase 1: 云端 CAD 查看器 ✅
- 核心渲染引擎
- DXF 解析器
- 基础 Web 界面

### Phase 2: 编辑功能（进行中）
- 命令系统
- 基础绘图工具
- 选择和变换操作

### Phase 3: 参数化设计插件（计划中）

## 已知问题和解决方案

### ✅ 大边界图形显示问题（已修复 - 2024-11-13）

**问题**: 边界范围较大的图形（如坐标范围在几千或几万单位）打开后什么都不显示。

**解决方案**: 
- 放宽视图缩放范围限制（0.0001 - 10000.0）
- 实现动态近远平面计算
- 优化视图适配算法

详见：[docs/LARGE_BOUNDS_FIX.md](docs/LARGE_BOUNDS_FIX.md)

### 🔧 其他已知问题

- **MSAA 纹理尺寸同步**: 窗口调整大小时可能出现渲染错误（修复中）
- **渲染循环初始化**: 某些情况下需要打开开发者工具才能看到图形（调查中）
- **线段闪烁**: 缩放时线段可能出现闪烁（优化中）

详见：[docs/VIEWPORT_TROUBLESHOOTING.md](docs/VIEWPORT_TROUBLESHOOTING.md)

## 测试页面

项目提供多个测试页面用于功能验证：

- `test-large-bounds.html` - 测试大边界图形显示
- `test-simple.html` - 基础功能测试
- `debug-entities.html` - 实体渲染调试
- `debug-layers.html` - 图层管理调试
- `test-font-loading.html` - 字体加载测试

### Phase 3: 参数化设计插件（计划中）
- 插件系统架构
- 建筑参数化设计器
- 插件 API

## 技术栈

- **语言**: Rust
- **渲染**: WGPU (WebGPU/Vulkan/DX12/Metal)
- **UI**: egui
- **Web**: WebAssembly, wasm-bindgen
- **解析**: 自定义 DXF 解析器
- **数据结构**: R-tree 空间索引

### 图形后端

系统采用智能后端选择策略，确保在不同平台上获得最佳性能：

#### 桌面应用（平台自适应）

系统会根据操作系统自动选择最佳原生后端：

- **Windows**: DirectX 12 ✓ 默认
- **Linux**: Vulkan ✓ 默认
- **macOS**: Metal ✓ 默认
- **其他**: OpenGL (兼容性后备)

可通过环境变量 `WGPU_BACKEND` 手动切换：

```bash
# Windows - 使用 Vulkan 替代 DX12
set WGPU_BACKEND=vulkan
cargo run --package hycad-core

# Linux - 使用 OpenGL 替代 Vulkan
export WGPU_BACKEND=gl
cargo run --package hycad-core

# macOS - 使用 Vulkan 替代 Metal
export WGPU_BACKEND=vulkan
cargo run --package hycad-core

# 自动选择最佳后端
export WGPU_BACKEND=primary
cargo run --package hycad-core
```

#### Web 应用
- **WebGPU** (现代浏览器) - 最新 Web 图形 API，性能接近原生
- **WebGL2** (降级选项) - 广泛兼容的后备方案

**注意**: WebGPU 是浏览器 API，桌面应用直接使用原生后端（Vulkan/DX12/Metal）获得更好性能。

## 贡献

欢迎提交 Issue 和 Pull Request！

## 许可证

[待定]

## 联系方式

[待定]
