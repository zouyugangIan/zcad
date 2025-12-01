# Implementation Plan

## Phase 1: 基础设施与协议定义

- [x] 1. 创建 Protobuf 消息协议
- [x] 1.1 创建 `proto/collaboration.proto` 文件，定义所有消息类型
  - 定义 JoinRoom, LeaveRoom, SyncStep1, SyncStep2, Update, Awareness, Heartbeat, Error 消息
  - 使用 oneof 封装为 CollabEnvelope
  - _Requirements: 2.1, 2.2, 2.4_
- [x] 1.2 Write property test for Protobuf round-trip
  - **Property 1: Protobuf Message Round-Trip**
  - **Validates: Requirements 2.4**
- [x] 1.3 配置 prost-build 生成 Rust 代码
  - 在 `hycad-core-types/build.rs` 中添加 protobuf 编译
  - 添加 prost, prost-types 依赖
  - _Requirements: 2.2_
- [x] 1.4 实现 ProtobufCodec 编解码器
  - 在 `hycad-core-types/src/collab_protocol.rs` 中实现 encode/decode
  - 添加 CollabMessage 枚举类型
  - _Requirements: 2.1, 2.2, 2.3_
- [x] 1.5 Write property test for Protobuf size efficiency
  - **Property 2: Protobuf Size Efficiency**
  - **Validates: Requirements 2.1**

- [x] 2. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 2: 实时协作服务端

- [x] 3. 创建协作服务器 crate
- [x] 3.1 创建 `hycad-collaboration-server` crate 骨架
  - 添加 Cargo.toml 配置 (tokio, tokio-tungstenite, yrs, prost)
  - 创建 main.rs 入口和基础模块结构
  - _Requirements: 9.1_
- [x] 3.2 实现 WebSocket 服务端基础
  - 使用 tokio-tungstenite 创建 WebSocket 监听器
  - 实现连接握手和消息收发循环
  - 添加 SSL/TLS 支持配置
  - _Requirements: 9.1, 1.1_
- [x] 3.3 实现 RoomManager 房间管理
  - 创建 Room 结构体，管理客户端列表和 Y-Doc
  - 实现 join_room, leave_room, broadcast 方法
  - 添加房间超时清理逻辑
  - _Requirements: 9.2, 9.3, 9.5_
- [x] 3.4 Write property test for server room broadcast
  - **Property 18: Server Room Broadcast**
  - **Validates: Requirements 9.2, 9.3**

- [x] 4. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 3: 客户端网络层

- [x] 5. 实现 NetworkClient
- [x] 5.1 创建 NetworkClient 结构和连接状态机
  - 在 `hycad-app-cloud/src/network_client.rs` 中实现
  - 定义 ConnectionState 枚举 (Disconnected, Connecting, Connected, Reconnecting)
  - 实现 connect, disconnect, send, poll_messages 方法
  - _Requirements: 1.1, 1.2_
- [x] 5.2 实现 ReconnectManager 重连机制
  - 实现指数退避算法 (初始 1s, 最大 30s)
  - 最多重试 5 次
  - 认证失败时停止重连
  - _Requirements: 1.3, 1.5_
- [x] 5.3 Write property test for reconnection exponential backoff
  - **Property 20: Reconnection Exponential Backoff**
  - **Validates: Requirements 1.3**
- [x] 5.4 实现心跳机制
  - 每 30 秒发送 Heartbeat 消息
  - 检测服务端响应超时
  - _Requirements: 1.4_
- [x] 5.5 实现离线消息队列
  - 断线时将本地变更加入队列
  - 重连后发送队列中的消息
  - _Requirements: 10.1, 10.2_
- [x] 5.6 Write property test for offline queue preservation
  - **Property 19: Offline Queue Preservation**
  - **Validates: Requirements 10.1, 10.2**

- [x] 6. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 4: CRDT 数据同步

- [x] 7. 集成 yrs CRDT 库
- [x] 7.1 添加 yrs 依赖并设计 Entity 映射 Schema
  - 在 `hycad-core/Cargo.toml` 添加 yrs 依赖
  - 设计 Y-Map 结构: entities -> Y-Array of Entity
  - 定义 Entity 到 Y-Map 的序列化规则
  - _Requirements: 3.1, 3.2_
- [x] 7.2 实现 CrdtSync 核心模块
  - 在 `hycad-core/src/crdt_sync.rs` 中实现
  - 实现 apply_local_change 生成 delta update
  - 实现 apply_remote_update 应用远程变更
  - 实现 get_full_state 和 merge_state
  - _Requirements: 3.1, 3.2, 3.3, 3.4_
- [x] 7.3 Write property test for Y-Doc state round-trip
  - **Property 3: Y-Doc State Round-Trip**
  - **Validates: Requirements 3.5**
- [x] 7.4 Write property test for CRDT convergence
  - **Property 4: CRDT Convergence**
  - **Validates: Requirements 3.3, 10.3**
- [x] 7.5 Write property test for local change produces update
  - **Property 5: Local Change Produces Update**
  - **Validates: Requirements 3.1, 3.2**
- [x] 7.6 实现 Scene 与 CrdtSync 的双向转换
  - 实现 CrdtSync::to_scene() 从 Y-Doc 构建 Scene
  - 实现 CrdtSync::from_scene() 从 Scene 初始化 Y-Doc
  - _Requirements: 3.2, 3.4_

- [x] 8. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 5: 协同感知 (Awareness)

- [x] 9. 实现 AwarenessManager
- [x] 9.1 创建 AwarenessManager 结构
  - 在 `hycad-core/src/awareness.rs` 中实现
  - 定义 LocalAwareness 和 RemoteAwareness 结构
  - 实现 ColorAssigner 为每个用户分配唯一颜色
  - _Requirements: 4.1, 4.2, 4.5_
- [x] 9.2 实现光标和选区广播
  - 实现 update_cursor 生成 AwarenessMsg
  - 实现 update_selection 生成 AwarenessMsg
  - 实现 apply_remote 处理远程 Awareness
  - _Requirements: 4.1, 4.2_
- [x] 9.3 Write property test for awareness broadcast completeness
  - **Property 6: Awareness Broadcast Completeness**
  - **Validates: Requirements 4.1, 4.2**
- [x] 9.4 Write property test for user color determinism
  - **Property 7: User Color Determinism**
  - **Validates: Requirements 4.5**
- [x] 9.5 实现过期状态清理
  - 实现 cleanup_stale 移除超时用户的 Awareness
  - 默认超时时间 5 秒
  - _Requirements: 4.4_

- [x] 10. 实现远程光标渲染
- [x] 10.1 在 CadRenderer 中添加 RemoteCursorOverlay
  - 创建光标图形（箭头 + 用户名标签）
  - 使用用户分配的颜色渲染
  - _Requirements: 4.3_
- [x] 10.2 添加协作用户列表 UI
  - 在 egui 面板中显示在线用户列表
  - 显示用户名和颜色标识
  - _Requirements: 4.3, 4.4_

- [x] 11. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 6: 版本控制核心

- [x] 12. 实现版本控制数据结构
- [x] 12.1 定义 Commit, Branch, Repository 结构
  - 在 `hycad-commands/src/version_control.rs` 中实现
  - Commit: id, parent_ids, timestamp, message, author, snapshot
  - Repository: commits HashMap, branches HashMap
  - _Requirements: 5.1, 5.2, 5.3_
- [x] 12.2 实现 SHA-256 哈希计算
  - 使用 sha2 crate 计算 Commit 内容的哈希
  - 哈希内容包括: parent_ids, timestamp, message, snapshot
  - _Requirements: 5.2_
- [x] 12.3 Write property test for commit hash uniqueness
  - **Property 8: Commit Hash Uniqueness**
  - **Validates: Requirements 5.2**
- [x] 12.4 实现 commit 方法
  - 创建新 Commit，链接到当前 HEAD
  - 更新 HEAD 和当前分支引用
  - _Requirements: 5.1, 5.3_
- [x] 12.5 Write property test for commit parent linking
  - **Property 9: Commit Parent Linking**
  - **Validates: Requirements 5.3**

- [x] 13. 实现分支管理
- [x] 13.1 实现 create_branch 方法
  - 创建新分支指向当前 HEAD
  - 检查分支名是否已存在
  - _Requirements: 6.1_
- [x] 13.2 Write property test for branch creation points to HEAD
  - **Property 11: Branch Creation Points to HEAD**
  - **Validates: Requirements 6.1**
- [x] 13.3 实现 switch_branch 方法
  - 切换到目标分支的 HEAD commit
  - 清空 undo/redo 栈
  - 恢复 Scene 状态
  - _Requirements: 6.2, 6.3_
- [x] 13.4 Write property test for branch switch restores state
  - **Property 12: Branch Switch Restores State**
  - **Validates: Requirements 6.2**
- [x] 13.5 Write property test for branch switch clears undo stack
  - **Property 13: Branch Switch Clears Undo Stack**
  - **Validates: Requirements 6.3**
- [x] 13.6 实现 delete_branch 方法
  - 删除分支引用，保留 commits
  - 禁止删除当前分支
  - _Requirements: 6.4_
- [x] 13.7 Write property test for branch delete preserves commits
  - **Property 14: Branch Delete Preserves Commits**
  - **Validates: Requirements 6.4**

- [x] 14. 实现历史回溯
- [x] 14.1 实现 get_history 方法
  - 返回从 HEAD 可达的所有 commits
  - 按拓扑顺序排列（父节点在前）
  - _Requirements: 7.1_
- [x] 14.2 Write property test for history topological order
  - **Property 15: History Topological Order**
  - **Validates: Requirements 7.1**
- [x] 14.3 实现 checkout 方法
  - 恢复指定 commit 的 Scene 状态
  - 更新 HEAD 引用
  - 检测 detached HEAD 状态
  - _Requirements: 7.2, 7.4_
- [x] 14.4 Write property test for checkout restores scene
  - **Property 16: Checkout Restores Scene**
  - **Validates: Requirements 7.2**

- [x] 15. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 7: SQLite 持久化存储

- [x] 16. 实现 StorageEngine
- [x] 16.1 创建 SQLite 数据库初始化
  - 在 `hycad-commands/src/storage_engine.rs` 中实现
  - 创建 commits, branches, refs, tags 表
  - 添加索引优化
  - _Requirements: 8.1_
- [x] 16.2 实现 Zstd 压缩存储
  - 实现 compress_scene 和 decompress_scene
  - 使用 bincode 序列化 + zstd 压缩
  - _Requirements: 8.3_
- [x] 16.3 Write property test for commit round-trip
  - **Property 10: Commit Round-Trip**
  - **Validates: Requirements 5.4**
- [x] 16.4 实现 save_commit 和 load_commit
  - 存储压缩后的 snapshot
  - 支持增量存储（可选）
  - _Requirements: 8.1, 8.3_
- [x] 16.5 实现 save_branch, load_branches, save_head, load_head
  - 完整的分支和引用持久化
  - _Requirements: 8.1, 8.2_
- [x] 16.6 Write property test for repository persistence round-trip
  - **Property 17: Repository Persistence Round-Trip**
  - **Validates: Requirements 8.1, 8.2, 8.5**
- [x] 16.7 实现数据库完整性检查
  - 检测文件损坏
  - 返回错误而非崩溃
  - _Requirements: 8.4_

- [x] 17. Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.

## Phase 8: UI 集成

- [x] 18. 实现协作 UI
- [x] 18.1 添加连接状态指示器
  - 在状态栏显示连接状态图标
  - 离线时显示警告
  - _Requirements: 10.4_
- [x] 18.2 添加协作面板
  - 显示房间 ID 和在线用户列表
  - 提供加入/离开房间按钮
  - _Requirements: 4.3_

- [x] 19. 实现版本控制 UI
- [x] 19.1 创建 VersionControlPanel
  - 在 `hycad-ui-egui/src/version_control_panel.rs` 中实现
  - 显示当前分支和 HEAD 信息
  - 提供 Commit 按钮和消息输入框
  - _Requirements: 5.1, 6.1_
- [x] 19.2 实现版本历史视图
  - 绘制 commit DAG 图形
  - 支持点击 commit 查看详情
  - 支持 checkout 到历史版本
  - _Requirements: 7.1, 7.3_
- [x] 19.3 实现分支管理 UI
  - 显示分支列表
  - 提供创建、切换、删除分支按钮
  - _Requirements: 6.1, 6.2, 6.4_

- [x] 20. 集成到主应用
- [x] 20.1 在 hycad-app-cloud 中集成 CollaborationBridge
  - 连接 NetworkClient, CrdtSync, AwarenessManager
  - 处理消息路由和状态同步
  - _Requirements: 1.1, 3.1, 4.1_
- [x] 20.2 在 hycad-app-cloud 中集成 VersionControl
  - 添加文件保存/加载时的版本控制
  - 集成 undo/redo 与版本控制
  - _Requirements: 5.1, 8.1, 8.2_

- [x] 21. Final Checkpoint - 确保所有测试通过
  - Ensure all tests pass, ask the user if questions arise.
