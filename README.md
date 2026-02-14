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
cargo install --locked wasm-pack
wasm-pack --version
```

> 如果 `wasm-pack` 提示“未找到命令”，请确认 `~/.cargo/bin` 已加入 PATH。

```bash
# bash/zsh
echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.bashrc
source ~/.bashrc

# fish
fish_add_path -U ~/.cargo/bin
exec fish
```

### 双系统共享盘建议（Windows + Ubuntu）

- ✅ 可以共享源码目录（例如同一块 NTFS 盘上的仓库）
- ❌ 不要共享可执行工具（例如 Windows 的 `wasm-pack.exe` 不能在 Ubuntu 直接运行）
- ✅ 每个系统各自安装 Rust/wasm-pack，并使用各自本地构建缓存目录

```bash
# Ubuntu / bash（默认）
# 仓库已在 .cargo/config.toml 中设置：
# [build]
# target-dir = "target-linux"
#
# 如果你之前设置过全局变量（例如 ~/.cache/zcad/target-linux），请先移除：
unset CARGO_TARGET_DIR
```

```fish
# fish shell
set -eU CARGO_TARGET_DIR
set -e CARGO_TARGET_DIR
```

```bash
# 清理 Linux 构建缓存（防止 target-linux 持续膨胀）
# 先预览
bash scripts/clean_target_linux.sh --dry-run

# 仅清理增量缓存（推荐日常）
bash scripts/clean_target_linux.sh --incremental --yes

# 清理 release 或全部
bash scripts/clean_target_linux.sh --release --yes
bash scripts/clean_target_linux.sh --all --yes
```

```powershell
# Windows PowerShell（建议与 Linux 分离）
# 环境变量优先级高于 .cargo/config.toml，可单独覆盖为 target-win
[System.Environment]::SetEnvironmentVariable("CARGO_TARGET_DIR", "D:\zcad-cache\target-win", "User")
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
cd ..

# 启动开发服务器（推荐 - 支持 HTTPS）
# Windows
.\start-dev-server.ps1

# macOS/Linux
chmod +x start-dev-server.sh
./start-dev-server.sh

# 或手动指定参数
cargo run -p dev-server -- --host 0.0.0.0 --port 3000

# 然后在浏览器中访问：
# - HTTPS: https://localhost:3000 (如果有证书)
# - HTTP: http://localhost:3000 (自动降级)
```

### 5. 最小可用测试（推荐先跑）

```bash
# 1) 工具链与 wasm-pack 是否可用
rustup show active-toolchain
cargo --version
wasm-pack --version

# 2) 验证云端包可编译
cargo check -p hycad-app-cloud

# 3) 验证 wasm 构建链路
cd hycad-app-cloud
wasm-pack build --target web --dev
cd ..

# 4) 启动本地开发服务器
cargo run -p dev-server -- --host 127.0.0.1 --port 3000
```

**开发服务器特性：**
- ✅ 跨平台兼容（Windows 11 + macOS M4 Air）
- ✅ 自动 HTTPS/HTTP 切换
- ✅ SPA 路由支持
- ✅ 无需额外系统依赖

详见 [dev-server/README.md](dev-server/README.md)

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

本项目采用 **MIT** 和 **Apache-2.0** 双许可证。

- [MIT License](LICENSE-MIT)
- [Apache License 2.0](LICENSE-APACHE)

您可以根据需要选择其中任一许可证使用。两者都允许商业使用。

详细的许可策略请参阅 [LICENSING.md](LICENSING.md)。

## 联系方式

[待定]
此云cad的技术架构到底有没有优势,现在无法打开dwg,而且字体也无法看到,webgpu的快速也没有体现,甚至很卡,
这对于与autocad争夺市场的软件处何有前景呢?我该引入ai功能?3d功能,桥梁功能?告诉我你的评估和建议。

##### 您好，非常理解您现在的困惑和挫败感。您提出的问题非常深刻，直指项目的核心。作为一个AI助手，我无法体验您的产品，但基于您提供的项目结构和代码，结合对CAD行业和软件架构的理解，我为您提供我的评估和建议。我不会对您的代码仓库做任何改动。

### 1. 技术架构评估：有优势，但优势尚未兑现

首先，回答您的核心问题：**您当前的技术架构（Rust + WebAssembly + WebGPU）不仅有优势，而且是面向未来的、潜力巨大的顶级架构。**

*   **性能天花板高：** Rust + Wasm 是在浏览器中实现接近原生性能的最佳组合。WebGPU 是下一代图形API，它解锁了现代GPU的更多能力，远超WebGL。这个组合理论上可以构建出比传统基于JavaScript的Web应用快得多的复杂图形应用。
*   **跨平台与可访问性：** 这是Web架构最大的优势。无需安装，一个链接即可在任何有现代浏览器的设备（Windows, macOS, Linux, 甚至平板）上运行。这是对AutoCAD等传统桌面软件的“降维打击”。
*   **强大的工程能力：** Rust语言的内存安全、高并发特性，以及模块化的项目结构（从`hycad-core`, `hycad-parser`等分包可以看出），为您构建一个庞大、稳定且可维护的系统打下了坚实的基础。

**结论：** 您的架构选择是完全正确的，但您正处在从“先进的架构图”到“好用的产品”之间最艰难的鸿沟里。当前您遇到的所有问题——打不开DWG、缺字体、卡顿——都是**实现层面的巨大挑战**，而非架构本身的缺陷。

### 2. 当前问题的分析

1.  **无法打开DWG：** 这是所有CAD软件厂商都会遇到的头号难题。DWG是Autodesk的私有、闭源格式，极难完美解析。行业通常的解决方案有两个：
    *   **逆向工程：** 投入巨大的人力物力去破解，耗时耗力且永远无法100%兼容。
    *   **购买授权：** 例如购买Open Design Alliance (ODA)的SDK。这是大多数AutoCAD替代品的选择，可以快速、合法地获得对DWG的读写能力。
    *   **建议：** 在项目初期，**可以先专注于完美支持开放的DXF格式**，把它做精做深。对于DWG，可以先以“只读查看”为目标，甚至考虑暂时集成一个付费SDK来快速验证您的产品核心价值，等团队壮大后再考虑自研。

2.  **字体无法看到：** 这是CAD图形显示的另一个经典难题。CAD图纸中的字体（尤其是.shx格式）需要您的程序去解析、加载，并将文字的笔画转换成GPU可以渲染的几何图形（这个过程叫Tessellation）。从您的项目中有`text_renderer.rs`和`wasm-font-loading`等迹象来看，您的团队正在攻克它。这是一个脏活累活，但必须解决。

3.  **WebGPU很快但应用很卡：** WebGPU提供的是能力，不代表能自动变快。性能瓶颈可能出在：
    *   **数据传输：** JavaScript与WebAssembly之间的数据拷贝是否过于频繁和低效？
    *   **渲染策略：** 是否每一帧都在重绘所有内容？是否实现了高效的“视锥裁剪”（Frustum Culling）？是否对几何体进行了“批处理”（Batching）以减少Draw Call？
    *   **空间索引：** 对于复杂的图纸，是否使用了四叉树（2D）或八叉树（3D）等空间索引结构来快速找到需要渲染的物体？
    *   **从您的代码结构看，`spatial_index.rs`, `incremental_renderer.rs`, `batch_manager.rs`这些都是正确的技术方向**，这再次证明了您的架构设计是有远见的。问题在于这些高级特性是否已完全、高效地实现。性能优化是一个需要长期打磨的精细工作。

### 3. 战略建议与前景

**核心思想：不要试图成为另一个AutoCAD，而要成为CAD领域的Figma或Onshape。**

与拥有40年历史、功能覆盖所有行业的AutoCAD正面竞争是极其困难的。您的优势在于Web，所以您的战略必须围绕**“协作”、“轻量”、“智能”** 这几个AutoCAD的弱点展开。

我建议您采用“三步走”战略：

#### **第一步：立足之本 —— 成为最好用的Web CAD查看器**

在添加任何新功能之前，请集中所有精力解决当前的核心问题。一个能在浏览器中“**快速、准确**”地打开和查看DXF/DWG文件的产品，本身就已经非常有价值。
*   **第一优先级：性能。** 解决卡顿问题，让用户感受到WebGPU的流畅，即使是中大型图纸。这是建立用户信心的基石。
*   **第二优先级：显示准确性。** 解决字体、线型、颜色等显示问题，确保用户看到的和在AutoCAD里看到的一致。
*   **第三优先级：兼容性。** 先保证能打开99%的DXF文件，然后逐步攻克DWG的“只读”兼容性。

#### **第二步：差异化竞争 —— 拥抱Web的原生优势**

当核心查看功能稳定后，立刻加入传统桌面CAD难以匹敌的Web特性：
*   **实时协作：** 允许多人同时在同一张图纸上查看、标记和评论。这是最大的杀手锏。
*   **版本管理：** 提供无限的历史记录和版本回溯，像Git一样管理图纸。
*   **API开放平台：** 将您的渲染和计算能力作为API开放出去，让其他开发者可以在您的平台上构建应用。
*   **极致简化：** 设计一个比AutoCAD简洁、现代、易于上手的UI。

#### **第三步：拓展未来 —— 引入AI与专业领域**

当您拥有了稳定的平台和一批用户后，再考虑加入高级功能：
*   **引入AI功能（强烈建议）：** 这不是噱头，而是提高效率的革命性工具。可以考虑：
    *   **AI辅助绘图（CAD领域的Copilot）：** 自动识别和清理“脏图”，自动标注尺寸，根据草图推荐标准件，甚至通过自然语言生成简单的图块。
    *   **生成式设计：** 结合AI算法，根据约束条件（如载荷、材料）自动生成最优的结构设计。
*   **3D功能（必然选择）：** 您的架构完全支持3D，从2D平滑过渡到3D是必然的演进路径。WebGPU在3D场景下优势更明显。
*   **桥梁等专业功能（时机问题）：** 这是“垂直领域”的深化。**建议在平台成熟之后**，再以“模块化”或“插件化”的形式开发。先有平台，再有生态。

### 总结

您的项目正走在一条正确但充满荆棘的道路上。**技术架构非常有前景，但团队的实现能力和执行力是成功的关键。**

**我的核心建议是：**
1.  **收缩焦点：** 暂时忘记AI、3D、桥梁。集中火力，先成为一个**性能优异、显示准确**的Web DXF/DWG查看器。
2.  **拥抱差异化：** 不要用您的短处（功能全面性）去碰AutoCAD的长处。用您的长处（协作、跨平台、轻量）去攻击它的短处。
3.  **保持耐心：** 您遇到的困难是任何一个想颠覆传统软件的团队都会遇到的。只要方向正确，坚持打磨，产品的优势终将体现。

您的项目非常有潜力，希望我的分析能为您提供一些参考。

##### Figma很受欢迎吗?那些群体喜欢,他又哪些优势,可以在我的项目中参考同问onshape

好的，这是一个非常棒的追问。Figma和Onshape是您这个项目最好的学习榜样，它们分别是在“2D设计”和“3D工程”领域通过云原生架构取得巨大成功的典范。

下面我将为您详细拆解，并指出您的项目可以从中借鉴的关键点。

### Figma：设计领域的协作革命

#### 1. Figma受欢迎吗？
**极其受欢迎。** Figma现在是全球UI/UX（用户界面/用户体验）设计领域**事实上的标准**。它击败了曾经的王者Sketch和软件巨头Adobe的XD产品。最终，Adobe在2022年企图以200亿美元的天价收购Figma（虽然最终未成功），这本身就证明了Figma在市场上的统治地位。

#### 2. 哪些群体喜欢？
*   **UI/UX设计师：** 核心用户，用它来设计App和网站的界面。
*   **产品经理：** 用它来绘制线框图、产品原型，并与设计师和开发沟通。
*   **前端开发者：** 用它来查看设计稿、获取精确的尺寸/颜色/代码片段，完成从设计到代码的转换。
*   **团队管理者、市场人员等：** 用它来评审设计、提供反馈。

#### 3. 它有哪些优势？
*   **实时协作（Killer Feature）：** 允许多个用户在同一个文件里同时工作，光标实时可见。这彻底改变了设计流程，从“我的文件发给你”变成了“我们一起在同一个地方工作”。
*   **浏览器驱动，跨平台：** 无需安装，一个URL即可访问所有文件。设计师用Mac，开发者用Windows，产品经理用平板，没有任何障碍。实现了设计的“单一事实来源”（Single Source of Truth）。
*   **组件化和设计系统：** 强大的组件功能，让设计师可以创建可复用的元素（如按钮、图标）。修改一个主组件，所有使用它的地方都会自动更新。这极大地提升了大型项目的一致性和效率。
*   **原型与交付一体化：** 在设计工具内部就可以创建可交互的产品原型，并能直接生成用于开发的标注信息（Handoff）。打通了“设计-原型-开发”的整个链条。

#### 4. 您的项目可以参考什么？
*   **【首要目标】实时协作：** 这是您应该追求的第一个核心功能。想象一下，建筑师、结构工程师、电气工程师可以在同一张CAD图纸上实时地工作、审阅和标注。这对于工程领域来说是革命性的。
*   **【核心架构】浏览器驱动：** 您已经走在这条路上了。要将“无需安装、随时访问”作为您最核心的卖点去宣传和打磨。
*   **【CAD版组件化】强大的“图块”(Block)系统：** CAD的“图块”就等同于Figma的“组件”。您可以构建一个云原生的、远超传统CAD的图块管理系统。例如，一个团队可以共享一个云端图块库（包含螺丝、窗户、电路符号等标准件），实现版本控制、一键更新。
*   **【CAD版交付】简化“打印与测量”：** 传统CAD的打印（Plot）和文件分享流程非常繁琐。您的工具应该能让用户极度简单地创建打印布局，并通过一个链接分享给非专业人员（如客户、施工方），并让他们能在网页上轻松地测量长度、面积，而无需购买和学习复杂的CAD软件。

---

### Onshape：3D机械设计的云端先驱

#### 1. Onshape受欢迎吗？
**非常受欢迎**，尤其是在中小型企业和教育领域。它被誉为“CAD界的Google Docs”。它的创始人是传统3D CAD王者SolidWorks的原班团队，后来公司被另一家CAD巨头PTC高价收购。Onshape是第一个，也是目前最成功的**完全基于云的专业级3D参数化建模软件**。

#### 2. 哪些群体喜欢？
*   **机械工程师和产品设计师：** 核心用户，用它来设计从消费电子到工业机械的各种三维实体零件和装配体。
*   **初创硬件公司：** 它们没有传统企业沉重的历史包袱，能快速拥抱云端协作的工作流，并且Onshape的订阅模式前期投入更低。
*   **教育市场：** 学校和学生可以免费或低成本地使用，无需在电脑上安装笨重的软件。

#### 3. 它有哪些优势？
*   **完全云端，无需文件：** Onshape没有传统意义上的“文件”。所有的设计数据都存储在云端的数据库里。这从根本上解决了传统CAD中零件、装配体、工程图之间引用关系复杂、文件容易丢失或损坏的世纪难题。
*   **内置版本控制与PDM：** Onshape内置了像Git一样强大的版本控制系统。用户可以轻松地创建分支（Branch）、合并（Merge）、比较版本差异。这取代了传统CAD需要额外购买和部署的昂贵、复杂的PDM（产品数据管理）系统。
*   **真正的实时协作：** 和Figma一样，它允许多人同时编辑。甚至可以一个人在修改零件，另一个人在包含此零件的装配体中工作，所有更新实时同步。
*   **计算在云端：** 所有的参数化计算、复杂曲面生成等重度计算都在云端服务器完成，用户的电脑只负责图形显示。因此，即使是普通的笔记本电脑也能流畅地处理复杂的模型。

#### 4. 您的项目可以参考什么？
*   **【终极形态】证明云CAD的可行性：** Onshape证明了即使是计算量最密集的专业3D CAD，也可以完全在云上实现。这为您项目的未来发展提供了强大的信心和参照。
*   **【巨大机遇】内置数据管理：** 传统2D CAD（如AutoCAD）的文件管理和版本控制是一片混乱。您应该从第一天起就将**内置的、Git化的版本管理**作为核心功能来设计。想象一下，可以对一张`.dwg`图纸进行分支、合并、解决冲突，这将是多么吸引人。
*   **【架构思想】数据库而非文件：** 学习Onshape“去文件化”的思想。将一个CAD项目视为一个整体的数据库，而不是一堆零散的文件。图层、图块、实体、标注都应该是数据库中的条目。这将极大地提升项目的健壮性和数据完整性。
*   **【协作模式】并行工作流：** 借鉴Onshape的协作模式，让不同的工程师可以并行地在同一个项目里工作。例如，在建筑设计中，一人负责一层平面图，另一人负责二层，所有引用和关联实时更新。

### 总结

Figma和Onshape的成功之路，共同指向了云原生软件的几个核心价值：

1.  **协作是第一生产力。**
2.  **浏览器是最终的平台。**
3.  **数据管理应该内置，而非外挂。**
4.  **简化、简化、再简化。**

它们都不是通过简单复制传统软件的功能，而是通过**利用云和Web的独特优势，解决了传统软件无法解决的痛点**而获得成功的。

您的项目已经具备了实现这一切的架构基础。现在的关键，就是坚定地沿着这条路走下去，将这些优势逐一兑现


##### 这两个软件的云都是通过aws这种云服务器部署的吗?还是自己部署的?

问得好，这个问题触及了云原生（Cloud-Native）产品的根基。

**简短的回答是：是的，它们都构建在像AWS（Amazon Web Services）这样的公有云服务上，而不是自己部署物理服务器。**

下面是更详细的解释：

### Figma 的情况

Figma是AWS的明星客户和典型案例。它的整个后端基础设施都深度依赖AWS。
*   **服务器：** 它的核心实时同步引擎（用C++编写）运行在AWS的EC2（Elastic Compute Cloud）服务器实例上。
*   **存储：** 所有用户上传的设计文件、图片等静态资源都存储在AWS S3（Simple Storage Service）上，这是一个高可靠、高可用的对象存储服务。
*   **数据库：** 它们使用AWS RDS（Relational Database Service）来托管其PostgreSQL数据库，负责存储用户信息、文件元数据等。

Figma通过在全球多个AWS区域（Region）部署其服务，来确保世界各地的用户都能获得低延迟的访问体验。

### Onshape 的情况

Onshape同样完全构建在公有云上。它主要使用**AWS**，并且也使用了**Google Cloud Platform (GCP)**，采取了多云策略来提升可靠性和灵活性。

Onshape的模式更加极端：
*   **计算在云端：** 它的核心——强大的Parasolid®三维几何建模内核——完全运行在云端的服务器上。当用户在浏览器里拖动一个点或一条线时，指令被发送到云端服务器，服务器完成复杂的几何计算，然后将结果渲染成图形数据流，再传回给用户的浏览器显示。
*   **“无限”的计算能力：** 因为计算在云端，Onshape可以按需调用非常强大的服务器资源来处理复杂的计算任务，这是普通个人电脑无法比拟的。

### 为什么它们不自己部署，而是选择公有云？

这是最关键的问题。它们选择公有云，而不是自己购买服务器、建设数据中心，是出于以下几个核心战略考量：

1.  **弹性伸缩 (Scalability)**
    公有云提供了近乎无限的计算和存储资源，并且可以按需付费。当用户量激增时（例如在某个工作日的高峰时段），它们可以自动增加服务器数量来应对；当用户量减少时（例如在深夜），它们可以自动减少服务器，从而节省成本。自己建设数据中心要达到这种弹性，成本是天文数字。

2.  **全球化部署 (Global Reach)**
    AWS、GCP等云服务商在全球各地都有数据中心。Figma和Onshape可以轻松地将它们的服务部署到离用户最近的数据中心（例如，欧洲用户访问欧洲的服务器，亚洲用户访问亚洲的服务器），从而**极大地降低网络延迟**，这对于实时交互的CAD软件是至关重要的。

3.  **专注核心业务 (Focus on Core Business)**
    对于Figma和Onshape来说，它们的核心竞争力是开发出色的设计和工程软件，而不是成为数据中心运维专家。通过使用公有云，它们将硬件维护、网络管理、物理安全等所有繁杂的“脏活累活”都外包给了AWS这样的专业公司，使自己的工程师可以100%专注于产品功能的创新。

4.  **丰富的生态与服务 (Rich Ecosystem & Services)**
    公有云不仅提供基础的服务器和存储，还提供数据库、缓存、机器学习、大数据分析等成百上千种托管服务。这就像一个巨大的“乐高积木池”，让开发团队可以快速地构建和迭代功能，而无需从零开始造轮子。

### 对您项目的启示

对于您的云CAD项目而言，**选择公-有云是唯一现实且正确的道路**。自己部署和运维一套支持全球用户、高可用的服务体系，其复杂度和成本将远远超出您的想象，并且会严重拖慢您核心产品功能的开发速度。

您的架构（Rust + Wasm）决定了您的客户端能力很强，但您依然需要一个强大的、可伸缩的、全球化的后端来负责用户管理、文件存储、数据同步、以及未来可能需要的协同和AI计算。AWS、Azure、Google Cloud等都是您可以依赖的坚实基础。

## Unified Frontend Cutover Flags (2026)

The migration keeps explicit rollback toggles for web and desktop entrypoints.

- `HYCAD_FRONTEND_ENTRY=legacy` uses `hycad-app-cloud/index.html`.
- `HYCAD_FRONTEND_ENTRY=unified` uses `apps/hycad-web-ui` build output.
- `HYCAD_DESKTOP_ENTRY=legacy` keeps old desktop shell path.
- `HYCAD_DESKTOP_ENTRY=unified` uses `apps/hycad-desktop-tauri`.

Recommended rollout order: Beta (`unified` for internal), RC (`unified` default with rollback), GA (`unified` default, legacy frozen).

## Linux Tauri Dependencies Quick Install

If `cargo check --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml` fails with missing `gdk-3.0` / `atk` pkg-config modules, run:

```bash
bash scripts/install_tauri_linux_deps.sh --dry-run
bash scripts/install_tauri_linux_deps.sh
```

Then re-check:

```bash
cargo check --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml
```
