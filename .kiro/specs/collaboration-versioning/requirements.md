# Requirements Document

## Introduction

本规范定义了 Hy-CAD 的两大核心协作功能：实时多人协作系统和类 Git 版本控制系统。这两个功能将使 Hy-CAD 从单机 CAD 查看器升级为支持团队协作的云端设计平台。

实时协作系统允许多个用户同时编辑同一份 CAD 图纸，并实时看到彼此的修改和光标位置。版本控制系统提供非线性的设计历史管理，支持快照提交、分支切换和历史回溯。

## Glossary

- **CollaborationServer**: 负责 WebSocket 连接管理和消息广播的后端服务
- **NetworkClient**: 前端 WebSocket 客户端，负责与服务器通信
- **CRDT (Conflict-free Replicated Data Types)**: 无冲突复制数据类型，用于解决并发编辑冲突
- **Y-Doc**: Yjs/yrs 库中的 CRDT 文档结构
- **Awareness**: 临时状态协议，用于同步光标位置和选区等非持久化信息
- **RoomState**: 协作房间状态，包含 CRDT 文档和 Awareness 数据
- **Protobuf**: Protocol Buffers，高效的二进制序列化协议
- **Commit**: 版本快照，包含设计状态和元数据
- **Branch**: 版本分支，指向特定 Commit 的命名引用
- **Repository**: 版本仓库，管理所有 Commit 和 Branch 的 DAG 结构
- **DAG (Directed Acyclic Graph)**: 有向无环图，用于表示版本历史

## Requirements

### Requirement 1: WebSocket 通信基础

**User Story:** As a CAD user, I want to connect to a collaboration server, so that I can participate in real-time editing sessions with other users.

#### Acceptance Criteria

1. WHEN a user opens a shared document THEN the NetworkClient SHALL establish a WebSocket connection to the CollaborationServer within 3 seconds
2. WHEN the WebSocket connection is established THEN the NetworkClient SHALL send a JoinRoom message containing room_id and user credentials
3. WHEN the connection is lost THEN the NetworkClient SHALL attempt automatic reconnection with exponential backoff up to 5 retries
4. WHILE the connection is active THEN the NetworkClient SHALL send heartbeat messages every 30 seconds to maintain the connection
5. IF the server rejects the connection due to authentication failure THEN the NetworkClient SHALL display an error message and stop reconnection attempts

### Requirement 2: Protobuf 消息协议

**User Story:** As a system architect, I want to use Protobuf for message serialization, so that network communication is efficient and type-safe.

#### Acceptance Criteria

1. WHEN serializing a collaboration message THEN the ProtobufCodec SHALL encode the message to binary format with size less than equivalent JSON by at least 30%
2. WHEN deserializing a received message THEN the ProtobufCodec SHALL decode the binary data and return a strongly-typed Rust struct
3. WHEN a message type is unknown THEN the ProtobufCodec SHALL return a ParseError with the unknown type identifier
4. WHEN serializing then deserializing any valid message THEN the round-trip SHALL produce an equivalent message (round-trip property)

### Requirement 3: CRDT 数据同步

**User Story:** As a CAD user, I want my edits to be synchronized with other users in real-time, so that we can collaborate without conflicts.

#### Acceptance Criteria

1. WHEN a user adds an entity locally THEN the CrdtSync SHALL generate a delta update and broadcast it within 100ms
2. WHEN a remote delta update is received THEN the CrdtSync SHALL apply it to the local Y-Doc and update the Scene
3. WHEN two users concurrently modify the same entity THEN the CRDT algorithm SHALL resolve the conflict deterministically across all clients
4. WHEN a user joins an existing room THEN the CrdtSync SHALL receive and apply the full document state before enabling editing
5. WHEN serializing then deserializing a Y-Doc state THEN the round-trip SHALL produce an equivalent document state

### Requirement 4: 协同感知 (Presence Awareness)

**User Story:** As a CAD user, I want to see other users' cursors and selections, so that I know what they are working on.

#### Acceptance Criteria

1. WHEN a user moves the mouse on the canvas THEN the AwarenessManager SHALL broadcast the cursor position within 50ms
2. WHEN a user selects entities THEN the AwarenessManager SHALL broadcast the selection set to other users
3. WHEN a remote user's awareness update is received THEN the CadRenderer SHALL display their cursor with a unique color and name label
4. WHEN a user disconnects THEN the AwarenessManager SHALL remove their cursor from all other clients within 5 seconds
5. WHILE displaying remote cursors THEN the CadRenderer SHALL use distinct colors for each user based on a deterministic color assignment

### Requirement 5: 版本快照提交

**User Story:** As a CAD designer, I want to save snapshots of my design with descriptions, so that I can track my design progress.

#### Acceptance Criteria

1. WHEN a user triggers a commit action THEN the VersionControl SHALL create a new Commit with the current Scene state and user-provided message
2. WHEN creating a Commit THEN the VersionControl SHALL generate a unique SHA-256 hash as the Commit ID
3. WHEN a Commit is created THEN the VersionControl SHALL link it to the current HEAD commit as its parent
4. WHEN serializing then deserializing a Commit THEN the round-trip SHALL produce an equivalent Commit with identical hash

### Requirement 6: 分支管理

**User Story:** As a CAD designer, I want to create experimental branches, so that I can try different design approaches without affecting the main design.

#### Acceptance Criteria

1. WHEN a user creates a new branch THEN the VersionControl SHALL create a Branch reference pointing to the current HEAD commit
2. WHEN a user switches to a different branch THEN the VersionControl SHALL update the working Scene to match that branch's HEAD commit
3. WHEN switching branches THEN the VersionControl SHALL clear the undo/redo stack to prevent cross-branch operations
4. WHEN a branch is deleted THEN the VersionControl SHALL remove the branch reference but preserve the underlying commits

### Requirement 7: 历史回溯

**User Story:** As a CAD designer, I want to view and restore previous versions, so that I can recover from mistakes or compare designs.

#### Acceptance Criteria

1. WHEN a user requests the version history THEN the VersionControl SHALL return a list of Commits in topological order
2. WHEN a user checks out a specific Commit THEN the VersionControl SHALL restore the Scene to that Commit's state
3. WHEN viewing history THEN the UI SHALL display a visual DAG representation of the commit graph
4. WHEN a user is in detached HEAD state THEN the VersionControl SHALL warn before allowing new commits

### Requirement 8: 版本持久化存储

**User Story:** As a CAD user, I want my version history to be saved to disk, so that it persists across sessions.

#### Acceptance Criteria

1. WHEN saving a document THEN the StorageEngine SHALL persist all Commits, Branches, and HEAD reference to a SQLite database
2. WHEN opening a document THEN the StorageEngine SHALL load the version history and restore the HEAD state
3. WHEN storing a Commit THEN the StorageEngine SHALL use incremental delta storage to minimize file size
4. WHEN the storage file is corrupted THEN the StorageEngine SHALL detect the corruption and report an error without crashing
5. WHEN serializing then deserializing the Repository THEN the round-trip SHALL produce an equivalent Repository state

### Requirement 9: 协作服务端

**User Story:** As a system operator, I want a standalone collaboration server, so that I can deploy and scale the real-time collaboration service.

#### Acceptance Criteria

1. WHEN the CollaborationServer starts THEN it SHALL listen on a configurable port for WebSocket connections
2. WHEN a client joins a room THEN the CollaborationServer SHALL add the client to the room's broadcast group
3. WHEN a client sends an update THEN the CollaborationServer SHALL broadcast it to all other clients in the same room
4. WHILE managing rooms THEN the CollaborationServer SHALL support at least 10 concurrent users per room
5. WHEN all clients leave a room THEN the CollaborationServer SHALL persist the room state and clean up resources after a configurable timeout

### Requirement 10: 离线支持与重连

**User Story:** As a CAD user, I want to continue working during brief network interruptions, so that my workflow is not disrupted.

#### Acceptance Criteria

1. WHEN the network connection is lost THEN the NetworkClient SHALL queue local changes for later synchronization
2. WHEN the connection is restored THEN the NetworkClient SHALL send queued changes and receive missed updates
3. WHEN merging offline changes THEN the CrdtSync SHALL use CRDT merge semantics to resolve any conflicts
4. WHILE offline THEN the UI SHALL display a visual indicator showing the disconnected state
