# ZCAD 序列化策略指南（2026 最佳实践）

> **文档版本**：1.0.0  
> **创建时间**：2026-02-08  
> **状态**：Draft（待团队 Review）  
> **关联文档**：`serialization_architecture_review_2026.md`

---

## 1. 目的

本文档定义 ZCAD 项目中序列化格式的选择规则，确保：
- 序列化策略统一、可追溯
- 新功能开发有明确指导
- 性能关键路径使用正确格式
- 减少团队认知负担

---

## 2. 决策规则

### 2.1 格式选择矩阵

| 使用场景 | 推荐格式 | 理由 | 示例代码位置 |
|----------|----------|------|-------------|
| **几何数据存储/快照** | rkyv + zstd | 零拷贝读取、高压缩比 | `storage_engine.rs` |
| **渲染批处理数据** | rkyv | 零拷贝、内存对齐 | `batch_manager.rs` |
| **跨语言网络通信** | Protobuf | 广泛支持、schema 演进 | `collab_protocol.rs` |
| **Rust 内部 IPC** | rkyv | 最高性能 | - |
| **CRDT 实体内容** | rkyv bytes | 性能关键 | `crdt_sync.rs`* |
| **调试日志/诊断输出** | JSON | 可读性 | 各处日志 |
| **配置文件** | TOML/JSON | 人类可编辑 | - |
| **遗留数据读取** | bincode | 向后兼容 | `storage_engine.rs` |

> *注：CRDT 实体目前使用 JSON，待优化（见 `SERIAL-001`）

### 2.2 决策流程图

```
                    ┌─────────────────┐
                    │   新增序列化点   │
                    └────────┬────────┘
                             │
                    ┌────────▼────────┐
                    │ 是否跨语言通信？ │
                    └────────┬────────┘
                             │
              ┌──────────────┴──────────────┐
              │ 是                          │ 否
              ▼                             ▼
     ┌─────────────────┐         ┌─────────────────┐
     │  使用 Protobuf  │         │ 是否性能关键？  │
     └─────────────────┘         └────────┬────────┘
                                          │
                          ┌───────────────┴───────────────┐
                          │ 是                            │ 否
                          ▼                               ▼
                 ┌─────────────────┐           ┌─────────────────┐
                 │   使用 rkyv     │           │ 需要人类可读？  │
                 └─────────────────┘           └────────┬────────┘
                                                        │
                                        ┌───────────────┴───────────────┐
                                        │ 是                            │ 否
                                        ▼                               ▼
                               ┌─────────────────┐           ┌─────────────────┐
                               │   使用 JSON     │           │   使用 rkyv     │
                               └─────────────────┘           └─────────────────┘
```

---

## 3. 格式使用指南

### 3.1 rkyv 使用规范

#### 3.1.1 何时使用

- ✅ 几何数据（Entity、GeometryData）
- ✅ 存储快照（Snapshot、Delta）
- ✅ 渲染批处理数据
- ✅ 高频读取数据结构
- ✅ Rust 内部数据传输

#### 3.1.2 类型定义

```rust
use rkyv::{Archive, Deserialize, Serialize};

#[derive(Debug, Clone, Archive, Serialize, Deserialize)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub struct MyData {
    pub field1: String,
    pub field2: Vec<u8>,
}
```

#### 3.1.3 序列化/反序列化

```rust
// 序列化
let bytes = rkyv::to_bytes::<_, 256>(&data)
    .map_err(|e| SerializeError(e.to_string()))?;

// 反序列化（带校验）
let archived = rkyv::check_archived_root::<MyData>(&bytes)
    .map_err(|e| DeserializeError(e.to_string()))?;
let data: MyData = archived.deserialize(&mut rkyv::Infallible)?;
```

#### 3.1.4 外部输入安全

```rust
// 对外部输入必须做 size 检查
const MAX_EXTERNAL_SIZE: usize = 256 * 1024 * 1024;

fn from_external_bytes(bytes: &[u8]) -> Result<Self, Error> {
    if bytes.len() > MAX_EXTERNAL_SIZE {
        return Err(Error::PayloadTooLarge);
    }
    // 使用 bytecheck 校验
    rkyv::check_archived_root::<Self>(bytes)?;
    // ...
}
```

### 3.2 Protobuf 使用规范

#### 3.2.1 何时使用

- ✅ WebSocket 协作消息
- ✅ 跨语言 API
- ✅ 需要 schema 演进的接口
- ❌ Rust 内部高频路径

#### 3.2.2 Proto 文件规范

```protobuf
syntax = "proto3";
package hycad.domain;

// 消息命名：名词 + Msg/Request/Response
message UserJoinRoomMsg {
    string room_id = 1;    // 使用 snake_case
    string user_id = 2;
}

// 使用 oneof 做消息信封
message Envelope {
    oneof payload {
        UserJoinRoomMsg join = 1;
        UserLeaveRoomMsg leave = 2;
    }
}
```

#### 3.2.3 Schema 演进规则

| 操作 | 安全性 | 说明 |
|------|--------|------|
| 添加新字段 | ✅ 安全 | 旧客户端忽略新字段 |
| 删除字段 | ⚠️ 需谨慎 | 保留字段号，使用 `reserved` |
| 修改字段类型 | ❌ 不安全 | 创建新字段 |
| 修改字段号 | ❌ 不安全 | 禁止 |

```protobuf
message UserMsg {
    reserved 2, 15, 9 to 11;  // 已删除的字段号
    reserved "old_field";      // 已删除的字段名
    
    string user_id = 1;
    string user_name = 3;     // 新增
}
```

### 3.3 JSON 使用规范

#### 3.3.1 允许使用场景

- ✅ 调试日志输出
- ✅ 诊断信息显示
- ✅ 人类可读配置
- ✅ 测试数据文件
- ⚠️ 非热路径的命令序列化（需评估）

#### 3.3.2 禁止使用场景

- ❌ 几何数据序列化
- ❌ 存储层持久化
- ❌ 渲染管线数据
- ❌ CRDT 实体内容（待迁移）
- ❌ 任何 p95 < 10ms 的热路径

#### 3.3.3 代码标记

如果在边缘场景使用 JSON，需要添加注释说明理由：

```rust
// JSON 用于调试输出，非热路径
// 如果性能敏感，考虑迁移到 rkyv
let debug_output = serde_json::to_string_pretty(&data)?;
```

---

## 4. 禁止事项

### 4.1 绝对禁止

| 禁止事项 | 理由 | 替代方案 |
|----------|------|----------|
| 热路径使用 JSON | 性能差 50-100 倍 | rkyv |
| 新增序列化格式（无 review） | 碎片化风险 | 提交架构 review |
| bincode 新写路径 | 仅保留旧数据兼容 | rkyv |
| 自定义二进制格式 | 维护成本高 | 使用标准库 |

### 4.2 需要 Review 的场景

| 场景 | Review 要点 |
|------|-------------|
| 新增 Protobuf 消息 | schema 设计、演进兼容性 |
| 性能敏感场景用 JSON | 必须说明理由并接受限制 |
| 跨模块数据传输 | 选择依据、性能评估 |

---

## 5. 性能基准

### 5.1 2026 序列化性能参考

| 格式 | 序列化 | 反序列化 | 零拷贝访问 | 数据大小 |
|------|--------|----------|-----------|----------|
| rkyv 0.7 | ~100ns | ~50ns | ~2.5ns | 100% |
| rkyv 0.8 | ~80ns | ~40ns | ~1.24ns | 100% |
| Protobuf | ~500ns | ~400ns | N/A | 70-80% |
| JSON | ~2000ns | ~1800ns | N/A | 150-200% |
| bincode | ~300ns | ~200ns | N/A | 90% |

### 5.2 性能检测门禁

对于新增的序列化代码，需要：

1. **热路径评估**：确认调用频率
2. **格式选择依据**：说明为何选择该格式
3. **性能测试**：如是热路径，提供基准测试

---

## 6. Code Review 检查清单

### 6.1 PR 提交者自检

- [ ] 序列化格式选择符合本指南
- [ ] 非标准选择有充分理由说明
- [ ] 外部输入有 size 限制和校验
- [ ] 热路径未使用 JSON
- [ ] 有对应的单元测试

### 6.2 Reviewer 检查项

- [ ] 新增序列化点是否必要？
- [ ] 格式选择是否最优？
- [ ] 是否存在性能隐患？
- [ ] schema 演进是否考虑？
- [ ] 错误处理是否完备？

---

## 7. 迁移指南

### 7.1 从 JSON 迁移到 rkyv

```rust
// Before (JSON)
let json = serde_json::to_string(&data)?;
let data: MyData = serde_json::from_str(&json)?;

// After (rkyv)
let bytes = rkyv::to_bytes::<_, 256>(&data)?;
let archived = rkyv::check_archived_root::<MyData>(&bytes)?;
let data: MyData = archived.deserialize(&mut rkyv::Infallible)?;
```

**注意事项**：
- 类型需要添加 `#[derive(Archive, Serialize, Deserialize)]`
- 外部输入需要添加 `#[archive_attr(derive(bytecheck::CheckBytes))]`
- 迁移后需要验证功能正确性

### 7.2 双写过渡期

如果需要渐进式迁移，可以采用双写策略：

```rust
// 过渡期：同时支持两种格式
fn serialize(data: &MyData, use_rkyv: bool) -> Result<Vec<u8>, Error> {
    if use_rkyv {
        Ok(rkyv::to_bytes::<_, 256>(data)?.to_vec())
    } else {
        Ok(serde_json::to_vec(data)?)
    }
}

fn deserialize(bytes: &[u8], is_rkyv: bool) -> Result<MyData, Error> {
    if is_rkyv {
        let archived = rkyv::check_archived_root::<MyData>(bytes)?;
        Ok(archived.deserialize(&mut rkyv::Infallible)?)
    } else {
        Ok(serde_json::from_slice(bytes)?)
    }
}
```

---

## 8. 常见问题

### Q1: 什么时候用 rkyv vs Protobuf？

**A**: 
- **rkyv**：Rust 内部、性能关键、无需跨语言
- **Protobuf**：跨语言通信、需要 schema 演进保障

### Q2: CRDT 层为什么用 JSON？

**A**: 历史原因，早于 rkyv 架构引入。已识别为性能问题，待迁移（见 SERIAL-001）。

### Q3: 可以用 MessagePack/CBOR 吗？

**A**: 不推荐。当前策略已覆盖所有场景，新增格式会增加碎片化。如有特殊需求，提交架构 review。

### Q4: 如何判断是否"热路径"？

**A**: 满足以下任一条件：
- 每帧调用（60fps = 调用 60次/秒）
- 用户交互响应链路（影响 p95 延迟）
- 大数据量处理（>1MB/次）

---

## 变更历史

| 版本 | 日期 | 作者 | 变更说明 |
|------|------|------|----------|
| 1.0.0 | 2026-02-08 | Architecture Review | 初始版本 |

---

*文档结束*
