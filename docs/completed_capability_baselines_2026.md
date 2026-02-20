# Completed Capability Baselines (2026-02-20)

> 文档状态：Archived Baseline（任务已闭环，保留可执行约束）
>  
> 作用：把已完成能力沉淀为“后续研发必须遵守”的基线规则，避免重复维护多份完成文档。

## 1. 合并来源（已删除）

- `docs/serialization_architecture_2026.md`
- `docs/text_system_master_plan_2026.md`
- `docs/wasm_performance_diagnosis.md`

## 2. 序列化基线（Serialization）

### 2.1 约束

- 热路径默认走 bytes，不走 JSON 中转。
- 结构化持久化统一使用 `rkyv 0.8.x` 方案，协议互通场景使用 `protobuf/prost`。
- 涉及协作态（CRDT）传输必须保留版本头与兼容策略，不允许“无版本裸数据”。

### 2.2 触发条件（何时必须复核）

- 修改 `hycad-core*` / `hycad-controller` 的持久化结构体。
- 新增跨端（Web/Desktop）同步字段。
- 引入新的远端协作消息类型。

### 2.3 最小验收

- 编译通过：`hycad-core-types`、`hycad-core`、`hycad-commands`。
- 回归通过：同一图纸读写后关键实体无丢失、无字段错位。

## 3. 文本系统基线（Text）

### 3.1 约束

- Atlas 分配失败必须具备退避与恢复机制，禁止单点失败导致文本整体不可见。
- 关键文本路径必须有保底渲染策略（降级可见优先）。
- 字体回退链按语种治理，新增字体策略必须附回退命中验证。

### 3.2 触发条件

- 调整 glyph atlas 管理策略。
- 修改 TEXT/MTEXT 样式解析。
- 引入新字体、SHX 路径或文本导出逻辑。

### 3.3 最小验收

- 关键文本在压力样本中可见性稳定。
- MTEXT/TEXT 样式在基准样本上无回归。

## 4. WASM 渲染调度基线（WASM）

### 4.1 约束

- `pan/zoom/resize` 等输入链路不得直接同步调用 `render()`。
- 渲染调度采用按需 RAF（dirty 驱动），避免 idle 空转。
- 并行策略必须阈值化，禁止小任务并行反噬。

### 4.2 触发条件

- 修改输入事件聚合逻辑。
- 修改渲染循环或缓冲更新策略。
- 调整 worker/threads 路径切换逻辑。

### 4.3 最小验收

- 高频输入场景无明显抖动或帧率崩塌。
- 空闲场景无持续无效 RAF 循环。

## 5. 新需求接入规则

- 新需求必须在以下活跃文档立项，不再在本文件扩展任务：
  - `docs/half_implemented_features_master_plan_2026.md`
  - `docs/unified_frontend_architecture_2026.md`
- 如需突破本基线，必须新增 ADR 并给出回归证据。
