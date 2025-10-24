《Hy-CAD: A Hybrid-Architecture Cloud and Desktop CAD Solution》
技术设计规格书 (v2.0 - 工程化改进版)
文档版本: 2.0
日期: 2025年10月24日
0. 摘要：v2.0 核心改进 (Executive Summary of v2.0 Changes)
此版本根据项目工程化需求进行了重大架构重构，核心改进点如下：
引入Cargo工作空间 (Workspace)：为满足各模块独立运行的需求，整个项目将组织为一个Cargo工作空间。每个核心模块（如渲染核心、参数化设计器）都是一个独立的crate，既可以作为库被主应用引用，也可以拥有自己的可执行入口点用于独立开发和测试，此设计对最终集成应用的性能无任何影响。
定义插件API (Plugin API)：参数化建筑设计模块将作为一个实现了标准Plugin接口的高性能插件来开发。这创建了一个清晰、稳定的边界，未来允许其他功能也以此模式进行扩展，并为该模块的潜在独立性奠定了基础。
明确阶段性目标 (Phased Roadmap)：开发路线图已重新聚焦，第一阶段的唯一目标是交付一个高性能的云CAD查看器和基础编辑器 (Cloud-CAD First)。参数化设计器等复杂模块将被完全解耦，在其独立的crate中进行开发，待核心云产品成熟后再行集成。
1. 系统架构 (System Architecture) - v2.0
项目将采用单一代码库，内部由多个crate组成的Cargo工作空间构成。
code
Code
hy-cad/
├── Cargo.toml         # [workspace] members = ["hycad-core", "hycad-api", ...]
├── hycad-app-desktop/ # 桌面端主应用 (集成者)
│   └── src/main.rs
├── hycad-app-cloud/   # Web端主应用 (集成者)
│   └── src/lib.rs
├── hycad-core/        # 核心渲染与数据逻辑 (平台无关的库)
│   └── src/lib.rs
├── hycad-ui-egui/     # Egui UI层 (平台无关的库)
│   └── src/lib.rs
├── hycad-plugin-api/  # 插件API定义 (关键解耦层)
│   └── src/lib.rs
└── hycad-plugin-designer/ # 参数化设计器插件 (独立模块)
    ├── src/lib.rs     # 作为库实现Plugin API
    └── src/main.rs    # 用于独立运行和测试的入口
code
Code
+-------------------------------------------------------------------------+
|                                  Hy-CAD App (Desktop or Cloud)          |
|                                                                         |
|  +------------------------+      +------------------------------------+ |
|  |     Plugin Loader      |----->|         Designer Plugin            | |
|  | (Loads via Plugin API) |      | (hycad-plugin-designer)            | |
|  +-----------+------------+      | - Implements `Plugin` Trait        | |
|              |                   | - Runs in its own Window/Context   | |
|              |                   | - State Mgt (Iced) & Async Compute | |
|              |                   +------------------+-----------------+ |
|              |                                      |                   |
|  (Plugin API Message Channel)  Send(GeneratedGeometry)                   |
|              |                                      |                   |
|              v                                      v                   |
|  +---------------------------------------------------------------------+ |
|  |                  HYCAD-CORE & EGUID-UI-LAYER                        | |
|  |                                                                     | |
|  | +-----------------------------------------------------------------+ | |
|  | |    Egui UI Crate (`hycad-ui-egui`)                              | | |
|  | |   - Provides Toolbars, Menus, Panels                            | | |
|  | +-----------------------------------------------------------------+ | |
|  | +-----------------------------------------------------------------+ | |
|  | |    Core Crate (`hycad-core`)                                    | | |
|  | |   - WGPU Renderer, Scene Mgt, DXF Parsing, Command Pattern      | | |
|  | +-----------------------------------------------------------------+ | |
|  +---------------------------------------------------------------------+ |
+-------------------------------------------------------------------------+
2. 插件API设计 (hycad-plugin-api)
这是实现模块化和解耦的关键所在。我们将创建一个专门的crate hycad-plugin-api，它不包含任何具体实现，只定义接口和数据结构。主应用和所有插件都将依赖这个crate。
所有功能插件都必须实现此trait。
code
Rust
// In hycad-plugin-api/src/lib.rs

// The data structure for communication. Highly optimized, framework-agnostic.
pub struct GeneratedGeometry { /* ... lines, arcs, etc. */ }

// A handle to the main application, allows the plugin to send data back.
pub type AppHandle = std::sync::mpsc::Sender<GeneratedGeometry>;

pub trait Plugin: Send + Sync {
    // Returns the unique name of the plugin.
    fn name(&self) -> &'static str;

    // Called once when the application starts.
    // The plugin receives a sender to communicate back to the host.
    fn initialize(&mut self, app_handle: AppHandle);

    // Called when the user requests to show the plugin's UI.
    // The plugin is responsible for creating and managing its own window.
    fn show_ui(&self);
}
通信方式: 维持std::sync::mpsc通道。AppHandle (即Sender)是插件与主应用通信的唯一方式。
生命周期: 主应用在启动时，会加载所有启用的插件，并为每个插件调用initialize，传递一个克隆的Sender。当用户通过主应用的菜单（例如“工具”->“建筑设计器”）激活插件时，主应用会调用该插件的show_ui方法。
3. 组件设计改进
职责不变：hycad-core依然是高性能渲染和数据逻辑的核心。hycad-ui-egui负责主界面的UI。
内聚性：这两个模块共同构成了我们的核心产品。它们之间紧密耦合，以实现最高性能。它们对“插件”的存在一无所知，只知道可能会从一个mpsc::Receiver接收到GeneratedGeometry数据。
定位: 一个实现了Plugin API的高性能插件。
独立运行: 该crate包含一个src/main.rs，它会创建一个模拟的AppHandle（例如，简单地将接收到的数据打印到控制台），然后启动iced应用。这使得UI和算法的开发可以完全独立于主CAD应用进行。
集成方式: 当作为插件被主应用加载时，lib.rs中的Plugin实现将被使用。它的show_ui方法会启动一个新的窗口，并在这个新窗口中运行iced的事件循环。这种多窗口架构是解耦的关键，确保了插件的UI和计算不会干扰主CAD画布的性能。
4. 改进后的开发路线图 (Cloud-CAD First)
这个路线图严格遵循您的资源限制和业务优先级。
目标: 发布一个能在Web浏览器中流畅查看和基本操作大型DXF文件的云应用。 这是项目的唯一焦点。
涉及Crates: hycad-core, hycad-ui-egui, hycad-app-cloud。
核心任务:
完成hycad-core的WGPU渲染引擎，并实现所有必要的性能优化（批处理、剔除）。
集成dxf-rs，实现稳定、快速的文件加载。
使用hycad-ui-egui构建一个简洁的UI，包含文件打开、图层控制、平移/缩放工具。
使用wasm-pack/trunk构建hycad-app-cloud，并部署为静态网站。
产出: 一个可公开访问、能解决用户核心痛点（随时随地查看图纸）的在线产品。
目标: 将云CAD从“查看器”升级为“轻量级编辑器”。
涉及Crates: hycad-core, hycad-ui-egui, hycad-app-cloud。
核心任务:
在hycad-core中实现健壮的命令模式和Undo/Redo栈。
在hycad-ui-egui中添加基础的绘图和编辑工具（画线、圆、移动、删除）。
（可选）实现基础的文件保存/导出功能。
产出: 一个功能更完整的云CAD工具，开始具备替代传统桌面软件部分功能的能力。
目标: 并行、独立地开发参数化设计器插件，不影响云CAD的迭代。
涉及Crates: hycad-plugin-api, hycad-plugin-designer。
核心任务:
稳定hycad-plugin-api中的接口定义。
开发hycad-plugin-designer。由于其独立性，可以单独为此模块投入研发资源，甚至可以由不同的团队负责。所有开发和测试都通过hycad-plugin-designer/src/main.rs独立运行。
产出: 一个功能完备、经过充分测试、但尚未集成的桌面端参数化设计工具。
目标: 将成熟的参数化设计器插件正式集成到主应用中。
涉及Crates: hycad-app-desktop, hycad-app-cloud。
核心任务:
在hycad-app-desktop中实现插件加载逻辑。可以通过Cargo feature flags来控制是否编译和链接hycad-plugin-designer。
在主UI中添加激活插件的入口。
测试从插件到主应用的完整数据流。
产出: 一个全功能的、模块化的、可扩展的桌面端CAD套件。Web端是否集成此插件可根据其复杂度和需求再做评估。
5. 结论
这个v2.0架构完全采纳了您的工程化需求，它：
通过Cargo工作空间实现了模块的独立开发和测试。
通过插件API确保了参数化模块的高度内聚和未来的可扩展性。
通过阶段化的、聚焦云端的路线图，最大化了有限资源的利用效率，确保了核心产品能够尽快上线并创造价值。
此方案在保持原有高性能混合架构优势的同时，大幅提升了项目的可管理性、可维护性和可扩展性，为您即将开始的软件开发项目提供了一个坚实而灵活的起点。