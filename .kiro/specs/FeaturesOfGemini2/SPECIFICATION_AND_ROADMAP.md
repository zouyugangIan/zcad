# Gemini 功能升级规划与技术规范文档 (FeaturesOfGemini2)

**文档状态**: 草稿 (Draft)  
**创建日期**: 2025年11月29日  
**文档目标**: 针对 Hy-CAD 项目中的三大核心缺失功能（云协作、版本控制、插件生态）提供详尽的需求分析、架构设计与实施任务清单，作为后续开发的指导性文件。

---

## 目录

1. [功能模块一：云 CAD 多人协作系统 (Cloud Collaboration System)](#1-云-cad-多人协作系统-cloud-collaboration-system)
2. [功能模块二：类 Git 文件版本控制流 (Git-like Versioning Workflow)](#2-类-git-文件版本控制流-git-like-versioning-workflow)
3. [功能模块三：插件系统深化与实战化 (Plugin System Enhancement)](#3-插件系统深化与实战化-plugin-system-enhancement)

---

## 1. 云 CAD 多人协作系统 (Cloud Collaboration System)

### 1.1 需求规范 (Requirements Specification)

*   **核心目标**: 允许两个或多个用户同时打开同一个 CAD 图纸，并能实时看到对方的修改与光标位置。
*   **功能性需求**:
    1.  **实时同步 (Real-time Sync)**: 画布上的几何体增删改操作需在 100ms 内同步至所有客户端。
    2.  **协同感知 (Presence Awareness)**: 显示当前在线用户列表，并在画布上显示其他用户的彩色光标/选区。
    3.  **数据一致性 (Data Consistency)**: 保证在弱网或并发修改情况下，所有客户端最终状态一致（最终一致性）。
    4.  **权限管理 (Permissions)**: 区分“所有者”、“编辑者”和“只读查看者”。
    5.  **离线支持 (Offline Support)**: 短暂断网重连后，能够自动合并离线期间的更改。
*   **非功能性需求**:
    1.  **扩展性**: 单个房间支持至少 10 人并发编辑。
    2.  **安全性**: 通讯链路 SSL 加密，操作需鉴权。

### 1.2 架构设计 (Architecture & Design)

*   **系统架构**: 客户端-服务器 (CS) 架构，结合 P2P 辅助（可选）。
*   **技术选型**:
    *   **通信协议**: WebSocket (基于 `tokio-tungstenite` 或 `socket.io-rust`)。
    *   **冲突解决算法**: CRDT (Conflict-free Replicated Data Types)。推荐使用 `yrs` (Yjs 的 Rust 移植版) 或 `automerge`。
    *   **后端服务**: 独立于静态文件服务器的 `Collaboration Server`。
*   **数据模型**:
    *   将 CAD 图元 (Entities) 映射为 CRDT Map/Array 结构。
    *   `RoomState`: 包含 `Doc` (CRDT 文档) 和 `Awareness` (临时状态，如光标)。
*   **通讯流程**:
    1.  客户端连接 WS 服务器，加入 `RoomID`。
    2.  服务端下发当前文档全量快照 (Binary Update)。
    3.  客户端操作 -> 本地应用 -> 生成 Delta Update -> 发送至服务端。
    4.  服务端广播 Delta -> 其他客户端接收 -> Apply Update。

### 1.3 实施任务清单 (Implementation Tasks)

#### Phase 1: 基础通信层 (Basic Networking)
- [ ] **Task 1.1**: 创建 `hycad-collaboration-server` crate，搭建基于 Tokio 的 WebSocket 服务端骨架。
- [ ] **Task 1.2**: 定义 WebSocket 消息协议 (Protobuf 或 JSON)，包含 `JoinRoom`, `SyncStep1`, `SyncStep2`, `Update`, `Awareness` 等消息类型。
- [ ] **Task 1.3**: 在 `hycad-app-cloud` 前端实现 `NetworkClient`，能够连接 WS 服务并维持心跳。

#### Phase 2: CRDT 集成 (Data Synchronization)
- [ ] **Task 2.1**: 引入 `yrs` 库，设计 CAD 图元到 Y-Doc 的映射 Schema (例如: `y_map.insert("entities", y_array)`).
- [ ] **Task 2.2**: 改造 `hycad-core` 的 `Scene`，使其支持从外部 Delta 更新状态，而不仅仅是用户输入。
- [ ] **Task 2.3**: 实现 `Scene` 变更监听器，当本地修改发生时，自动计算差异并序列化为 CRDT Update。

#### Phase 3: 协同感知与 UI (Presence & UI)
- [ ] **Task 3.1**: 实现 `Awareness` 协议，广播用户的 `MousePosition` 和 `Selection` 信息。
- [ ] **Task 3.2**: 在渲染器 (`CadRenderer`) 中添加 `RemoteCursorOverlay` 层，绘制其他用户的光标和名字标签。
- [ ] **Task 3.3**: 添加协作用户列表 UI 面板，显示当前在线人数和状态。

---

## 2. 类 Git 文件版本控制流 (Git-like Versioning Workflow)

### 2.1 需求规范 (Requirements Specification)

*   **核心目标**: 为 CAD 设计过程提供非线性的、可持久化的版本管理能力，超越简单的撤销/重做。
*   **功能性需求**:
    1.  **快照提交 (Commit)**: 用户可手动保存当前设计状态，并附带描述信息（Commit Message）。
    2.  **分支管理 (Branching)**: 支持创建实验性分支（例如 "尝试方案A"），并在分支间无缝切换。
    3.  **历史回溯 (History Traversal)**: 可视化查看版本树，并能将工作区重置到任意历史节点。
    4.  **持久化 (Persistence)**: 版本历史需保存在文件中，下次打开图纸依然存在。
    5.  **差异对比 (Diff)**: (高级) 可视化对比两个版本之间的几何差异（新增部分高亮绿色，删除部分高亮红色）。

### 2.2 架构设计 (Architecture & Design)

*   **数据结构**: 有向无环图 (DAG)。
    *   `CommitNode`: `{ id: Hash, parent_ids: Vec<Hash>, timestamp: u64, message: String, snapshot_ref: StorageRef }`
*   **存储策略**:
    *   **混合存储**: 基础版本存储全量 DXF/数据块，后续版本存储增量 Delta (Patch)。
    *   **文件格式**: 扩展 `.dxf` 为自定义容器格式 (如基于 SQLite 的 `.hcad` 或 Zip 包)，内部包含 `HEAD` 指针、`refs` 目录和 `objects` 数据区。
*   **模块集成**:
    *   在 `hycad-commands` 之上构建 `VersionControlSystem` (VCS)。
    *   `CommandHistory` (Undo/Redo) 仅作为当前 `Checkout` 状态下的临时缓存，切换分支时清空 Undo 栈。

### 2.3 实施任务清单 (Implementation Tasks)

#### Phase 1: 核心数据结构 (Core Data Structures)
- [ ] **Task 4.1**: 定义 `Commit`, `Branch`, `Repository` 等核心 Rust 结构体。
- [ ] **Task 4.2**: 实现 SHA-256 哈希计算逻辑，用于生成唯一的 Commit ID。
- [ ] **Task 4.3**: 实现内存中的 DAG 管理器，支持 `commit(message)`, `checkout(commit_id)`, `create_branch(name)` 接口。

#### Phase 2: 序列化与持久化 (Storage Engine)
- [ ] **Task 5.1**: 设计新的文件存储格式规范 (推荐 SQLite 单文件数据库)。
- [ ] **Task 5.2**: 实现 `Scene` 的高效序列化/反序列化 (Serde)，支持从二进制 Blob 恢复场景。
- [ ] **Task 5.3**: 实现“增量存储”逻辑，仅存储自上个版本以来变化的图元 ID 和属性，以减少文件体积。

#### Phase 3: 用户界面与交互 (UI & Interaction)
- [ ] **Task 6.1**: 在 `hycad-ui-egui` 中开发 `VersionControlPanel`。
- [ ] **Task 6.2**: 使用图形库绘制版本树 (Git Graph)，节点可点击。
- [ ] **Task 6.3**: 集成 Diff 视图模式，当选中两个 Commit 时，渲染器开启“差异对比渲染模式”。

---

## 3. 插件系统深化与实战化 (Plugin System Enhancement)

### 3.1 需求规范 (Requirements Specification)

*   **核心目标**: 构建安全、隔离且功能强大的插件生态，允许第三方开发者扩展 CAD 能力。
*   **功能性需求**:
    1.  **沙箱环境 (Sandboxing)**: 插件崩溃不应导致主程序崩溃；插件不能随意访问文件系统（除非授权）。
    2.  **UI 扩展 (UI Extensibility)**: 插件不仅能弹窗，还能在主界面的工具栏、侧边栏、菜单栏注入自定义控件。
    3.  **热加载 (Hot Reloading)**: 开发过程中修改插件代码，无需重启主程序即可生效。
    4.  **生命周期管理**: 完善的安装、启用、禁用、卸载流程。
*   **技术约束**:
    *   优先考虑跨平台兼容性 (WebAssembly 是首选方案)。

### 3.2 架构设计 (Architecture & Design)

*   **执行环境**: 从单纯的 Rust 动态库 (`.dll`/`.so`) 转向 **WebAssembly (WASM)**。
    *   **Runtime**: 集成 `wasmtime` 或 `wasmer` 到 `hycad-app-desktop`。
*   **API 桥接 (Host Functions)**:
    *   主程序暴露 `extern "C"` 函数供 WASM 调用（如 `draw_line`, `get_selection`, `log_info`）。
    *   使用 `wit-bindgen` 定义强类型的插件接口协议。
*   **UI 注入机制**:
    *   插件在 `initialize` 阶段声明所需的 UI 区域（如 `Slot::Sidebar("MyPluginPanel")`）。
    *   主程序 UI 渲染循环中，在对应 Slot 位置调用插件的 `render_ui` 回调。

### 3.3 实施任务清单 (Implementation Tasks)

#### Phase 1: WASM 运行时集成 (WASM Runtime)
- [ ] **Task 7.1**: 在 `hycad-plugin-api` 中定义 `.wit` 接口文件，描述宿主与插件的交互契约。
- [ ] **Task 7.2**: 在主程序中引入 `wasmtime`，实现 `PluginRunner`，替代目前的 `PluginWrapper`。
- [ ] **Task 7.3**: 实现基础 Host Functions (日志、简单的几何读取)。

#### Phase 2: 插件开发工具链 (SDK & Tooling)
- [ ] **Task 8.1**: 创建 `hycad-plugin-sdk` crate，封装 WASM 底层细节，提供符合 Rust 习惯的 API。
- [ ] **Task 8.2**: 编写 "Hello World" 样板插件项目（例如：一个生成螺旋线的参数化生成器）。
- [ ] **Task 8.3**: 完成 `hycad-plugin-designer` 的实战化，使其成为第一个真正的内置插件。

#### Phase 3: UI 深度集成 (UI Integration)
- [ ] **Task 9.1**: 扩展 `PluginMessage`，增加 `RegisterTool { icon, tooltip, callback }` 类型。
- [ ] **Task 9.2**: 修改 `CadUI`，使其工具栏支持动态渲染来自插件注册的按钮。
- [ ] **Task 9.3**: 实现插件配置持久化，保存插件的开关状态和用户设置。

---

## 4. 总体路线图建议 (Roadmap Recommendation)

鉴于资源限制，建议按照以下优先级进行开发：

1.  **P0 - 插件系统实战化 (Plugin System)**:
    *   理由：现有架构最完善，风险最低。完成后能立即通过插件扩展 CAD 功能（如新的绘图命令），增强产品可玩性。
    *   目标：跑通一个生成几何体的 WASM 插件。

2.  **P1 - 云协作基础 (Cloud Collaboration)**:
    *   理由：最具差异化竞争力的功能，技术壁垒高，需尽早验证核心技术（CRDT + WebSocket）。
    *   目标：实现多人在线，看到对方光标移动。

3.  **P2 - 类 Git 版本控制 (Git-like Versioning)**:
    *   理由：锦上添花的功能，现有 Undo/Redo 可暂时满足基本需求。
    *   目标：实现基于文件的快照保存与读取。
