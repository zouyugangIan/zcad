# ZCAD 序列化架构评估与优化方案（2026 最佳实践）

> **文档版本**：1.0.0  
> **创建时间**：2026-02-08  
> **最后更新**：2026-02-08  
> **状态**：Active  
> **负责人**：Architecture Team

---

## 目录

1. [执行摘要](#1-执行摘要)
2. [架构现状分析](#2-架构现状分析)
3. [问题清单与根因分析](#3-问题清单与根因分析)
4. [2026 最佳实践对标](#4-2026-最佳实践对标)
5. [任务清单（Tasks）](#5-任务清单tasks)
6. [里程碑与验收门槛](#6-里程碑与验收门槛)
7. [风险与缓解策略](#7-风险与缓解策略)
8. [决策记录（ADR）](#8-决策记录adr)
9. [附录](#9-附录)

---

## 1. 执行摘要

### 1.1 评估背景

本文档是对 ZCAD 云 CAD 系统引入 rkyv 零拷贝架构后，对整体序列化策略的全面评估。核心问题是：

> **rkyv 引入后，Protobuf 是否多余？整个云 CAD 中有没有不符合 2026 最佳实践的地方？**

### 1.2 核心结论

| 问题 | 结论 | 优先级 |
|------|------|--------|
| Protobuf 是否多余？ | **否**。协作通信层需要跨语言兼容性和强 schema 演进能力，Protobuf 仍是正确选择 | - |
| 是否存在架构问题？ | **是**。CRDT 层使用 JSON 序列化实体是严重性能瓶颈，与 rkyv 策略矛盾 | P0 |
| 序列化策略是否统一？ | **否**。当前使用 5 种序列化方案，碎片化严重 | P1 |

### 1.3 关键行动项

1. **P0**：CRDT 层实体序列化从 JSON 迁移到 rkyv
2. **P1**：建立统一序列化策略规范
3. **P1**：评估 rkyv 0.8 升级可行性
4. **P2**：命令序列化统一评估

---

## 2. 架构现状分析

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
│  │  ✅ 正确选择     │    │  ✅ 必要（目前） │    │  ❌ 待优化      │          │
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
│  │  待评估是否需要 │    │  待评估是否需要 │    │  ✅ 兼容必要   │          │
│  └─────────────────┘    └─────────────────┘    └─────────────────┘          │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 2.2 当前使用的序列化格式

| 格式 | 版本 | 用途 | 代码位置 | 状态 |
|------|------|------|----------|------|
| **rkyv** | 0.7 | 几何数据存储/渲染/快照 | `hycad-core-types/src/geometry.rs`, `storage_engine.rs` | ✅ 正确 |
| **Protobuf (prost)** | 0.12 | 协作 WebSocket 通信 | `collab_protocol.rs`, `collaboration.proto` | ✅ 合理 |
| **serde_json** | - | CRDT 实体/命令/选择/文档 | `crdt_sync.rs`, 多个命令文件 | ⚠️ 待优化 |
| **bincode** | 1.3 | 遗留数据兼容读取 | `storage_engine.rs` | ✅ 必要 |
| **zstd** | - | 压缩层 | `storage_engine.rs` | ✅ 正确 |

### 2.3 数据流分析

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
│                                           │                             │
│                                           ▼                             │
│                                    [WebSocket Server]                   │
│                                           │                             │
│                                    Protobuf 编解码                       │
│                                           │                             │
│                                    ▼      ▼      ▼                      │
│                              [Client A] [Client B] [Client C]           │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 3. 问题清单与根因分析

### 3.1 问题 A：CRDT 层使用 serde_json 序列化实体（严重 🔴）

**问题 ID**：`SERIAL-001`  
**严重级别**：P0 - Critical  
**影响范围**：协作性能、实时同步延迟

#### 3.1.1 问题描述

CRDT 同步层在将实体变更存入 Y-Doc 时，使用 `serde_json` 进行序列化和反序列化。

#### 3.1.2 问题代码

文件：`hycad-core/src/crdt_sync.rs`

```rust
// 第 39 行 - 序列化实体为 JSON（性能瓶颈）
let entity_json = serde_json::to_string(entity).unwrap_or_default();
entities.insert(&mut txn, id.to_string(), entity_json);

// 第 95 行 - 每次读取都需要 JSON 解析
if let Ok(entity) = serde_json::from_str::<Entity>(json.as_ref()) {
    result.insert(id, entity);
}

// 第 114 行 - 初始化时也使用 JSON
if let Ok(json) = serde_json::to_string(entity) {
    entities_map.insert(&mut txn, id.to_string(), json);
}
```

#### 3.1.3 根因分析

1. **历史原因**：CRDT 层早于 rkyv 架构引入，当时 JSON 是快速实现的选择
2. **Y-Doc 接口限制**：Y-Doc 的 Map 接口原生支持字符串，需要评估 bytes 支持
3. **缺乏性能基准**：没有 CRDT 操作的性能门禁，问题未被发现

#### 3.1.4 影响分析

| 影响维度 | 说明 |
|----------|------|
| **性能** | JSON 序列化比 rkyv 慢 50-100 倍 |
| **延迟** | 实时协作时每次实体变更都有额外延迟 |
| **一致性** | 与整体 rkyv 零拷贝架构设计矛盾 |
| **维护性** | 两套序列化策略增加认知负担 |

#### 3.1.5 2026 最佳实践对比

| 方面 | 当前实现 | 最佳实践 |
|------|----------|----------|
| 序列化格式 | JSON (serde_json) | rkyv 或 Protobuf bytes |
| 访问时间 | ~1800ns/op | ~1.2ns/op (rkyv) |
| 零拷贝 | ❌ 不支持 | ✅ rkyv 原生支持 |

---

### 3.2 问题 B：序列化策略碎片化（中等 🟡）

**问题 ID**：`SERIAL-002`  
**严重级别**：P1 - Medium  
**影响范围**：维护成本、开发效率

#### 3.2.1 问题描述

项目中使用了 5 种不同的序列化方案，缺乏统一的策略规范。

#### 3.2.2 碎片化详情

| 序列化方案 | 使用位置数 | 是否有文档指导 |
|-----------|-----------|----------------|
| rkyv | 15+ 文件 | ✅ 有 (`rkyv_zero_copy_design.md`) |
| Protobuf | 3 文件 | ⚠️ 仅 proto 定义 |
| serde_json | 50+ 位置 | ❌ 无 |
| bincode | 2 文件 | ✅ 文档说明遗留兼容 |
| zstd | 1 文件 | ✅ 作为压缩层 |

#### 3.2.3 根因分析

1. **缺乏统一策略文档**：没有明确的序列化选择指南
2. **渐进式演进**：不同模块在不同时期开发，各自选择了当时的最优方案
3. **缺乏 Code Review 规则**：新增序列化使用未经评审

---

### 3.3 问题 C：rkyv 版本锁定在 0.7（低 🟢）

**问题 ID**：`SERIAL-003`  
**严重级别**：P2 - Low  
**影响范围**：潜在性能优化、schema 演进能力

#### 3.3.1 问题描述

当前 rkyv 版本锁定在 0.7，而 0.8+ 提供了显著改进。

#### 3.3.2 版本对比

| 特性 | rkyv 0.7 | rkyv 0.8+ |
|------|----------|-----------|
| 访问时间 | ~2.5ns | ~1.24ns |
| Schema 演进 | 弱 | 改进中 |
| no_std 支持 | ✅ | ✅ 增强 |
| API 稳定性 | 稳定 | 部分变更 |

```toml
# 当前版本
rkyv = { version = "0.7", features = ["validation", "uuid"] }

# 潜在升级目标
rkyv = { version = "0.8", features = ["validation", "uuid", "alloc"] }
```

---

### 3.4 问题 D：命令序列化未评估（低 🟢）

**问题 ID**：`SERIAL-004`  
**严重级别**：P2 - Low  
**影响范围**：命令持久化性能

#### 3.4.1 问题描述

多个命令文件统一使用 `serde_json::to_string()` 序列化，未评估是否需要更高性能方案。

#### 3.4.2 涉及文件

- `hycad-commands/src/measurement_commands.rs`
- `hycad-commands/src/dimension_commands.rs`
- `hycad-commands/src/text_commands.rs`
- `hycad-commands/src/view_commands.rs`
- `hycad-commands/src/selection_operations.rs`

#### 3.4.3 评估结论

| 场景 | 频率 | 是否热路径 | 建议 |
|------|------|------------|------|
| 命令 undo/redo 序列化 | 低 | ❌ | 保持 JSON |
| 命令日志/调试 | 低 | ❌ | 保持 JSON |
| 命令网络传输 | 中 | ⚠️ | 需评估 |
| 命令持久化 | 低 | ❌ | 保持 JSON |

---

### 3.5 Protobuf 评估结论

**问题 ID**：`SERIAL-005`  
**评估结论**：Protobuf 目前不多余

#### 3.5.1 保留 Protobuf 的理由

| 理由 | 说明 | 2026 最佳实践依据 |
|------|------|------------------|
| **跨语言兼容** | 协作客户端可能是 Web JS、移动端 | Protobuf 是跨语言二进制协议事实标准 |
| **Schema 演进** | 协作协议需要稳定且可向前/向后兼容 | rkyv 的 schema 演进能力较弱 |
| **网络效率** | 协作消息需要紧凑的二进制格式 | Protobuf 比 JSON 小 30-80% |
| **成熟生态** | 调试工具、测试框架完善 | 2025-2026 仍是主流选择 |

#### 3.5.2 何时可替换 Protobuf

| 条件 | 说明 |
|------|------|
| 所有客户端均为 Rust/WASM | 无跨语言需求 |
| rkyv 0.9+ 提供强 schema 演进 | 待观察 |
| 性能成为协作瓶颈 | 目前不是 |

---

## 4. 2026 最佳实践对标

### 4.1 序列化格式选择矩阵

| 场景 | 推荐格式 | 理由 |
|------|----------|------|
| 本地存储/快照 | rkyv + zstd | 零拷贝读取、高压缩比 |
| GPU 数据传输 | rkyv | 零拷贝、内存对齐 |
| 跨语言网络通信 | Protobuf | 广泛支持、schema 演进 |
| Rust 内部 IPC | rkyv | 最高性能 |
| CRDT 实体同步 | rkyv bytes | 性能关键 |
| 调试/日志 | JSON | 可读性 |

### 4.2 性能基准（2026）

| 格式 | 序列化 | 反序列化 | 零拷贝访问 |
|------|--------|----------|-----------|
| rkyv 0.8 | ~100ns | ~50ns | ~1.24ns |
| FlatBuffers | ~200ns | ~100ns | ~2.49ns |
| Protobuf (prost) | ~500ns | ~400ns | N/A |
| JSON (serde) | ~2000ns | ~1800ns | N/A |
| bincode | ~300ns | ~200ns | N/A |

### 4.3 CRDT 实时协作序列化策略

根据 2025-2026 最佳实践：

1. **CRDT 增量更新**：使用 Protobuf 或 rkyv bytes 传输
2. **实体内容**：使用 rkyv 序列化（零拷贝读取）
3. **协作消息信封**：使用 Protobuf（跨语言兼容）
4. **光标/选区感知**：使用 Protobuf（小消息、频繁更新）

---

## 5. 任务清单（Tasks）

### 5.1 P0 任务（立即执行 - 1 周内）

#### TASK-P0-001：CRDT 实体序列化迁移评估

**任务描述**：评估将 CRDT 层实体序列化从 JSON 迁移到 rkyv 的可行性

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P0-001 |
| **优先级** | P0 - Critical |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |
| **关联问题** | SERIAL-001 |

**子任务**：
- [ ] 评估 Y-Doc Map 接口对 bytes 值的支持
- [ ] 评估 rkyv bytes 存入 Y-Doc 的性能影响
- [ ] 设计 migration 策略（是否需要双写）
- [ ] 编写技术方案文档

**验收标准**：
- [ ] 产出可行性评估报告
- [ ] 明确技术方案选择

---

#### TASK-P0-002：CRDT 实体序列化迁移实现

**任务描述**：实现 CRDT 层实体序列化从 JSON 到 rkyv 的迁移

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P0-002 |
| **优先级** | P0 - Critical |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 8h |
| **依赖任务** | TASK-P0-001 |
| **关联问题** | SERIAL-001 |

**代码变更范围**：
- `hycad-core/src/crdt_sync.rs`
- `hycad-core-types/src/geometry.rs`（如需扩展 rkyv 接口）

**实现方案 A：rkyv bytes 存入 Y-Doc**

```rust
// 修改 apply_local_change
pub fn apply_local_change(&mut self, change: &EntityChange) -> Result<Vec<u8>, CrdtError> {
    let mut txn = self.doc.transact_mut();
    let entities: MapRef = txn.get_or_insert_map("entities");

    match change {
        EntityChange::Add { id, entity } | EntityChange::Modify { id, entity } => {
            // 使用 rkyv 序列化
            let entity_bytes = entity.to_rkyv_bytes()
                .map_err(|e| CrdtError::SerializationError(e.to_string()))?;
            entities.insert(&mut txn, id.to_string(), entity_bytes);
        }
        EntityChange::Delete { id } => {
            entities.remove(&mut txn, &id.to_string());
        }
    }

    Ok(txn.encode_update_v1())
}
```

**实现方案 B：保持 JSON + 标记已知限制**

如果方案 A 技术不可行，则：
- 保持当前 JSON 实现
- 在代码和文档中明确标记为已知性能限制
- 创建后续优化 issue

**验收标准**：
- [ ] CRDT 收敛性测试全部通过
- [ ] 性能基准测试显示提升（如方案 A）
- [ ] 无功能回退

---

#### TASK-P0-003：CRDT 性能基准测试

**任务描述**：建立 CRDT 操作的性能基准测试

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P0-003 |
| **优先级** | P0 - Critical |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |
| **依赖任务** | TASK-P0-002 |
| **关联问题** | SERIAL-001 |

**测试场景**：
- [ ] 单实体添加性能（100k 次）
- [ ] 单实体修改性能（100k 次）
- [ ] 批量实体同步性能（1k/10k/100k 实体）
- [ ] CRDT 收敛延迟测试

**产出物**：
- `scripts/run_crdt_perf_baseline.sh`
- `hycad-core/benches/crdt_sync_bench.rs`

**验收标准**：
- [ ] 基准脚本可重复执行
- [ ] 有明确的性能指标输出
- [ ] 纳入 CI 门禁（可选）

---

### 5.2 P1 任务（短期 - 2 周内）

#### TASK-P1-001：建立统一序列化策略文档

**任务描述**：创建序列化选择指南，规范新功能序列化方案选择

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P1-001 |
| **优先级** | P1 - High |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 2h |
| **关联问题** | SERIAL-002 |

**产出文档**：`docs/serialization_strategy_guide.md`

**文档结构**：
```markdown
# ZCAD 序列化策略指南

## 决策规则
| 场景 | 推荐格式 | 理由 |

## 禁止事项
- ❌ 热路径使用 JSON 序列化
- ❌ 新增序列化格式（无 review）

## Code Review 检查项
- [ ] 序列化选择是否符合指南
- [ ] 是否有性能评估
```

**验收标准**：
- [ ] 文档通过团队 review
- [ ] 包含明确的决策规则
- [ ] 纳入新员工 onboarding 材料

---

#### TASK-P1-002：rkyv 0.8 升级可行性评估

**任务描述**：评估升级 rkyv 到 0.8+ 的可行性和影响

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P1-002 |
| **优先级** | P1 - High |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |
| **关联问题** | SERIAL-003 |

**评估项目**：
- [ ] API 变更影响范围
- [ ] 现有 snapshot 数据兼容性
- [ ] 性能对比测试
- [ ] 依赖冲突检查

**验收标准**：
- [ ] 产出升级评估报告
- [ ] 明确是否升级及时间点

---

#### TASK-P1-003：Protobuf 使用规范文档

**任务描述**：完善 Protobuf 协作协议使用规范

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P1-003 |
| **优先级** | P1 - High |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 2h |
| **关联问题** | SERIAL-005 |

**产出物**：
- `docs/collaboration_protocol_guide.md`
- 更新 `proto/collaboration.proto` 注释

**验收标准**：
- [ ] 文档说明消息类型用途
- [ ] 包含 schema 演进规则
- [ ] 包含错误处理规范

---

#### TASK-P1-004：Selection Controller JSON 评估

**任务描述**：评估 selection.rs 中 JSON 序列化使用场景

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P1-004 |
| **优先级** | P1 - Medium |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 2h |
| **关联问题** | SERIAL-002 |

**代码位置**：`hycad-controller/src/selection.rs`

```rust
// 第 124-130 行
pub fn to_json(&self) -> Result<String, serde_json::Error> {
    serde_json::to_string(self)
}

pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
    serde_json::from_str(json)
}
```

**评估问题**：
- [ ] 该接口调用频率如何？
- [ ] 是否在热路径中？
- [ ] 是否需要迁移到 rkyv？

**验收标准**：
- [ ] 明确 to_json/from_json 使用场景
- [ ] 如是热路径，创建优化任务

---

### 5.3 P2 任务（中期 - 4 周内）

#### TASK-P2-001：命令序列化统一评估

**任务描述**：评估所有命令文件的序列化需求

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P2-001 |
| **优先级** | P2 - Low |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |
| **关联问题** | SERIAL-004 |

**涉及文件**：
- `hycad-commands/src/measurement_commands.rs`
- `hycad-commands/src/dimension_commands.rs`
- `hycad-commands/src/text_commands.rs`
- `hycad-commands/src/view_commands.rs`
- `hycad-commands/src/selection_operations.rs`

**评估维度**：
| 维度 | 问题 |
|------|------|
| 使用频率 | 序列化调用频率如何？ |
| 场景 | 用于持久化/网络/调试？ |
| 性能影响 | 是否影响用户体感？ |

**验收标准**：
- [ ] 产出评估报告
- [ ] 明确哪些命令需要优化

---

#### TASK-P2-002：Document 模型序列化评估

**任务描述**：评估 document.rs 中 JSON 序列化使用

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P2-002 |
| **优先级** | P2 - Low |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 2h |
| **关联问题** | SERIAL-002 |

**代码位置**：`hycad-model/src/document.rs`

```rust
// 第 284 行
serde_json::to_string(&serializable).map_err(DocumentError::from)

// 第 289 行
let serializable: SerializableDocument = serde_json::from_str(json)?;
```

**评估问题**：
- [ ] Document 序列化用于什么场景？
- [ ] 是否需要高性能方案？
- [ ] 与 GeometryStore 的关系？

---

#### TASK-P2-003：rkyv 0.8 升级实施（条件执行）

**任务描述**：如 TASK-P1-002 评估通过，执行 rkyv 升级

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-P2-003 |
| **优先级** | P2 - Low |
| **状态** | 🔵 待评估 |
| **负责人** | TBD |
| **预计工时** | 8h |
| **依赖任务** | TASK-P1-002 |
| **关联问题** | SERIAL-003 |

**执行条件**：TASK-P1-002 评估结论为"可升级"

**升级步骤**：
1. [ ] 创建升级分支
2. [ ] 更新 Cargo.toml 依赖
3. [ ] 修复 API 变更导致的编译错误
4. [ ] 验证现有数据兼容性
5. [ ] 运行完整测试套件
6. [ ] 性能对比测试
7. [ ] 代码 review 和合并

**验收标准**：
- [ ] 所有测试通过
- [ ] 现有 snapshot 数据可读
- [ ] 性能无退化或有提升

---

### 5.4 横切任务（贯穿全程）

#### TASK-X-001：序列化 Lint 规则

**任务描述**：添加 clippy lint 规则，检测热路径中的 JSON 使用

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-X-001 |
| **优先级** | P2 |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |

**实现方式**：
- 自定义 clippy lint 或 CI 脚本
- 标记 `#[allow(json_in_hot_path)]` 白名单

---

#### TASK-X-002：序列化性能监控

**任务描述**：建立序列化操作的性能监控

| 字段 | 值 |
|------|---|
| **任务 ID** | TASK-X-002 |
| **优先级** | P2 |
| **状态** | 🔵 待开始 |
| **负责人** | TBD |
| **预计工时** | 4h |

**监控指标**：
- 序列化耗时 p50/p95/p99
- 反序列化耗时 p50/p95/p99
- 序列化数据大小分布

---

## 6. 里程碑与验收门槛

### 6.1 里程碑定义

| 里程碑 | 时间 | 交付物 | 验收标准 |
|--------|------|--------|----------|
| M1 - 评估完成 | Week 1 | CRDT 迁移方案、策略文档 | 明确技术决策 |
| M2 - P0 完成 | Week 2 | CRDT 优化上线 | 性能提升可测 |
| M3 - P1 完成 | Week 4 | 文档完善、rkyv 评估 | 规范可执行 |
| M4 - P2 完成 | Week 6 | 命令评估、升级执行 | 闭环所有任务 |

### 6.2 强制验收门槛

| 维度 | 门槛 | 验证方式 |
|------|------|----------|
| CRDT 性能 | 实体变更延迟 < 1ms | crdt_sync_bench |
| 功能回退 | 0 | 完整测试套件 |
| 文档覆盖 | 100% 序列化点 | 文档 review |
| 代码覆盖 | 热路径无 JSON | lint 检查 |

---

## 7. 风险与缓解策略

### 7.1 风险矩阵

| 风险 | 概率 | 影响 | 级别 | 缓解策略 |
|------|------|------|------|----------|
| Y-Doc 不支持 bytes 值 | 中 | 高 | 🔴 | 评估后决策，备选方案 B |
| rkyv 0.8 数据不兼容 | 低 | 高 | 🟡 | 先评估后执行，保留 0.7 回退 |
| CRDT 迁移引入 bug | 中 | 高 | 🔴 | 完善测试、灰度发布 |
| 团队资源不足 | 中 | 中 | 🟡 | 优先执行 P0，P2 可延后 |

### 7.2 回退策略

| 场景 | 回退方案 |
|------|----------|
| CRDT rkyv 迁移失败 | 保持 JSON，标记已知限制 |
| rkyv 0.8 升级失败 | 保持 0.7，延后升级 |
| 性能未达预期 | 分析瓶颈，调整方案 |

---

## 8. 决策记录（ADR）

### ADR-001：Protobuf 保留决策

**状态**：已批准  
**日期**：2026-02-08

**背景**：
rkyv 引入后，需要评估 Protobuf 是否冗余。

**决策**：
保留 Protobuf 用于协作通信层。

**理由**：
1. 协作可能需要跨语言客户端支持
2. Protobuf 的 schema 演进能力更强
3. 现有实现成熟，重构成本不值得

**后果**：
- 维护两套序列化方案（rkyv + Protobuf）
- 需要明确各自使用边界

---

### ADR-002：CRDT 实体序列化迁移

**状态**：待评估  
**日期**：2026-02-08

**背景**：
CRDT 层使用 JSON 序列化实体，性能差。

**决策选项**：
- A：迁移到 rkyv bytes
- B：保持 JSON，标记限制

**待评估**：
- Y-Doc 对 bytes 值的支持程度
- rkyv 在 CRDT 场景的性能表现

---

## 9. 附录

### 9.1 参考资料

| 资源 | 链接 |
|------|------|
| rkyv 官方文档 | https://docs.rs/rkyv |
| Protobuf Rust (prost) | https://docs.rs/prost |
| Y-CRDT (yrs) 文档 | https://docs.rs/yrs |
| 2025 序列化基准测试 | https://github.com/djkoloski/rust_serialization_benchmark |

### 9.2 相关文档

| 文档 | 路径 |
|------|------|
| rkyv 零拷贝设计 | `docs/rkyv_zero_copy_design.md` |
| 文本与性能 HUD | `docs/text_glyph_and_perf_hud_2026.md` |
| 协作协议定义 | `proto/collaboration.proto` |

### 9.3 代码位置索引

| 组件 | 路径 | 说明 |
|------|------|------|
| rkyv 几何类型 | `hycad-core-types/src/geometry.rs` | rkyv derive |
| rkyv 存储引擎 | `hycad-commands/src/storage_engine.rs` | rkyv 编解码 |
| Protobuf 协议 | `hycad-core-types/src/collab_protocol.rs` | 消息定义 |
| CRDT 同步 | `hycad-core/src/crdt_sync.rs` | JSON 问题点 |
| 协作服务器 | `hycad-collaboration-server/src/server.rs` | Protobuf 使用 |

### 9.4 术语表

| 术语 | 说明 |
|------|------|
| rkyv | Rust 零拷贝序列化库 |
| Protobuf | Google Protocol Buffers |
| CRDT | Conflict-free Replicated Data Type |
| Y-Doc | Yrs/Yjs 的文档模型 |
| Schema 演进 | 数据格式版本兼容性 |
| 零拷贝 | 直接操作序列化数据无需复制 |

---

## 变更历史

| 版本 | 日期 | 作者 | 变更说明 |
|------|------|------|----------|
| 1.0.0 | 2026-02-08 | Architecture Review | 初始版本 |

---

*文档结束*
