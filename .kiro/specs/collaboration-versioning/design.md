# Design Document

## Overview

本设计文档描述 Hy-CAD 实时协作与版本控制系统的技术架构。系统采用客户端-服务器架构，使用 WebSocket 进行实时通信，Protobuf 进行消息序列化，CRDT (yrs) 解决并发冲突，SQLite 进行版本持久化存储。

核心设计目标：
1. **低延迟**: 编辑操作在 100ms 内同步到所有客户端
2. **强一致性**: 使用 CRDT 保证最终一致性
3. **高效存储**: Protobuf 二进制协议 + 增量版本存储
4. **可扩展**: 单房间支持 10+ 并发用户

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        Hy-CAD Client                            │
├─────────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │   CadUI     │  │ CadRenderer │  │     Scene (Entities)    │  │
│  │  (egui)     │  │   (wgpu)    │  │                         │  │
│  └──────┬──────┘  └──────┬──────┘  └───────────┬─────────────┘  │
│         │                │                     │                │
│         ▼                ▼                     ▼                │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                    CollaborationBridge                      ││
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  ││
│  │  │ CrdtSync    │  │ Awareness   │  │  VersionControl     │  ││
│  │  │ (yrs)       │  │ Manager     │  │  (DAG + SQLite)     │  ││
│  │  └──────┬──────┘  └──────┬──────┘  └──────────┬──────────┘  ││
│  └─────────┼────────────────┼────────────────────┼─────────────┘│
│            │                │                    │              │
│            ▼                ▼                    ▼              │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                     NetworkClient                           ││
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  ││
│  │  │ WebSocket   │  │ Protobuf    │  │  Reconnection       │  ││
│  │  │ Connection  │  │ Codec       │  │  Manager            │  ││
│  │  └─────────────┘  └─────────────┘  └─────────────────────┘  ││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
                              │
                              │ WebSocket (wss://)
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                   CollaborationServer                           │
├─────────────────────────────────────────────────────────────────┤
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │ RoomManager │  │ Protobuf    │  │  Persistence            │  │
│  │             │  │ Codec       │  │  (Room State)           │  │
│  └─────────────┘  └─────────────┘  └─────────────────────────┘  │
│                                                                 │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                  Tokio WebSocket Server                     ││
│  │                  (tokio-tungstenite)                        ││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
```

## Components and Interfaces

### 1. NetworkClient (hycad-app-cloud/src/network_client.rs)

```rust
pub struct NetworkClient {
    ws_connection: Option<WebSocketConnection>,
    state: ConnectionState,
    message_queue: VecDeque<CollabMessage>,
    reconnect_manager: ReconnectManager,
}

pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected { room_id: String, user_id: String },
    Reconnecting { attempt: u32 },
}

impl NetworkClient {
    pub async fn connect(&mut self, server_url: &str, room_id: &str, credentials: &Credentials) -> Result<(), NetworkError>;
    pub async fn disconnect(&mut self);
    pub fn send(&mut self, message: CollabMessage) -> Result<(), NetworkError>;
    pub fn poll_messages(&mut self) -> Vec<CollabMessage>;
    pub fn connection_state(&self) -> &ConnectionState;
}
```

### 2. ProtobufCodec (hycad-core-types/src/collab_protocol.rs)

```rust
// 由 prost-build 从 .proto 文件生成
pub mod proto {
    include!(concat!(env!("OUT_DIR"), "/hycad.collab.rs"));
}

pub struct ProtobufCodec;

impl ProtobufCodec {
    pub fn encode(message: &CollabMessage) -> Result<Vec<u8>, EncodeError>;
    pub fn decode(data: &[u8]) -> Result<CollabMessage, DecodeError>;
}

#[derive(Clone, Debug)]
pub enum CollabMessage {
    JoinRoom(JoinRoomMsg),
    LeaveRoom(LeaveRoomMsg),
    SyncStep1(SyncStep1Msg),      // 初始同步请求
    SyncStep2(SyncStep2Msg),      // 初始同步响应
    Update(UpdateMsg),            // CRDT delta update
    Awareness(AwarenessMsg),      // 光标/选区更新
    Heartbeat(HeartbeatMsg),
    Error(ErrorMsg),
}
```

### 3. CrdtSync (hycad-core/src/crdt_sync.rs)

```rust
use yrs::{Doc, Map, Array, Transact, Update};

pub struct CrdtSync {
    doc: Doc,
    entities_map: Map,
    pending_updates: Vec<Update>,
}

impl CrdtSync {
    pub fn new() -> Self;
    pub fn apply_local_change(&mut self, change: EntityChange) -> Update;
    pub fn apply_remote_update(&mut self, update: &[u8]) -> Result<Vec<EntityChange>, CrdtError>;
    pub fn get_full_state(&self) -> Vec<u8>;
    pub fn merge_state(&mut self, state: &[u8]) -> Result<(), CrdtError>;
    pub fn to_scene(&self) -> Scene;
    pub fn from_scene(scene: &Scene) -> Self;
}

pub enum EntityChange {
    Add { id: EntityId, entity: Entity },
    Modify { id: EntityId, entity: Entity },
    Delete { id: EntityId },
}
```

### 4. AwarenessManager (hycad-core/src/awareness.rs)

```rust
pub struct AwarenessManager {
    local_state: LocalAwareness,
    remote_states: HashMap<UserId, RemoteAwareness>,
    color_assigner: ColorAssigner,
}

pub struct LocalAwareness {
    cursor_position: Option<Point2D>,
    selection: HashSet<EntityId>,
}

pub struct RemoteAwareness {
    user_id: UserId,
    user_name: String,
    cursor_position: Option<Point2D>,
    selection: HashSet<EntityId>,
    color: Color,
    last_update: Instant,
}

impl AwarenessManager {
    pub fn update_cursor(&mut self, position: Point2D) -> AwarenessMsg;
    pub fn update_selection(&mut self, selection: HashSet<EntityId>) -> AwarenessMsg;
    pub fn apply_remote(&mut self, msg: AwarenessMsg);
    pub fn get_remote_cursors(&self) -> Vec<&RemoteAwareness>;
    pub fn cleanup_stale(&mut self, timeout: Duration);
}
```

### 5. VersionControl (hycad-commands/src/version_control.rs)

```rust
pub struct VersionControl {
    repository: Repository,
    storage: StorageEngine,
    head: CommitId,
    current_branch: Option<BranchName>,
}

pub struct Repository {
    commits: HashMap<CommitId, Commit>,
    branches: HashMap<BranchName, CommitId>,
}

pub struct Commit {
    id: CommitId,
    parent_ids: Vec<CommitId>,
    timestamp: u64,
    message: String,
    author: String,
    snapshot: SceneSnapshot,
}

impl VersionControl {
    pub fn commit(&mut self, message: &str, scene: &Scene) -> Result<CommitId, VcsError>;
    pub fn checkout(&mut self, commit_id: &CommitId) -> Result<Scene, VcsError>;
    pub fn create_branch(&mut self, name: &str) -> Result<(), VcsError>;
    pub fn switch_branch(&mut self, name: &str) -> Result<Scene, VcsError>;
    pub fn delete_branch(&mut self, name: &str) -> Result<(), VcsError>;
    pub fn get_history(&self) -> Vec<&Commit>;
    pub fn get_branches(&self) -> Vec<(&str, &CommitId)>;
}
```

### 6. StorageEngine (hycad-commands/src/storage_engine.rs)

```rust
pub struct StorageEngine {
    db: rusqlite::Connection,
}

impl StorageEngine {
    pub fn open(path: &Path) -> Result<Self, StorageError>;
    pub fn save_commit(&mut self, commit: &Commit) -> Result<(), StorageError>;
    pub fn load_commit(&self, id: &CommitId) -> Result<Commit, StorageError>;
    pub fn save_branch(&mut self, name: &str, commit_id: &CommitId) -> Result<(), StorageError>;
    pub fn load_branches(&self) -> Result<HashMap<String, CommitId>, StorageError>;
    pub fn save_head(&mut self, commit_id: &CommitId) -> Result<(), StorageError>;
    pub fn load_head(&self) -> Result<CommitId, StorageError>;
}
```

### 7. CollaborationServer (hycad-collaboration-server/src/main.rs)

```rust
pub struct CollaborationServer {
    rooms: Arc<RwLock<HashMap<RoomId, Room>>>,
    config: ServerConfig,
}

pub struct Room {
    id: RoomId,
    doc: Doc,
    clients: HashMap<ClientId, ClientHandle>,
    last_activity: Instant,
}

impl CollaborationServer {
    pub async fn run(config: ServerConfig) -> Result<(), ServerError>;
    async fn handle_connection(&self, ws: WebSocket, room_id: RoomId);
    async fn broadcast(&self, room_id: &RoomId, message: &CollabMessage, exclude: Option<ClientId>);
}
```

## Data Models

### Protobuf Schema (proto/collaboration.proto)

```protobuf
syntax = "proto3";
package hycad.collab;

message JoinRoomMsg {
    string room_id = 1;
    string user_id = 2;
    string user_name = 3;
    string auth_token = 4;
}

message LeaveRoomMsg {
    string user_id = 1;
}

message SyncStep1Msg {
    bytes state_vector = 1;  // Y-Doc state vector
}

message SyncStep2Msg {
    bytes update = 1;        // Y-Doc update
}

message UpdateMsg {
    string user_id = 1;
    bytes update = 2;        // CRDT delta
    uint64 timestamp = 3;
}

message AwarenessMsg {
    string user_id = 1;
    string user_name = 2;
    optional Point2D cursor = 3;
    repeated string selected_ids = 4;
}

message Point2D {
    double x = 1;
    double y = 2;
}

message HeartbeatMsg {
    uint64 timestamp = 1;
}

message ErrorMsg {
    uint32 code = 1;
    string message = 2;
}

message CollabEnvelope {
    oneof payload {
        JoinRoomMsg join_room = 1;
        LeaveRoomMsg leave_room = 2;
        SyncStep1Msg sync_step1 = 3;
        SyncStep2Msg sync_step2 = 4;
        UpdateMsg update = 5;
        AwarenessMsg awareness = 6;
        HeartbeatMsg heartbeat = 7;
        ErrorMsg error = 8;
    }
}
```

### 存储方案：SQLite + Zstd 压缩

经过方案对比分析，选择 **SQLite + Zstd 压缩** 作为版本控制的存储方案：

**选型理由：**
1. **单文件分发** - 用户只需管理一个 `.hcad` 文件，便于备份和分享
2. **高压缩率** - Zstd 对 CAD 数据压缩率可达 70-80%，显著减少文件体积
3. **查询能力** - SQLite 支持复杂查询，便于版本历史检索和分支管理
4. **WASM 兼容** - 可通过 `sql.js` 在浏览器中运行
5. **零配置** - 无需安装数据库服务，嵌入式运行
6. **ACID 保证** - 事务机制确保数据完整性

**依赖配置：**
```toml
[dependencies]
rusqlite = { version = "0.31", features = ["bundled"] }
zstd = "0.13"
bincode = "1.3"
sha2 = "0.10"
```

### SQLite Schema (Version Control)

```sql
-- 版本提交表（优化版）
CREATE TABLE commits (
    id TEXT PRIMARY KEY,              -- SHA-256 hash (64 字符)
    parent_ids TEXT NOT NULL,         -- JSON array: ["abc123", "def456"]
    timestamp INTEGER NOT NULL,       -- Unix timestamp (毫秒)
    message TEXT NOT NULL,
    author TEXT NOT NULL,
    -- Zstd 压缩后的 bincode 序列化 Scene
    snapshot_compressed BLOB NOT NULL,
    -- 增量存储支持
    is_delta BOOLEAN DEFAULT FALSE,   -- 是否为增量快照
    base_commit_id TEXT,              -- 增量基准 Commit ID
    -- 元数据
    uncompressed_size INTEGER,        -- 原始大小（用于预分配）
    entity_count INTEGER              -- 图元数量（用于快速预览）
);

-- 分支表
CREATE TABLE branches (
    name TEXT PRIMARY KEY,
    commit_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (commit_id) REFERENCES commits(id)
);

-- 引用表 (HEAD, MERGE_HEAD 等)
CREATE TABLE refs (
    name TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

-- 标签表（可选，用于标记重要版本）
CREATE TABLE tags (
    name TEXT PRIMARY KEY,
    commit_id TEXT NOT NULL,
    message TEXT,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (commit_id) REFERENCES commits(id)
);

-- 索引优化
CREATE INDEX idx_commits_timestamp ON commits(timestamp DESC);
CREATE INDEX idx_commits_base ON commits(base_commit_id) WHERE is_delta = TRUE;
CREATE INDEX idx_branches_updated ON branches(updated_at DESC);
```

### 压缩存储实现

```rust
use zstd::{encode_all, decode_all};
use bincode::{serialize, deserialize};

pub struct CompressedStorage;

impl CompressedStorage {
    /// 压缩并存储 Scene 快照
    pub fn compress_scene(scene: &Scene) -> Result<Vec<u8>, StorageError> {
        let serialized = serialize(scene)?;
        let compressed = encode_all(&serialized[..], 3)?; // 压缩级别 3（平衡速度和压缩率）
        Ok(compressed)
    }
    
    /// 解压并恢复 Scene 快照
    pub fn decompress_scene(data: &[u8]) -> Result<Scene, StorageError> {
        let decompressed = decode_all(data)?;
        let scene: Scene = deserialize(&decompressed)?;
        Ok(scene)
    }
    
    /// 计算增量 Delta（可选优化）
    pub fn compute_delta(base: &Scene, current: &Scene) -> Result<SceneDelta, StorageError> {
        // 比较两个 Scene，生成增量数据
        let added: Vec<Entity> = current.entities.iter()
            .filter(|(id, _)| !base.entities.contains_key(id))
            .map(|(_, e)| e.clone())
            .collect();
        let removed: Vec<EntityId> = base.entities.keys()
            .filter(|id| !current.entities.contains_key(id))
            .cloned()
            .collect();
        let modified: Vec<Entity> = current.entities.iter()
            .filter(|(id, e)| base.entities.get(id).map(|b| b != *e).unwrap_or(false))
            .map(|(_, e)| e.clone())
            .collect();
        
        Ok(SceneDelta { added, removed, modified })
    }
}
```

### 文件格式规范

`.hcad` 文件本质上是一个 SQLite 数据库文件，包含完整的版本历史：

```
document.hcad (SQLite 3 格式)
├── commits 表      - 所有版本快照（Zstd 压缩）
├── branches 表     - 分支引用
├── refs 表         - HEAD 等特殊引用
└── tags 表         - 版本标签（可选）
```

**文件头魔数检测：**
```rust
const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const HYCAD_APP_ID: u32 = 0x48594341; // "HYCA" in hex

pub fn is_hycad_file(path: &Path) -> Result<bool, io::Error> {
    let mut file = File::open(path)?;
    let mut header = [0u8; 16];
    file.read_exact(&mut header)?;
    Ok(&header == SQLITE_MAGIC)
}
```



## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

Based on the prework analysis, the following correctness properties have been identified:

### Property 1: Protobuf Message Round-Trip
*For any* valid CollabMessage, serializing it to Protobuf binary format and then deserializing SHALL produce an equivalent message with identical field values.
**Validates: Requirements 2.4**

### Property 2: Protobuf Size Efficiency
*For any* valid CollabMessage, the Protobuf-encoded size SHALL be at least 30% smaller than the equivalent JSON-encoded size.
**Validates: Requirements 2.1**

### Property 3: Y-Doc State Round-Trip
*For any* valid Y-Doc state, serializing to binary and deserializing SHALL produce an equivalent document with identical entity data.
**Validates: Requirements 3.5**

### Property 4: CRDT Convergence
*For any* two Y-Doc instances that receive the same set of updates (in any order), the final state SHALL be identical (eventual consistency).
**Validates: Requirements 3.3, 10.3**

### Property 5: Local Change Produces Update
*For any* local entity change (add/modify/delete), the CrdtSync SHALL generate a non-empty delta update that, when applied to another Y-Doc, produces the same change.
**Validates: Requirements 3.1, 3.2**

### Property 6: Awareness Broadcast Completeness
*For any* cursor position or selection change, the AwarenessManager SHALL generate an AwarenessMsg containing the complete current state (position and selection).
**Validates: Requirements 4.1, 4.2**

### Property 7: User Color Determinism
*For any* user_id, the ColorAssigner SHALL always return the same color, and different user_ids SHALL receive distinct colors (up to the color palette size).
**Validates: Requirements 4.5**

### Property 8: Commit Hash Uniqueness
*For any* two Commits with different content (scene state, message, timestamp, or parent), the SHA-256 hash SHALL be different.
**Validates: Requirements 5.2**

### Property 9: Commit Parent Linking
*For any* new Commit created when HEAD points to commit C, the new Commit's parent_ids SHALL contain C.
**Validates: Requirements 5.3**

### Property 10: Commit Round-Trip
*For any* valid Commit, serializing (bincode) and deserializing SHALL produce an equivalent Commit with identical hash.
**Validates: Requirements 5.4**

### Property 11: Branch Creation Points to HEAD
*For any* newly created branch, it SHALL point to the same commit as the current HEAD.
**Validates: Requirements 6.1**

### Property 12: Branch Switch Restores State
*For any* branch switch operation, the resulting Scene SHALL be equivalent to the Scene stored in that branch's HEAD commit.
**Validates: Requirements 6.2**

### Property 13: Branch Switch Clears Undo Stack
*For any* branch switch operation, the undo/redo stack SHALL be empty after the switch completes.
**Validates: Requirements 6.3**

### Property 14: Branch Delete Preserves Commits
*For any* branch deletion, all Commits that were reachable from that branch SHALL still exist in the repository.
**Validates: Requirements 6.4**

### Property 15: History Topological Order
*For any* commit history returned by get_history(), if commit A is a parent of commit B, then A SHALL appear before B in the list.
**Validates: Requirements 7.1**

### Property 16: Checkout Restores Scene
*For any* checkout operation to commit C, the resulting Scene SHALL be equivalent to the Scene stored in C.
**Validates: Requirements 7.2**

### Property 17: Repository Persistence Round-Trip
*For any* Repository state, saving to SQLite and loading SHALL produce an equivalent Repository with identical commits, branches, and HEAD.
**Validates: Requirements 8.1, 8.2, 8.5**

### Property 18: Server Room Broadcast
*For any* update message sent by a client in a room, all other clients in the same room SHALL receive the message exactly once.
**Validates: Requirements 9.2, 9.3**

### Property 19: Offline Queue Preservation
*For any* local changes made while offline, the NetworkClient SHALL queue them and send all queued changes upon reconnection.
**Validates: Requirements 10.1, 10.2**

### Property 20: Reconnection Exponential Backoff
*For any* sequence of reconnection attempts, the delay between attempt N and N+1 SHALL be greater than or equal to the delay between N-1 and N (exponential growth), up to 5 attempts.
**Validates: Requirements 1.3**

## Error Handling

### Network Errors
- **ConnectionTimeout**: 连接超时后触发重连机制
- **AuthenticationFailed**: 认证失败后停止重连，显示错误
- **MessageParseError**: 消息解析失败后记录日志，丢弃消息
- **BroadcastFailed**: 广播失败后重试一次，然后记录错误

### CRDT Errors
- **InvalidUpdate**: 无效的 CRDT 更新被拒绝，不影响本地状态
- **MergeConflict**: CRDT 自动解决，无需用户干预

### Version Control Errors
- **CommitNotFound**: 请求的 Commit 不存在，返回错误
- **BranchExists**: 创建已存在的分支，返回错误
- **DetachedHead**: 在 detached HEAD 状态下提交，发出警告

### Storage Errors
- **DatabaseCorrupted**: 检测到损坏，返回错误，不尝试修复
- **DiskFull**: 写入失败，返回错误，保持内存状态

## Testing Strategy

### Unit Testing
- 使用 `#[cfg(test)]` 模块进行单元测试
- 测试各组件的独立功能
- 使用 mock 对象隔离网络依赖

### Property-Based Testing
- 使用 `proptest` 库进行属性测试
- 每个属性测试运行至少 100 次迭代
- 测试标注格式: `**Feature: collaboration-versioning, Property {number}: {property_text}**`

### 测试框架配置
```toml
[dev-dependencies]
proptest = "1.4"
tokio-test = "0.4"
```

### 关键测试文件
- `hycad-core-types/tests/protobuf_properties.rs` - Protobuf 序列化测试
- `hycad-core/tests/crdt_properties.rs` - CRDT 同步测试
- `hycad-commands/tests/version_control_properties.rs` - 版本控制测试
- `hycad-collaboration-server/tests/server_properties.rs` - 服务端测试
