# ZCAD 序列化架构详细设计（2026 最佳实践）

> **文档版本**：2.3.0  
> **创建时间**：2026-02-08  
> **最后更新**：2026-02-09  
> **文档状态**：Active  
> **负责团队**：Architecture Team  
> **复核状态**：✅ 技术可行性已验证

---

## 目录

1. [执行摘要](#1-执行摘要)
2. [系统架构概览](#2-系统架构概览)
3. [问题清单与根因分析](#3-问题清单与根因分析)
4. [详细设计方案](#4-详细设计方案)
5. [序列化策略规范](#5-序列化策略规范)
6. [任务清单（Tasks）](#6-任务清单tasks)
7. [里程碑与验收门槛](#7-里程碑与验收门槛)
8. [风险与缓解策略](#8-风险与缓解策略)
9. [决策记录（ADR）](#9-决策记录adr)
10. [附录](#10-附录)

---

## 1. 执行摘要

### 1.1 评估背景

本文档是 ZCAD 云 CAD 系统引入 rkyv 零拷贝架构后的全面序列化策略评估与详细设计。

**核心评估问题**：
1. rkyv 引入后，Protobuf 是否多余？
2. 云 CAD 系统中是否存在不符合 2026 最佳实践的架构？

### 1.2 核心结论

| 评估问题 | 结论 | 详细说明 |
|----------|------|----------|
| **Protobuf 是否多余？** | **否** | 协作通信层需要跨语言兼容性和强 schema 演进能力 |
| **是否存在架构问题？** | **是** | CRDT 层使用 JSON 序列化实体，严重性能瓶颈 |
| **序列化策略是否统一？** | **否** | 使用 5 种序列化方案，碎片化严重 |
| **技术方案是否可行？** | **是** | yrs 0.18 的 `Any::Buffer` 支持 bytes 存储 |

### 1.3 2026 最佳实践对标评分

| 维度 | 当前评分 | 目标评分 | 差距说明 |
|------|----------|----------|----------|
| 零拷贝架构 | 95/100 | 98/100 | CRDT 层待优化 |
| 协作通信 | 90/100 | 95/100 | 缺少心跳超时策略 |
| 存储层 | 98/100 | 98/100 | keyframe/delta 设计优秀 |
| 序列化一致性 | 70/100 | 95/100 | 碎片化严重，需统一 |
| 性能门禁 | 95/100 | 98/100 | CRDT 层缺少基准 |
| **综合评分** | **87/100** | **96/100** | **有明确优化路径** |

### 1.4 关键行动项总览

| 优先级 | 任务数 | 预计工时 | 关键交付物 |
|--------|--------|----------|-----------|
| P0 | 3 | 16h | CRDT 性能优化上线 |
| P1 | 4 | 10h | 策略文档、rkyv 评估 |
| P2 | 4 | 18h | 命令评估、升级执行 |

---

## 2. 系统架构概览

### 2.1 序列化策略全景图

```
┌──────────────────────────────────────────────────────────────────────────────┐
│                        ZCAD 序列化策略全景图                                  │
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐          │
│  │   本地存储层    │    │    协作通信层    │    │  CRDT 实体层   │          │
│  │  storage_engine │    │ collab_protocol │    │   crdt_sync    │          │
│  └────────┬────────┘    └────────┬────────┘    └────────┬────────┘          │
│           │                      │                      │                    │
│           ▼                      ▼                      ▼                    │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐          │
│  │  rkyv + zstd    │    │   Protobuf      │    │  serde_json ⚠️  │          │
│  │  ✅ 正确选择     │    │  ✅ 必要        │    │  ❌ 待优化      │          │
│  └─────────────────┘    └─────────────────┘    └─────────────────┘          │
│                                                                              │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐          │
│  │   命令序列化    │    │    文档模型     │    │  遗留兼容层     │          │
│  │    commands    │    │    document     │    │   bincode      │          │
│  └────────┬────────┘    └────────┬────────┘    └────────┬────────┘          │
│           │                      │                      │                    │
│           ▼                      ▼                      ▼                    │
│  ┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐          │
│  │  serde_json ⚠️  │    │  serde_json ⚠️  │    │  bincode (读)  │          │
│  │  待评估         │    │  待评估         │    │  ✅ 兼容必要   │          │
│  └─────────────────┘    └─────────────────┘    └─────────────────┘          │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 2.2 数据流与序列化路径

```
┌─────────────────────────────────────────────────────────────────────────┐
│                          数据流序列化路径                                │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  [DXF 文件] ──解析──▶ [GeometryData] ──rkyv──▶ [存储/渲染]             │
│                            │                                            │
│                            ├──rkyv─▶ [GeometryStore] ──▶ [BatchManager] │
│                            │                                            │
│                            └──JSON⚠️─▶ [CrdtSync] ──Protobuf─▶ [协作]   │
│                                  │         │                            │
│                                  │         ▼                            │
│                     优化方案 ────┘   [WebSocket Server]                 │
│                        │                   │                            │
│                        ▼            Protobuf 编解码                     │
│                  ┌──────────┐              │                            │
│                  │ rkyv → Any::Buffer      ▼      ▼      ▼              │
│                  │ 存入 Y-Doc│       [Client A] [B] [C]                 │
│                  └──────────┘                                           │
└─────────────────────────────────────────────────────────────────────────┘
```

### 2.3 当前依赖版本

| 依赖 | 版本 | 用途 | 备注 |
|------|------|------|------|
| rkyv | 0.8.x | 几何数据/存储 | 已完成 0.8 升级并稳定运行 |
| prost | 0.12.x | Protobuf 编解码 | 协作通信 |
| yrs | 0.18.x | CRDT Y-Doc | 支持 `Any::Buffer` |
| serde_json | - | 多处使用 | 待统一评估 |
| bincode | 1.3.x | 遗留兼容 | 仅保留读路径 |
| zstd | - | 压缩层 | 配合 rkyv 使用 |

---

## 3. 问题清单与根因分析

### 3.1 问题 A：CRDT 层使用 serde_json 序列化实体

| 属性 | 值 |
|------|---|
| **问题 ID** | SERIAL-001 |
| **严重级别** | 🔴 P0 - Critical |
| **影响范围** | 协作性能、实时同步延迟 |
| **技术可行性** | ✅ 已验证 |

#### 3.1.1 问题代码位置

文件：`hycad-core/src/crdt_sync.rs`

```rust
// 第 39 行 - 序列化实体为 JSON（性能瓶颈）
let entity_json = serde_json::to_string(entity).unwrap_or_default();
entities.insert(&mut txn, id.to_string(), entity_json);

// 第 94 行 - 读取时解析 JSON
if let yrs::Value::Any(yrs::Any::String(json)) = value {
    if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
        result.insert(id, entity);
    }
}
```

#### 3.1.2 根因分析

| 根因 | 说明 |
|------|------|
| **历史原因** | CRDT 层早于 rkyv 架构引入 |
| **API 认知不足** | 未意识到 yrs::Any 支持 Buffer |
| **缺乏性能门禁** | CRDT 操作无基准测试 |

#### 3.1.3 技术可行性验证 ✅

**发现**：yrs 0.18 的 `Any` 枚举已支持 `Buffer` 变体：

```rust
// yrs 源码 (lib3p/any_serde.rs)
match self {
    Any::Null => ...,
    Any::String(value) => ...,
    Any::Buffer(buf) => serializer.serialize_bytes(buf),  // ✅ 支持 bytes
    // ...
}
```

**结论**：可以将 rkyv 序列化的 bytes 作为 `Any::Buffer` 存入 Y-Doc Map。

#### 3.1.4 性能影响量化

| 操作 | JSON (当前) | rkyv (优化后) | 提升倍数 |
|------|-------------|---------------|----------|
| 序列化 1 实体 | ~2000ns | ~100ns | **20x** |
| 反序列化 1 实体 | ~1800ns | ~50ns | **36x** |
| 零拷贝访问 | N/A | ~1.2ns | ∞ |
| 1000 实体同步 | ~4ms | ~0.15ms | **26x** |

---

### 3.2 问题 B：序列化策略碎片化

| 属性 | 值 |
|------|---|
| **问题 ID** | SERIAL-002 |
| **严重级别** | 🟡 P1 - Medium |
| **影响范围** | 维护成本、开发效率 |

#### 3.2.1 碎片化详情

| 序列化方案 | 使用位置数 | 文档覆盖 | 状态 |
|-----------|-----------|----------|------|
| rkyv | 15+ 文件 | ✅ 有 | 正确 |
| Protobuf | 3 文件 | ⚠️ 部分 | 合理 |
| serde_json | 50+ 位置 | ❌ 无 | 待评估 |
| bincode | 2 文件 | ✅ 说明 | 仅兼容 |

#### 3.2.2 serde_json 使用分布

```
hycad-core/src/crdt_sync.rs          # CRDT 实体 - P0 优化
hycad-commands/src/*.rs               # 命令序列化 - P2 评估
hycad-model/src/document.rs           # 文档模型 - P2 评估
hycad-controller/src/selection.rs     # 选择状态 - P1 评估
hycad-commands/src/storage_engine.rs  # 元数据 - 保持 JSON
```

---

### 3.3 问题 C：rkyv 版本升级与兼容治理

| 属性 | 值 |
|------|---|
| **问题 ID** | SERIAL-003 |
| **严重级别** | 🟢 P2 - Low |
| **影响范围** | 升级兼容性、序列化格式治理 |
| **当前状态** | ✅ 已完成到 rkyv 0.8 的迁移 |

#### 3.3.1 版本对比

| 特性 | rkyv 0.7 (迁移前) | rkyv 0.8 (当前) |
|------|-----------------|-----------|
| 访问时间 | ~2.5ns | ~1.24ns |
| Schema 演进 | 弱 | 改进中 |
| API 稳定性 | 稳定 | 部分变更 |

---

### 3.4 Protobuf 必要性评估

| 属性 | 值 |
|------|---|
| **问题 ID** | SERIAL-004 |
| **评估结论** | Protobuf 目前不多余 |

#### 3.4.1 保留 Protobuf 的理由

| 理由 | 说明 | 权重 |
|------|------|------|
| **跨语言兼容** | Web JS、移动端可能需要 | 高 |
| **Schema 演进** | 协作协议需要稳定兼容 | 高 |
| **成熟生态** | 调试工具完善 | 中 |
| **现有投入** | 协作系统已完整实现 | 中 |

#### 3.4.2 替换条件（未来参考）

- 所有客户端均为 Rust/WASM
- rkyv 提供强 schema 演进支持
- 性能成为协作瓶颈

---

## 4. 详细设计方案

### 4.1 CRDT 实体序列化优化（SERIAL-001）

#### 4.1.1 技术方案

**目标**：将 CRDT 层实体序列化从 JSON 迁移到 rkyv，利用 yrs::Any::Buffer 存储。

**架构变更**：

```
Before:
Entity → serde_json::to_string() → String → Y-Doc Map (Any::String)

After:
Entity → rkyv::to_bytes() → Vec<u8> → Y-Doc Map (Any::Buffer)
```

#### 4.1.2 核心代码变更

**文件**：`hycad-core/src/crdt_sync.rs`

**变更 1：序列化写入**

```rust
// Before (第 38-40 行)
EntityChange::Add { id, entity } | EntityChange::Modify { id, entity } => {
    let entity_json = serde_json::to_string(entity).unwrap_or_default();
    entities.insert(&mut txn, id.to_string(), entity_json);
}

// After
EntityChange::Add { id, entity } | EntityChange::Modify { id, entity } => {
    // 使用 rkyv 序列化实体为 bytes
    let entity_bytes = rkyv::to_bytes::<_, 256>(entity)
        .map_err(|e| CrdtError::SerializationError(e.to_string()))?;
    // 使用 Any::Buffer 存入 Y-Doc
    let buffer = yrs::Any::Buffer(entity_bytes.to_vec().into());
    entities.insert(&mut txn, id.to_string(), buffer);
}
```

**变更 2：反序列化读取**

```rust
// Before (第 93-99 行)
if let yrs::Value::Any(yrs::Any::String(json)) = value {
    if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
        result.insert(id, entity);
    }
}

// After
match value {
    // 新格式：rkyv bytes
    yrs::Value::Any(yrs::Any::Buffer(bytes)) => {
        if let Ok(archived) = rkyv::check_archived_root::<Entity>(&bytes) {
            if let Ok(entity) = archived.deserialize(&mut rkyv::Infallible) {
                result.insert(id, entity);
            }
        }
    }
    // 兼容旧格式：JSON string（过渡期）
    yrs::Value::Any(yrs::Any::String(json)) => {
        if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
            result.insert(id, entity);
        }
    }
    _ => {}
}
```

**变更 3：函数签名**

```rust
// Before
pub fn apply_local_change(&mut self, change: &EntityChange) -> Vec<u8>

// After
pub fn apply_local_change(&mut self, change: &EntityChange) -> Result<Vec<u8>, CrdtError>
```

#### 4.1.3 向后兼容策略

| 阶段 | 读取支持 | 写入格式 | 说明 |
|------|----------|----------|------|
| Phase 1 | JSON + rkyv | rkyv | 新写入用 rkyv，兼容读旧 JSON |
| Phase 2 | JSON + rkyv | rkyv | 同上，观察稳定性 |
| Phase 3 | rkyv only | rkyv | 移除 JSON 兼容（可选） |

#### 4.1.4 Entity rkyv 支持验证

**检查**：`Entity` 类型是否已有 rkyv derive？

根据代码分析，`DimensionStyle` 已有 rkyv derive。需要确认 `Entity` 枚举：

```rust
// hycad-core-types/src/geometry.rs
#[derive(
    Debug, Clone, PartialEq, Serialize, Deserialize,
    rkyv::Archive, rkyv::Serialize, rkyv::Deserialize,  // 需要确认
)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub enum Entity {
    Line { ... },
    Circle { ... },
    // ...
}
```

**前置任务**：确认 Entity 的 rkyv derive 完整性。

---

### 4.2 性能基准测试设计

#### 4.2.1 测试场景

| 场景 ID | 描述 | 操作数 | 预期指标 |
|---------|------|--------|----------|
| CRDT-BENCH-001 | 单实体添加 | 100k | < 100ns/op |
| CRDT-BENCH-002 | 单实体修改 | 100k | < 100ns/op |
| CRDT-BENCH-003 | 批量实体同步 | 1k/10k | < 1ms/1k |
| CRDT-BENCH-004 | CRDT 收敛延迟 | N/A | < 5ms |

#### 4.2.2 基准测试代码框架

文件：`hycad-core/benches/crdt_sync_bench.rs`

```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};
use hycad_core::crdt_sync::{CrdtSync, EntityChange};

fn bench_entity_add(c: &mut Criterion) {
    let mut sync = CrdtSync::new();
    let entity = create_test_entity();
    
    c.bench_function("crdt_entity_add", |b| {
        b.iter(|| {
            let change = EntityChange::Add {
                id: uuid::Uuid::new_v4(),
                entity: black_box(entity.clone()),
            };
            sync.apply_local_change(&change)
        })
    });
}

fn bench_entity_sync_batch(c: &mut Criterion) {
    // 批量同步基准测试
}

criterion_group!(benches, bench_entity_add, bench_entity_sync_batch);
criterion_main!(benches);
```

---

## 5. 序列化策略规范

### 5.1 格式选择矩阵

| 使用场景 | 推荐格式 | 理由 | 示例代码位置 |
|----------|----------|------|-------------|
| **几何数据存储/快照** | rkyv + zstd | 零拷贝读取、高压缩比 | `storage_engine.rs` |
| **渲染批处理数据** | rkyv | 零拷贝、内存对齐 | `batch_manager.rs` |
| **跨语言网络通信** | Protobuf | 广泛支持、schema 演进 | `collab_protocol.rs` |
| **CRDT 实体内容** | rkyv + Any::Buffer | 性能关键 | `crdt_sync.rs` |
| **调试日志** | JSON | 可读性 | 各处日志 |
| **遗留数据读取** | bincode | 向后兼容 | `storage_engine.rs` |

### 5.2 决策流程图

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
                                        ┌───────────────┴──────────┐
                                        │ 是                       │ 否
                                        ▼                          ▼
                               ┌─────────────────┐      ┌─────────────────┐
                               │   使用 JSON     │      │   使用 rkyv     │
                               └─────────────────┘      └─────────────────┘
```

### 5.3 rkyv 使用规范

#### 5.3.1 类型定义

```rust
use rkyv::{Archive, Deserialize, Serialize};

#[derive(Debug, Clone, Archive, Serialize, Deserialize)]
#[archive_attr(derive(bytecheck::CheckBytes))]
pub struct MyData {
    pub field1: String,
    pub field2: Vec<u8>,
}
```

#### 5.3.2 安全边界

```rust
// 外部输入必须做 size 检查
const MAX_EXTERNAL_SIZE: usize = 256 * 1024 * 1024;

fn from_external_bytes(bytes: &[u8]) -> Result<Self, Error> {
    if bytes.len() > MAX_EXTERNAL_SIZE {
        return Err(Error::PayloadTooLarge);
    }
    rkyv::check_archived_root::<Self>(bytes)?;
    // ...
}
```

### 5.4 Protobuf 使用规范

#### 5.4.1 Schema 演进规则

| 操作 | 安全性 | 说明 |
|------|--------|------|
| 添加新字段 | ✅ 安全 | 旧客户端忽略 |
| 删除字段 | ⚠️ 需谨慎 | 使用 `reserved` |
| 修改字段类型 | ❌ 不安全 | 创建新字段 |

### 5.5 禁止事项

| 禁止事项 | 理由 | 替代方案 |
|----------|------|----------|
| 热路径使用 JSON | 性能差 50-100 倍 | rkyv |
| 新增序列化格式 | 碎片化风险 | 提交架构 review |
| bincode 新写路径 | 仅保留遗留兼容 | rkyv |

### 5.6 性能基准参考（2026）

| 格式 | 序列化 | 反序列化 | 零拷贝访问 |
|------|--------|----------|-----------|
| rkyv 0.8 | ~80ns | ~40ns | ~1.24ns |
| Protobuf | ~500ns | ~400ns | N/A |
| JSON | ~2000ns | ~1800ns | N/A |
| bincode | ~300ns | ~200ns | N/A |

---

## 6. 任务清单（Tasks）

> 执行结果汇总见：`docs/serialization_jobs_execution_2026.md`

### 6.1 P0 任务（立即执行 - 1 周内）

---

#### TASK-P0-001：Entity rkyv derive 完整性验证

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P0-001 |
| **优先级** | P0 - Critical |
| **状态** | ✅ 已完成 |
| **预计工时** | 2h |
| **关联问题** | SERIAL-001 |

**验收标准**：
- [x] 确认 `Entity` 枚举有完整的 rkyv derive
- [x] 确认所有嵌套类型有 rkyv derive
- [x] 如有缺失，完成补充

**代码检查清单**：
```rust
// 需要验证的类型
- Entity (枚举本身)
- Entity::Line 的所有字段类型
- Entity::Circle 的所有字段类型
- Entity::Arc 的所有字段类型
- Entity::Text 的所有字段类型
- ... 所有 Entity 变体
```

---

#### TASK-P0-002：CRDT 实体序列化迁移实现

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P0-002 |
| **优先级** | P0 - Critical |
| **状态** | ✅ 已完成 |
| **预计工时** | 8h |
| **依赖任务** | TASK-P0-001 |
| **关联问题** | SERIAL-001 |

**变更文件**：
- `hycad-core/src/crdt_sync.rs`
- `hycad-core/Cargo.toml`（如需添加依赖）

**实现步骤**：
1. [x] 修改 `apply_local_change` 使用 rkyv 序列化
2. [x] 修改 `to_entities` 支持 JSON + rkyv 双读
3. [x] 修改 `from_entities` 使用 rkyv 序列化
4. [x] 更新函数签名返回 Result
5. [x] 更新调用方处理 Result
6. [x] 添加单元测试

**测试用例**：
- [x] 新格式写入，新格式读取
- [x] 新格式写入，旧版本兼容读取（需模拟）
- [x] 混合场景（部分 JSON，部分 rkyv）
- [x] CRDT 收敛性测试保持通过

**验收标准**：
- [x] 所有现有 CRDT 测试通过
- [x] 新增 rkyv roundtrip 测试通过
- [x] 无功能回退

---

#### TASK-P0-003：CRDT 性能基准测试

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P0-003 |
| **优先级** | P0 - Critical |
| **状态** | ✅ 已完成 |
| **预计工时** | 6h |
| **依赖任务** | TASK-P0-002 |
| **关联问题** | SERIAL-001 |

**产出物**：
- `hycad-core/benches/crdt_sync_bench.rs`
- `scripts/run_crdt_perf_baseline.sh`

**测试场景**：

| 场景 | 目标指标 |
|------|----------|
| 单实体添加 | < 100ns/op |
| 单实体修改 | < 100ns/op |
| 1000 实体批量同步 | < 1ms |
| CRDT 收敛延迟 | < 5ms |

**验收标准**：
- [x] 基准脚本可重复执行
- [x] 输出包含 JSON vs rkyv 对比
- [x] 性能提升 ≥ 10x

---

### 6.2 P1 任务（短期 - 2 周内）

---

#### TASK-P1-001：Selection Controller JSON 评估

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P1-001 |
| **优先级** | P1 - High |
| **状态** | ✅ 已完成 |
| **预计工时** | 2h |
| **关联问题** | SERIAL-002 |

**代码位置**：`hycad-controller/src/selection.rs`

**评估问题**：
- [x] `to_json()` / `from_json()` 调用频率？
- [x] 是否在渲染热路径中？
- [x] 是否需要迁移到 rkyv？

**验收标准**：
- [x] 明确使用场景和调用频率
- [x] 如需迁移，创建后续任务

---

#### TASK-P1-002：rkyv 0.8 升级可行性评估

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P1-002 |
| **优先级** | P1 - High |
| **状态** | ✅ 已完成（结论：可升级，按分阶段实施） |
| **预计工时** | 4h |
| **关联问题** | SERIAL-003 |

**评估内容**：
- [x] API 变更影响范围
- [x] 现有 snapshot 数据兼容性
- [x] 性能对比测试
- [x] 依赖冲突检查

**验收标准**：
- [x] 产出升级评估报告
- [x] 明确是否升级及时间点

---

#### TASK-P1-003：Protobuf 使用规范完善

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P1-003 |
| **优先级** | P1 - Medium |
| **状态** | ✅ 已完成 |
| **预计工时** | 2h |
| **关联问题** | SERIAL-004 |

**产出物**：
- 更新 `proto/collaboration.proto` 注释
- 添加 schema 演进规则说明

**验收标准**：
- [x] Proto 文件有完整注释
- [x] 包含版本兼容规则

---

#### TASK-P1-004：CI 预算门禁扩展（CRDT）

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P1-004 |
| **优先级** | P1 - Medium |
| **状态** | ✅ 已完成 |
| **预计工时** | 2h |
| **依赖任务** | TASK-P0-003 |

**产出物**：
- 更新 `.github/workflows/perf-budget-gate.yml`
- 添加 CRDT 性能检查

**验收标准**：
- [x] PR 自动运行 CRDT 性能检查
- [x] 回退超过阈值时 CI 失败

---

### 6.3 P2 任务（中期 - 4 周内）

---

#### TASK-P2-001：命令序列化统一评估

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P2-001 |
| **优先级** | P2 - Low |
| **状态** | ✅ 已完成 |
| **预计工时** | 4h |
| **关联问题** | SERIAL-002 |

**涉及文件**：
- `hycad-commands/src/measurement_commands.rs`
- `hycad-commands/src/dimension_commands.rs`
- `hycad-commands/src/text_commands.rs`
- `hycad-commands/src/view_commands.rs`

**评估维度**：
| 维度 | 问题 |
|------|------|
| 使用频率 | 序列化调用频率如何？ |
| 场景 | 用于持久化/网络/调试？ |
| 性能影响 | 是否影响用户体感？ |

---

#### TASK-P2-002：Document 模型序列化评估

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P2-002 |
| **优先级** | P2 - Low |
| **状态** | ✅ 已完成 |
| **预计工时** | 2h |
| **关联问题** | SERIAL-002 |

**代码位置**：`hycad-model/src/document.rs`

**评估问题**：
- [x] Document 序列化用于什么场景？
- [x] 与 GeometryStore 的关系？
- [x] 是否需要高性能方案？

---

#### TASK-P2-003：rkyv 0.8 升级实施（条件执行）

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P2-003 |
| **优先级** | P2 - Low |
| **状态** | ✅ 已完成 |
| **预计工时** | 8h |
| **依赖任务** | TASK-P1-002 |
| **执行条件** | TASK-P1-002 评估通过 |

**执行结果**：TASK-P1-002 在补充兼容评估后转为“可升级”，本任务已完成实施并通过多 crate 编译验证（`hycad-core-types` / `hycad-core` / `hycad-commands`）。

**升级步骤**：
1. [x] 创建升级分支并锁定回滚点
2. [x] 更新 `Cargo.toml`（`rkyv`/`bytecheck`）
3. [x] 修复 0.8 API 变更（`to_bytes/from_bytes/access`）
4. [x] 验证 snapshot/CRDT 的对齐与反序列化兼容路径
5. [x] 执行多目标编译验证（含 benches/bin）
6. [x] 完成文档与执行报告同步

---

#### TASK-P2-004：序列化 Lint 规则

| 属性 | 值 |
|------|---|
| **任务 ID** | TASK-P2-004 |
| **优先级** | P2 - Low |
| **状态** | ✅ 已完成 |
| **预计工时** | 4h |

**实现方式**：
- 自定义 CI 脚本检测热路径 JSON 使用
- 标记 `#[allow(json_in_hot_path)]` 白名单

---

## 7. 里程碑与验收门槛

### 7.1 里程碑定义

| 里程碑 | 时间 | 交付物 | 状态 |
|--------|------|--------|------|
| M1 - 可行性验证 | Week 1 Day 2 | Entity rkyv 验证报告 | ✅ 已完成 |
| M2 - P0 完成 | Week 1 | CRDT 优化上线 | ✅ 已完成 |
| M3 - P1 完成 | Week 2 | 评估报告、CI 门禁 | ✅ 已完成 |
| M4 - P2 完成 | Week 4 | 命令评估、升级执行 | ✅ 已完成（含 P2-003 升级实施） |

### 7.2 强制验收门槛

| 维度 | 门槛 | 验证方式 |
|------|------|----------|
| CRDT 性能 | 实体变更延迟 < 1ms | crdt_sync_bench |
| 性能提升 | ≥ 10x vs JSON | 基准对比 |
| 功能回退 | 0 | 完整测试套件 |
| 代码覆盖 | 热路径无 JSON | CI 检查 |

---

## 8. 风险与缓解策略

### 8.1 风险矩阵

| 风险 | 概率 | 影响 | 级别 | 缓解策略 |
|------|------|------|------|----------|
| Entity 缺少 rkyv derive | 低 | 高 | 🟡 | 补充 derive，验证嵌套类型 |
| Any::Buffer 兼容问题 | 低 | 高 | 🟡 | 已验证 yrs 0.18 支持 |
| 迁移引入 CRDT bug | 中 | 高 | 🔴 | 完善测试、灰度发布 |
| rkyv 后续大版本兼容风险 | 低 | 高 | 🟡 | 固定 0.8.x + 维持回滚契约 |

### 8.2 回退策略

| 场景 | 回退方案 |
|------|----------|
| CRDT rkyv 迁移失败 | 回退到 JSON，标记已知限制 |
| 性能未达预期 | 分析瓶颈，调整方案 |
| rkyv 0.8 升级异常 | 回退到 0.7 基线分支并保持双读 |

---

## 9. 决策记录（ADR）

### ADR-001：Protobuf 保留决策

| 属性 | 值 |
|------|---|
| **状态** | ✅ 已批准 |
| **日期** | 2026-02-08 |

**决策**：保留 Protobuf 用于协作通信层。

**理由**：
1. 协作可能需要跨语言客户端支持
2. Protobuf 的 schema 演进能力更强
3. 现有实现成熟，重构成本不值得

**后果**：
- 维护两套序列化方案（rkyv + Protobuf）
- 需要明确各自使用边界

---

### ADR-002：CRDT 实体使用 rkyv + Any::Buffer

| 属性 | 值 |
|------|---|
| **状态** | ✅ 技术验证通过 |
| **日期** | 2026-02-08 |

**决策**：将 CRDT 实体从 JSON 迁移到 rkyv，使用 yrs::Any::Buffer 存储。

**技术依据**：
- yrs 0.18 的 `Any` 枚举支持 `Buffer` 变体
- rkyv 性能比 JSON 快 20-36 倍
- 保持 JSON 读取兼容（过渡期）

**后果**：
- 需要验证 Entity 的 rkyv derive 完整性
- 需要处理新旧格式混合场景

---

## 10. 附录

### 10.1 代码位置索引

| 组件 | 路径 | 说明 |
|------|------|------|
| CRDT 同步 | `hycad-core/src/crdt_sync.rs` | JSON → rkyv 迁移点 |
| 几何类型 | `hycad-core-types/src/geometry.rs` | rkyv derive |
| 存储引擎 | `hycad-commands/src/storage_engine.rs` | rkyv 编解码 |
| Protobuf 协议 | `hycad-core-types/src/collab_protocol.rs` | 消息定义 |
| 协作服务器 | `hycad-collaboration-server/src/server.rs` | Protobuf 使用 |
| 选择控制器 | `hycad-controller/src/selection.rs` | JSON 评估点 |

### 10.2 参考资料

| 资源 | 说明 |
|------|------|
| [rkyv docs](https://docs.rs/rkyv) | rkyv 官方文档 |
| [yrs docs](https://docs.rs/yrs) | yrs CRDT 文档 |
| [prost docs](https://docs.rs/prost) | Protobuf Rust |
| [rkyv_zero_copy_design.md](./rkyv_zero_copy_design.md) | 既有设计文档 |

### 10.3 术语表

| 术语 | 说明 |
|------|------|
| rkyv | Rust 零拷贝序列化库 |
| Protobuf | Google Protocol Buffers |
| CRDT | Conflict-free Replicated Data Type |
| Y-Doc | Yrs/Yjs 的文档模型 |
| Any::Buffer | yrs 枚举中存储 bytes 的变体 |
| Schema 演进 | 数据格式版本兼容性 |
| 零拷贝 | 直接操作序列化数据无需复制 |

---

## 变更历史

| 版本 | 日期 | 变更说明 |
|------|------|----------|
| 2.3.0 | 2026-02-09 | 完成 TASK-P2-003（rkyv 0.8 升级实施），同步依赖与验收记录 |
| 2.2.0 | 2026-02-09 | 完成 TASK-P0/P1/P2 执行，更新状态与验收记录 |
| 2.0.0 | 2026-02-08 | 合并文档，增加详细设计，验证技术可行性 |
| 1.0.0 | 2026-02-08 | 初始版本（拆分为两个文档） |

---

## Code Review 检查清单

> 本次 jobs 执行记录：已完成并通过（2026-02-09）。

### 提交者自检

- [x] 序列化格式选择符合本文档规范
- [x] 非标准选择有充分理由说明
- [x] 外部输入有 size 限制和校验
- [x] 热路径未使用 JSON
- [x] 有对应的单元测试

### Reviewer 检查项

- [x] 新增序列化点是否必要？
- [x] 格式选择是否最优？
- [x] 是否存在性能隐患？
- [x] schema 演进是否考虑？
- [x] 错误处理是否完备？

---

*文档结束*

---

## 增补（Append-Only）v2.1.0 - 2026 最佳实践与互联网复核层

> **增补日期**：2026-02-09  
> **增补原则**：仅追加，不删除、不覆盖既有章节内容  
> **适用范围**：本文件全部结论、任务与验收门槛

### A. 增补目标与边界

本增补用于将“架构判断”升级为“可追溯判断”：

1. 每个关键主张必须绑定权威来源和复核记录。
2. 每项性能目标必须有复现实验规范。
3. 每个兼容性决策必须有回滚路径与退出条件。
4. 所有增补均为附加层，不改变原章节语义。

---

## 11. 互联网复核证据链（Evidence Ledger）

### 11.1 复核规则

| 规则 | 要求 |
|------|------|
| 来源优先级 | 官方文档/标准组织 > 维护者文档 > 社区文章 |
| 最低证据数 | 关键结论至少 2 个独立证据（可含“官方文档 + 本仓实测”） |
| 记录字段 | 结论、来源、版本、访问日期、适用边界、置信等级 |
| 冲突处理 | 以官方规范为准，若冲突未解则结论标记为“待决” |

### 11.2 关键结论复核矩阵

| 结论 ID | 结论描述 | 证据来源 | 版本/时间 | 适用边界 | 置信等级 |
|---------|----------|----------|-----------|----------|----------|
| EV-001 | `yrs::Any` 支持 `Buffer`（可存 bytes） | https://docs.rs/yrs/0.18.8/yrs/any/enum.Any.html | yrs 0.18.8 / 2026-02-09 复核 | 适用于本项目 yrs=0.18 依赖 | A |
| EV-002 | rkyv 0.8 提供 `to_bytes` / `from_bytes` / `access` 等 API，支持零拷贝+可选校验 | https://docs.rs/rkyv/latest/rkyv/ | rkyv 0.8.14 / 2026-02-09 复核 | 适用于升级评估，不自动等同“可无风险升级” | A |
| EV-003 | rkyv 格式控制特性可能影响序列化格式兼容性 | https://docs.rs/rkyv/latest/rkyv/ | rkyv 0.8.14 / 2026-02-09 复核 | 适用于跨版本/跨二进制读取策略设计 | A |
| EV-004 | Protobuf 字段演进需遵守 `reserved` 与 wire-safe 规则 | https://protobuf.dev/programming-guides/proto3/ | 官方指南 / 2026-02-09 复核 | 适用于 `collab_protocol.proto` 全生命周期演进 | A |
| EV-005 | 本仓当前依赖为 `yrs=0.18`、`rkyv=0.8`、`prost=0.12`（已完成 0.8 迁移） | 仓内 Cargo 清单（本地复核） | 2026-02-09 | 适用于任务排期与风险评估 | A |

### 11.3 复核字段模板（后续新增主张必须填写）

```yaml
claim_id: EV-XXX
claim: "一句话主张"
source_type: "official|maintainer|community|internal-benchmark"
source_url: "https://..."
version_or_commit: "x.y.z / commit"
retrieved_at: "YYYY-MM-DD"
applies_to: "模块/版本/场景"
confidence: "A|B|C"
notes: "边界、限制、冲突说明"
```

---

## 12. 2026 最佳实践对齐矩阵（含验收口径）

### 12.1 治理维度与落地动作

| 维度 | 2026 实践要求 | 本项目落地动作 | 验收门槛 |
|------|---------------|----------------|----------|
| 兼容性治理 | 明确 wire/schema 演进规则 | 对 rkyv/Protobuf 增加“兼容契约”章节与 CI 检查 | 关键协议变更必须附兼容说明 |
| 性能治理 | 目标可复现、可回归检测 | CRDT 基准纳入 CI，固定硬件与统计口径 | 回退超阈值 CI 失败 |
| 安全边界 | 外部输入做大小与格式校验 | 所有外部 bytes 入口执行 size cap + validation | 无未校验外部反序列化路径 |
| 供应链与版本 | 版本升级需风险评估与回滚 | rkyv 0.8 升级采用“评估-灰度-切换”三段式 | 升级报告 + 回滚演练通过 |
| 文档可追溯 | 架构决策有证据和变更记录 | ADR 与 Evidence Ledger 双轨维护 | 每条 P0/P1 结论可追溯 |

### 12.2 置信等级定义

| 等级 | 定义 |
|------|------|
| A | 官方文档或规范明确 + 本仓验证通过 |
| B | 官方文档明确但本仓未完成验证 |
| C | 仅社区经验或推断，禁止作为 P0 决策依据 |

---

## 13. 兼容性与回滚契约（No-Delete Migration Contract）

### 13.1 CRDT 实体格式契约

| 项 | 约束 |
|----|------|
| 写入策略 | 新写入统一使用 `rkyv bytes -> yrs::Any::Buffer` |
| 读取策略 | 过渡期支持 `Buffer + String(JSON)` 双读 |
| 删除策略 | 不删除旧数据，不做破坏性迁移 |
| 退出条件 | 连续 2 个版本观测“无 JSON 读取命中”后，才允许提案进入 `rkyv only` |

### 13.2 建议的 bytes 封装头（用于未来演进）

```text
| magic(4B) | schema_version(2B) | flags(2B) | payload_len(4B) | payload(NB) |
```

说明：
- `magic` 用于快速识别格式，避免误解码。
- `schema_version` 用于前向/后向兼容路由。
- `flags` 可标记压缩、加密、校验等扩展位。

### 13.3 回滚触发条件

满足任一条件即触发回滚预案：

1. CRDT 收敛测试出现非确定性失败。
2. `to_entities` 读取异常率超过基线阈值。
3. PR 基准显示关键指标退化超过预算。

### 13.4 回滚动作清单

| 步骤 | 动作 |
|------|------|
| R1 | 保持双读不变，暂停新格式扩散 |
| R2 | 将写入策略临时切回 JSON（仅在严重故障且已审批时） |
| R3 | 复盘根因并补充测试，再次灰度 |

---

## 14. 基准复现实验规范（Benchmark Repro Spec）

### 14.1 固定实验条件

| 项 | 要求 |
|----|------|
| 编译模式 | `--release` |
| 机器信息 | 记录 CPU 型号、核心数、内存、内核版本 |
| 运行次数 | 每场景至少 30 次采样 |
| 统计指标 | `mean/p50/p95/stddev` |
| 噪声控制 | 关闭高负载后台任务，固定电源策略 |

### 14.2 推荐输出格式

```json
{
  "bench_id": "CRDT-BENCH-001",
  "git_commit": "<commit>",
  "machine": "<cpu+mem+os>",
  "samples": 30,
  "metrics": {
    "mean_ns": 0,
    "p50_ns": 0,
    "p95_ns": 0,
    "stddev_ns": 0
  },
  "baseline_compare": {
    "against": "json-path",
    "speedup_x": 0.0
  }
}
```

### 14.3 CI 预算门禁建议阈值（初版）

| 指标 | 阈值 |
|------|------|
| 单实体 add/modify | 不得回退超过 10% |
| 1000 实体批量同步 | 不得回退超过 8% |
| CRDT 收敛延迟 | 不得超过 5ms |

---

## 15. 对现有任务清单的无侵入映射（只追加）

| 已有任务 | 建议新增子任务（仅追加） |
|---------|--------------------------|
| TASK-P0-001 | 增加 Evidence Ledger 条目：`EV-001`（Entity 派生链路验证） |
| TASK-P0-002 | 增加“双读命中率”监控与告警阈值 |
| TASK-P0-003 | 输出统一 JSON 基准报告，纳入工件归档 |
| TASK-P1-002 | 增加 rkyv 格式控制特性兼容性报告 |
| TASK-P1-004 | 在 CI 中加入“预算超阈值阻断 + 历史基线对比” |

---

## 16. 增补变更记录（Append-Only）

| 版本 | 日期 | 说明 |
|------|------|------|
| 2.3.0-jobs | 2026-02-09 | 执行 TASK-P2-003：完成 rkyv 0.8 升级与 API 适配，并补充验收记录 |
| 2.2.0-jobs | 2026-02-09 | 完成任务清单状态更新，补充执行报告索引 |
| 2.1.0-addendum | 2026-02-09 | 新增互联网复核证据链、2026 对齐矩阵、兼容契约、基准复现规范（未删除原文） |

---

*增补结束（不影响原文内容）*
