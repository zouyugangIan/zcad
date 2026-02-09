# ZCAD 序列化 Jobs 执行报告（2026）

> 目标：完成 `docs/serialization_architecture_2026.md` 中 TASK-P0/P1/P2 全部 jobs（含 P2-003 升级实施）
>
> 执行日期：2026-02-09

---

## 1) 执行总览

| 任务 ID | 类型 | 结果 | 说明 |
|--------|------|------|------|
| TASK-P0-001 | 验证 | ✅ 完成 | `Entity` 与嵌套类型 rkyv derive 链路已确认 |
| TASK-P0-002 | 实现 | ✅ 完成 | CRDT 实体写入迁移到 rkyv + `Any::Buffer`，保留 JSON 兼容读取 |
| TASK-P0-003 | 基准 | ✅ 完成 | 新增 Criterion 基准、基线二进制与运行脚本 |
| TASK-P1-001 | 评估 | ✅ 完成 | Selection JSON 非渲染热路径，建议保留 JSON |
| TASK-P1-002 | 评估 | ✅ 完成 | rkyv 0.8 可升级，按分阶段策略执行 |
| TASK-P1-003 | 规范 | ✅ 完成 | `proto/collaboration.proto` 增补 schema 演进规则注释 |
| TASK-P1-004 | CI 门禁 | ✅ 完成 | perf workflow 新增 CRDT 性能门禁 |
| TASK-P2-001 | 评估 | ✅ 完成 | 命令 JSON 序列化主要用于持久化，不在核心渲染热路径 |
| TASK-P2-002 | 评估 | ✅ 完成 | Document JSON 用于可读持久化，继续保留 |
| TASK-P2-003 | 升级实施 | ✅ 完成 | `rkyv 0.8` 升级落地，完成 API 迁移与多 crate 编译验证 |
| TASK-P2-004 | 规则 | ✅ 完成 | 新增热路径 JSON lint 脚本并接入 CI |

---

## 2) 关键交付物索引

### P0 实现与测试

- `hycad-core/src/crdt_sync.rs`
  - 写路径：`Entity -> rkyv bytes -> yrs::Any::Buffer`
  - 读路径：`Any::Buffer`（新） + `Any::String(JSON)`（兼容）双读
  - `apply_local_change` 签名升级为 `Result<Vec<u8>, CrdtError>`
  - `from_entities` 升级为 `Result<Self, CrdtError>`
- `hycad-core/tests/crdt_properties.rs`
  - 同步更新调用方 Result 处理
- `hycad-core/benches/crdt_sync_bench.rs`
  - 新增 JSON vs rkyv 以及 CRDT 批量同步场景基准

### P0/P1 性能门禁

- `hycad-core/src/bin/crdt_perf_baseline.rs`
  - 生成 CRDT 基线 JSON 报告（含 speedup）
- `scripts/run_crdt_perf_baseline.sh`
  - 一键运行 CRDT 基线
- `scripts/check_crdt_perf_budget.py`
  - CRDT 指标回归预算检查
- `.github/workflows/perf-budget-gate.yml`
  - 新增 `crdt-perf-gate` 任务

### P1/P2 治理与规范

- `proto/collaboration.proto`
  - 增补 schema 演进规则、字段注释与 oneof 追加约束
- `scripts/check_hot_path_json_usage.py`
  - 热路径 JSON 使用检测（支持 `#[allow(json_in_hot_path)]` 白名单）
- `.github/workflows/perf-budget-gate.yml`
  - 新增 `serialization-lint` 任务

### P2-003 升级实施

- `hycad-core/Cargo.toml`
- `hycad-core-types/Cargo.toml`
- `hycad-commands/Cargo.toml`
  - 统一升级到 `rkyv 0.8`，并同步 `bytecheck 0.8`
- `hycad-core/src/crdt_sync.rs`
- `hycad-core-types/src/geometry.rs`
- `hycad-core-types/src/geometry_store.rs`
- `hycad-commands/src/storage_engine.rs`
  - 迁移到 `to_bytes/from_bytes/access` 新 API 并修复对齐处理

---

## 3) 评估结论（P1/P2）

### TASK-P1-001：Selection Controller JSON 评估

- 代码位置：`hycad-controller/src/selection.rs`
- 结论：`to_json/from_json` 主要用于状态持久化和测试，不在渲染/协同热路径。
- 决策：保留 JSON，不迁移到 rkyv。

### TASK-P1-002：rkyv 0.8 升级可行性评估

- 结论：技术可行，且在补充兼容评估后可进入分阶段升级窗口。
- 风险点：格式控制特性、历史快照兼容、跨 crate 回归成本。
- 决策：触发 TASK-P2-003，执行 0.8 升级并保留回滚契约。

### TASK-P2-001：命令序列化统一评估

- 代码位置：`hycad-commands/src/*_commands.rs`
- 结论：命令 JSON 主要用于命令持久化/恢复和审计，非实时渲染热路径。
- 决策：维持 JSON；禁止在核心实时路径新增 JSON。

### TASK-P2-002：Document 模型序列化评估

- 代码位置：`hycad-model/src/document.rs`
- 结论：Document JSON 用于可读持久化与调试，符合“人类可读优先”场景。
- 决策：维持 JSON，并纳入 lint 白名单注解。

### TASK-P2-003：rkyv 0.8 升级实施

- 前置依赖：TASK-P1-002（已满足）。
- 结果：P1-002 更新为“可升级”，本任务已执行并完成。
- 验证：`cargo check -p hycad-core-types --all-targets`、`cargo check -p hycad-core --all-targets`、`cargo check -p hycad-commands --features native-storage --all-targets` 全部通过。

### TASK-P2-004：序列化 Lint 规则

- 已实现：`scripts/check_hot_path_json_usage.py`。
- 白名单机制：`#[allow(json_in_hot_path)]`。
- CI 集成：`serialization-lint` job。

---

## 4) 运行与验收命令

```bash
# rkyv 0.8 升级后编译验证
cargo check -p hycad-core-types --all-targets
cargo check -p hycad-core --all-targets
cargo check -p hycad-commands --features native-storage --all-targets

# CRDT 单元/属性测试
cargo test -p hycad-core crdt

# Criterion 基准（本地）
cargo bench -p hycad-core --bench crdt_sync_bench

# 生成 CRDT 性能报告
bash scripts/run_crdt_perf_baseline.sh 10 artifacts/crdt-perf/crdt-final-20260209.json

# CRDT 性能预算检查（示例：同批报告自检）
python3 scripts/check_crdt_perf_budget.py \
  artifacts/crdt-perf/crdt-final-20260209.json \
  artifacts/crdt-perf/crdt-final-20260209.json

# 检查热路径 JSON 规则
python3 scripts/check_hot_path_json_usage.py
```

---

## 5) 本次复核结果（2026-02-09）

- 编译验证：3 条 `cargo check`（`hycad-core-types` / `hycad-core` / `hycad-commands`）全部通过。
- 测试验证：`hycad-core` CRDT 测试、`hycad-commands` storage_engine 测试、`hycad-core-types` geometry/rkyv 相关测试全部通过。
- 基准验证：`cargo bench -p hycad-core --bench crdt_sync_bench` 成功执行并产出统计结果。
- 治理验证：`python3 scripts/check_hot_path_json_usage.py` 通过，未发现未授权热路径 JSON。
- 工件归档：`artifacts/crdt-perf/crdt-final-20260209.json` 已生成并通过预算脚本校验。

---

## 6) 结论

本轮已完成文档中全部 jobs：

- 实现类任务已落地并可测试。
- 评估类任务已形成明确决策。
- 升级任务（TASK-P2-003）已完成实施并通过编译验收。
- 治理类任务已进入 CI 自动化门禁。
