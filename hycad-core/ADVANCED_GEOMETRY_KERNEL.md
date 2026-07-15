# Advanced Geometry Kernel 2026 需求规格 + 可执行 TASKS（Hy-CAD）

版本: `3.0.0`
状态: `Active`
生效日期: `2026-02-20`
适用范围: `hycad-core` 几何内核、几何处理、渲染集成、性能与质量门禁

---

## 1. 文档目的

本文件是 `hycad-core` 高级几何内核的统一执行文档，目标是同时满足：

1. 需求可验证（Requirements are testable）
2. 任务可执行（Tasks are executable）
3. 结果可追溯（Traceability from requirement -> code -> test -> release）

本文件替代“仅能力描述”的文档形态，用于直接驱动需求开发。

---

## 2. 2026 外部最佳实践基线（互联网核对）

> 截止 `2026-02-20`，以下标准/框架用于约束本文档结构和任务规则。

| 基线                           | 2026 相关状态                                             | 本项目采用方式                                                                                                                    |
| ------------------------------ | --------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| ISO/IEC/IEEE 29148:2018        | 2024 复审确认仍为 current；Edition 3 处于 Committee Draft | 采用需求信息项、需求质量属性与追溯要求                                                                                            |
| BCP 14 (RFC 2119 + RFC 8174)   | 仍为 IETF Best Current Practice                           | 用 MUST/SHOULD/MAY 规范需求强度                                                                                                   |
| ISO/IEC 25010:2023             | Edition 2（2023）产品质量模型                             | 用于定义质量需求（性能、可靠性、可维护性等）                                                                                      |
| NIST SP 800-218 (SSDF) + 218A  | 218 为基础；218A（2024）扩展 AI 场景安全开发实践          | 用于把安全活动任务化并纳入 DoD                                                                                                    |
| OWASP ASVS 5.0.0               | 2025-05 稳定发布                                          | 作为应用安全验证检查参考                                                                                                          |
| DORA 2024/2026 指标实践        | 持续维护与更新                                            | 用于工程交付指标（Lead Time、Deployment Frequency、Change Failure Rate、Failed Deployment Recovery Time、Deployment Rework Rate） |
| Google SRE Error Budget Policy | 作为 SLO 执行策略样板                                     | 用于“可靠性优先开关”和发布冻结策略                                                                                                |
| Scrum Guide 2020               | 官方当前版本（2026）                                      | 用于迭代节奏与 backlog 管理（轻量采用）                                                                                           |

---

## 3. 术语与规范语言

### 3.1 术语

- `AGK`: Advanced Geometry Kernel
- `FR`: Functional Requirement（功能需求）
- `NFR`: Non-functional Requirement（质量需求）
- `SSR`: Security & Supply-chain Requirement（安全与供应链需求）
- `OPR`: Operations Requirement（交付/运维需求）

### 3.2 规范语言（BCP14）

本文中的关键字 `MUST`、`MUST NOT`、`SHOULD`、`SHOULD NOT`、`MAY` 在全大写时按 BCP 14（RFC 2119 + RFC 8174）解释。

---

## 4. 当前实现基线（代码事实）

### 4.1 已实现能力（抽样）

- 精度级别与几何计算
  - `hycad-core/src/geometry_kernel.rs`
- 几何处理与缓存
  - `hycad-core/src/geometry_processor.rs`
- 渲染器精度与视图变换触发机制
  - `hycad-core/src/renderer.rs`
- 着色器
  - `hycad-core/src/shaders/ellipse.wgsl`
  - `hycad-core/src/shaders/bezier.wgsl`
  - `hycad-core/src/shaders/circle.wgsl`
  - `hycad-core/src/shaders/line.wgsl`
  - `hycad-core/src/shaders/bspline.wgsl`

### 4.2 已验证测试基线（2026-02-20 执行）

- `cargo test -p hycad-core geometry_kernel -- --nocapture`
  - 结果: `9 passed, 0 failed`
- `cargo test -p hycad-core geometry_processor -- --nocapture`
  - 结果: `7 passed, 0 failed`

### 4.3 明确缺口（代码中存在 TODO）

1. 多类实体在 geometry processor 中仍使用占位输出
   - `hycad-core/src/geometry_processor.rs:180`
   - `hycad-core/src/geometry_processor.rs:196`
2. 多类实体边界框仍使用默认固定框
   - `hycad-core/src/geometry_kernel.rs:580`
   - `hycad-core/src/geometry_kernel.rs:582`

### 4.4 已存在但需闭环验证的行为

- 缩放阈值触发重处理
  - `hycad-core/src/renderer.rs:1910`
  - `hycad-core/src/renderer.rs:1911`
- 精度切换触发几何更新
  - `hycad-core/src/renderer.rs:1942`
  - `hycad-core/src/renderer.rs:1945`

---

## 5. 范围定义

### 5.1 In Scope（本期必须完成）

1. 高级几何内核需求规范化（FR/NFR/SSR/OPR）
2. 关键缺口闭环（占位处理、默认边界框）
3. Spline/B-Spline 端到端链路验真（CPU -> renderer -> shader）
4. 交付工程化（可测、可观测、可回滚）

### 5.2 Out of Scope（本期不承诺）

1. 完整 3D BIM 数据模型
2. 全平台商业级 UI/UX 设计规范
3. 所有历史模块的一次性重构

---

## 6. 目标与成功标准（2026）

### 6.1 业务与工程目标

1. 需求开发进入可预测状态（避免“写了任务但无法执行”）
2. 几何核心路径消除“占位实现”与“默认值掩盖问题”
3. 性能与可靠性进入量化管理（而非主观判断）

### 6.2 成功标准（可量化）

- S1: 所有 `P0` 任务在目标迭代内 `DONE`
- S2: 关键 TODO（两处）归零并有回归测试
- S3: 关键命令门禁稳定通过：`fmt + clippy + test + 关键 benchmark`
- S4: 至少一版发布包具备需求追溯矩阵与变更证据

---

## 7. 需求规格（Requirements Specification）

## 7.1 功能需求（FR）

### FR-AGK-001 实体处理完整性

- 级别: `MUST`
- 描述: 几何处理管线对受支持实体必须返回可消费的有效几何，不得返回“空占位输出”作为最终结果。
- 涉及实体: `Spline/Hatch/Dimension/Insert/ConstructionLine/Ray/Solid/Leader`
- 代码锚点: `hycad-core/src/geometry_processor.rs:188`
- 验证方式: 单元测试 + 集成渲染用例

### FR-AGK-002 边界框正确性

- 级别: `MUST`
- 描述: 所有受支持实体必须提供可用边界框；禁止固定默认边界框充当业务结果。
- 代码锚点: `hycad-core/src/geometry_kernel.rs:572`
- 验证方式: 边界框包含关键点断言 + 空间索引回归测试

### FR-AGK-003 精度链路一致性

- 级别: `MUST`
- 描述: renderer 的精度设置必须一致传播到 geometry processor 与 kernel，并触发预期重处理。
- 代码锚点: `hycad-core/src/renderer.rs:1942`
- 验证方式: API 行为测试 + 缓存失效行为测试

### FR-AGK-004 缩放重处理策略

- 级别: `SHOULD`
- 描述: 缩放变化阈值逻辑应参数化与可测试，默认保留当前策略（小缩放不重建，大缩放重建）。
- 代码锚点: `hycad-core/src/renderer.rs:1910`
- 验证方式: 回归测试（阈值内外行为差异）

### FR-AGK-005 Spline/B-Spline 渲染闭环

- 级别: `MUST`
- 描述: 对 Spline/B-Spline 的 CPU 几何准备与 GPU 渲染链路必须可验证，并提供 fallback 路径。
- 代码锚点:
  - `hycad-core/src/geometry_processor.rs`
  - `hycad-core/src/shaders/bspline.wgsl`
- 验证方式: 渲染金图/几何采样对比测试

### FR-AGK-006 可追溯任务执行

- 级别: `MUST`
- 描述: 每个任务必须映射到至少一个需求、至少一个验证命令与至少一个测试 ID。
- 验证方式: 文档静态检查

## 7.2 质量需求（NFR，参照 ISO/IEC 25010:2023）

### NFR-AGK-001 性能

- 级别: `MUST`
- 描述: 关键路径变更不得造成已建立基线的明显回退。
- 量化: 在同硬件同数据集下，关键 benchmark 回退阈值 `<= 10%`（超过需审批）
- 验证: `cargo bench -p hycad-core` + 对比基线报告

### NFR-AGK-002 精度

- 级别: `MUST`
- 描述: 不同精度模式（Draft/Normal/High/Ultra/Adaptive）行为需可预测且可回归。
- 验证: 数值回归测试集（圆/弧/椭圆/Bézier/Spline）

### NFR-AGK-003 可靠性

- 级别: `SHOULD`
- 描述: 缩放/重建/缓存失效流程不得引入随机性行为。
- 验证: 稳定性回归测试 + 压测复现实验

### NFR-AGK-004 可维护性

- 级别: `MUST`
- 描述: 新增代码必须具备测试与文档锚点；禁止新增无法追踪的隐式行为。
- 验证: PR 检查清单 + 代码审查

### NFR-AGK-005 可观测性

- 级别: `SHOULD`
- 描述: 几何缓存命中率、重建触发次数、渲染退化模式应可观测。
- 验证: 指标日志 + 运行态检查

## 7.3 安全与供应链需求（SSR，参照 SSDF + ASVS）

### SSR-AGK-001 安全开发活动内建

- 级别: `MUST`
- 描述: 关键任务必须包含安全相关检查（依赖、输入、边界、错误处理）。
- 验证: PR 模板含安全项 + 自动化扫描（如适用）

### SSR-AGK-002 依赖风险控制

- 级别: `SHOULD`
- 描述: 升级或新增依赖需记录来源、用途、风险级别与回滚策略。
- 验证: 变更记录 + 审批痕迹

## 7.4 交付与运维需求（OPR，参照 DORA + SRE）

### OPR-AGK-001 DORA 指标采集

- 级别: `SHOULD`
- 描述: 采集并维护 DORA 指标（2026 采用 5 指标口径）：
  - Lead Time for Changes
  - Deployment Frequency
  - Change Failure Rate
  - Failed Deployment Recovery Time
  - Deployment Rework Rate
- 验证: 周报/迭代报告可回溯

### OPR-AGK-002 可靠性预算策略

- 级别: `SHOULD`
- 描述: 引入“错误预算”执行规则；预算耗尽时冻结非紧急功能变更。
- 验证: 发布策略文档 + 事件记录

### OPR-AGK-003 迭代节奏与可承诺范围

- 级别: `MUST`
- 描述: 每迭代只承诺已满足 DoR 的任务，避免不可执行项进入开发。
- 验证: 迭代计划审计

---

## 8. 验证策略（Verification Strategy）

| 需求类型 | 验证方法      | 工具/命令                      | 输出工件     |
| -------- | ------------- | ------------------------------ | ------------ |
| FR       | 单测/集成测试 | `cargo test -p hycad-core ...` | 测试日志     |
| NFR-性能 | 基准测试      | `cargo bench -p hycad-core`    | 基准报告     |
| NFR-精度 | 数值对比      | 自定义回归测试                 | 误差报告     |
| SSR      | 安全检查      | 依赖/规则检查                  | 安全检查记录 |
| OPR      | 指标统计      | CI + 发布记录                  | 迭代指标看板 |

---

## 9. 追溯模型（Traceability Model）

## 9.1 ID 规则

- 需求: `REQ-AGK-XXX`
- 任务: `TASK-AGK-XXX`
- 测试: `TEST-AGK-XXX`
- 变更决策: `ADR-AGK-XXX`
- 缺陷: `BUG-AGK-XXX`

## 9.2 状态机

- `BACKLOG -> READY -> IN_PROGRESS -> BLOCKED -> REVIEW -> DONE`

## 9.3 DoR（Definition of Ready）

任务进入 `READY` 必须满足：

1. 已绑定需求 ID（至少 1 个）
2. 已绑定代码范围（至少 1 个文件）
3. 验收标准可测试（非主观）
4. 已定义验证命令
5. 已定义回滚策略

## 9.4 DoD（Definition of Done）

任务进入 `DONE` 必须满足：

1. 验收标准全部满足
2. 对应测试通过并留证据
3. 文档更新（状态、决策、风险）
4. 未新增游离 TODO/FIXME（若新增必须绑定任务）

---

## 10. 需求映射矩阵（REQ -> CODE -> TEST -> TASK）

| REQ ID      | 需求摘要             | 关键代码路径                                                                  | TEST ID                    | TASK ID      |
| ----------- | -------------------- | ----------------------------------------------------------------------------- | -------------------------- | ------------ |
| REQ-AGK-001 | 实体处理完整性       | `hycad-core/src/geometry_processor.rs`                                        | TEST-AGK-002, TEST-AGK-003 | TASK-AGK-002 |
| REQ-AGK-002 | 边界框正确性         | `hycad-core/src/geometry_kernel.rs`                                           | TEST-AGK-004, TEST-AGK-005 | TASK-AGK-003 |
| REQ-AGK-003 | 精度链路一致性       | `hycad-core/src/renderer.rs`, `hycad-core/src/geometry_processor.rs`          | TEST-AGK-006               | TASK-AGK-004 |
| REQ-AGK-004 | 缩放重处理策略       | `hycad-core/src/renderer.rs`                                                  | TEST-AGK-007               | TASK-AGK-005 |
| REQ-AGK-005 | Spline/B-Spline 闭环 | `hycad-core/src/geometry_processor.rs`, `hycad-core/src/shaders/bspline.wgsl` | TEST-AGK-008, TEST-AGK-009 | TASK-AGK-006 |
| REQ-AGK-006 | 可追溯任务执行       | `hycad-core/ADVANCED_GEOMETRY_KERNEL.md`                                      | TEST-AGK-001               | TASK-AGK-001 |
| REQ-AGK-007 | 性能预算与回归       | `hycad-core/benches/*`                                                        | TEST-AGK-010               | TASK-AGK-007 |
| REQ-AGK-008 | 安全与供应链任务化   | CI/依赖配置                                                                   | TEST-AGK-011               | TASK-AGK-008 |
| REQ-AGK-009 | DORA/SRE 运维闭环    | 发布流程与报告                                                                | TEST-AGK-012               | TASK-AGK-009 |
| REQ-AGK-010 | 文档闭环与示例       | `hycad-core/*.md`                                                             | TEST-AGK-013               | TASK-AGK-010 |

---

## 11. 可执行 TASKS（详细任务卡）

## 11.1 任务总览

| 任务ID       | 名称                         | 优先级 | 估算 | 状态    | 依赖                       |
| ------------ | ---------------------------- | ------ | ---- | ------- | -------------------------- |
| TASK-AGK-001 | 追溯与门禁骨架固化           | P0     | 1d   | READY   | -                          |
| TASK-AGK-002 | 清理实体处理占位逻辑         | P0     | 3d   | READY   | TASK-AGK-001               |
| TASK-AGK-003 | 清理边界框默认值逻辑         | P0     | 3d   | READY   | TASK-AGK-001               |
| TASK-AGK-004 | 精度链路一致性回归           | P1     | 2d   | READY   | TASK-AGK-002               |
| TASK-AGK-005 | 缩放阈值策略参数化           | P1     | 2d   | BACKLOG | TASK-AGK-004               |
| TASK-AGK-006 | Spline/B-Spline 闭环验真     | P0     | 4d   | READY   | TASK-AGK-002, TASK-AGK-003 |
| TASK-AGK-007 | 性能预算与 benchmark 门禁    | P1     | 2d   | BACKLOG | TASK-AGK-002               |
| TASK-AGK-008 | 安全活动纳入 DoD             | P1     | 2d   | BACKLOG | TASK-AGK-001               |
| TASK-AGK-009 | DORA + Error Budget 执行机制 | P2     | 2d   | BACKLOG | TASK-AGK-001               |
| TASK-AGK-010 | 文档引用与开发示例闭环       | P1     | 1d   | READY   | TASK-AGK-001               |

---

### TASK-AGK-001 追溯与门禁骨架固化

- 关联需求: `REQ-AGK-006`
- 输入: 当前文档、现有 CI 配置
- 输出: 统一 ID 规则、DoR/DoD、验证命令模板
- 涉及文件:
  - `hycad-core/ADVANCED_GEOMETRY_KERNEL.md`
  - `.github/workflows/*`（如存在）

执行步骤:

1. 固化 REQ/TASK/TEST/ADR 编号规范。
2. 固化状态机与 DoR/DoD。
3. 固化“每任务至少一条验证命令”规则。

验收标准:

- 文档内可检索到完整编号体系。
- READY 任务均含：依赖、验收标准、命令、回滚策略。

验证命令:

```bash
rg -n "REQ-AGK-|TASK-AGK-|TEST-AGK-|DoR|DoD" hycad-core/ADVANCED_GEOMETRY_KERNEL.md
```

回滚策略:

- 回退到上一版本文档提交。

---

### TASK-AGK-002 清理实体处理占位逻辑

- 关联需求: `REQ-AGK-001`
- 输入: `geometry_processor` 现状（TODO 分支）
- 输出: 各目标实体明确处理策略与测试
- 涉及文件:
  - `hycad-core/src/geometry_processor.rs`
  - `hycad-core/tests/*`（必要时新增）

执行步骤:

1. 将目标实体从占位 `LineStrip` 分支迁移至可用逻辑。
2. 对每类实体补最少 1 个正向测试 + 1 个边界测试。
3. 增加失败场景错误处理（避免 silent fallback）。

验收标准:

- `geometry_processor.rs:196` 的 TODO 被移除。
- 所涉实体均可生成可消费几何。

验证命令:

```bash
rg -n "TODO: Implement processing for these entity types" hycad-core/src/geometry_processor.rs
cargo test -p hycad-core geometry_processor -- --nocapture
```

回滚策略:

- 按实体类型逐项回滚，不做整文件回滚。

---

### TASK-AGK-003 清理边界框默认值逻辑

- 关联需求: `REQ-AGK-002`
- 输入: `geometry_kernel` 默认 bbox 分支
- 输出: 每类实体可用 bbox 算法（精确或保守）
- 涉及文件:
  - `hycad-core/src/geometry_kernel.rs`
  - `hycad-core/tests/*`

执行步骤:

1. 删除固定 `BoundingBox(0,0)-(100,100)` 返回路径。
2. 为目标实体实现可证明边界框（含保守边界策略）。
3. 增加包含关键点断言测试。

验收标准:

- `geometry_kernel.rs:580` TODO 移除。
- 空间索引与裁剪流程无回归。

验证命令:

```bash
rg -n "TODO: Implement precise bounding box for these entity types" hycad-core/src/geometry_kernel.rs
cargo test -p hycad-core geometry_kernel -- --nocapture
```

回滚策略:

- 允许按实体粒度回滚新算法，保留通过测试实体。

---

### TASK-AGK-004 精度链路一致性回归

- 关联需求: `REQ-AGK-003`
- 输出: 精度切换一致性测试
- 涉及文件:
  - `hycad-core/src/renderer.rs`
  - `hycad-core/src/geometry_processor.rs`

执行步骤:

1. 验证 `renderer.set_precision` 到 kernel 的传播链。
2. 校验精度切换后缓存行为与重处理行为。
3. 补回归测试。

验收标准:

- 精度切换后，输出几何与缓存行为符合预期。

验证命令:

```bash
cargo test -p hycad-core -- --nocapture
```

---

### TASK-AGK-005 缩放阈值策略参数化

- 关联需求: `REQ-AGK-004`
- 输出: 参数化阈值与行为测试
- 涉及文件:
  - `hycad-core/src/renderer.rs`

执行步骤:

1. 将 `scale_ratio > 1.1` 与相关阈值抽为配置常量。
2. 对阈值内外行为补测试。
3. 增加策略说明注释与文档同步。

验收标准:

- 缩放小变更只更新视图。
- 缩放大变更触发预期重建。

验证命令:

```bash
rg -n "scale_ratio|pending_zoom_rebuild|pending_tessellation" hycad-core/src/renderer.rs
cargo test -p hycad-core -- --nocapture
```

---

### TASK-AGK-006 Spline/B-Spline 闭环验真

- 关联需求: `REQ-AGK-005`
- 输出: CPU/GPU 一致性报告
- 涉及文件:
  - `hycad-core/src/geometry_processor.rs`
  - `hycad-core/src/renderer.rs`
  - `hycad-core/src/shaders/bspline.wgsl`

执行步骤:

1. 确认 Spline 数据从实体到渲染链可达。
2. 补充采样对比测试（CPU 求值 vs GPU 近似）。
3. 增加 fallback 行为验证。

验收标准:

- Spline 曲线在默认场景可渲染。
- CPU/GPU 误差不超过定义阈值（由测试固定）。

验证命令:

```bash
rg -n "Spline|bspline" hycad-core/src/geometry_processor.rs hycad-core/src/renderer.rs hycad-core/src/shaders/bspline.wgsl
cargo test -p hycad-core nurbs -- --nocapture
```

---

### TASK-AGK-007 性能预算与 benchmark 门禁

- 关联需求: `REQ-AGK-007`
- 输出: benchmark 基线 + 回退阈值
- 涉及文件:
  - `hycad-core/benches/*`
  - CI 配置

执行步骤:

1. 固化标准场景（1k/10k/100k 实体）。
2. 记录首版基线。
3. 配置 `>10%` 回退告警。

验收标准:

- 基线文件可审计。
- CI 可报告性能回退。

验证命令:

```bash
cargo bench -p hycad-core
```

---

### TASK-AGK-008 安全活动纳入 DoD

- 关联需求: `REQ-AGK-008`
- 输出: 安全检查清单与流程
- 涉及文件:
  - PR 模板/CI 配置（按仓库实际）

执行步骤:

1. 增加依赖与输入边界检查项。
2. 将安全检查并入 DoD。
3. 对高风险变更建立审批规则。

验收标准:

- P0/P1 任务关闭前必须有安全检查记录。

验证命令:

```bash
# 按项目实际安全工具替换
cargo test -p hycad-core
```

---

### TASK-AGK-009 DORA + Error Budget 执行机制

- 关联需求: `REQ-AGK-009`
- 输出: 迭代级指标报表模板与冻结规则
- 涉及文件:
  - 发布流程文档
  - 迭代报告模板

执行步骤:

1. 定义 DORA 指标采集口径（5 指标）。
2. 定义错误预算耗尽时的冻结规则。
3. 在迭代复盘中固定输出。

验收标准:

- 每迭代有可追溯指标记录。
- 可靠性异常时有明确处置流程。

验证命令:

```bash
# 文档/流程验证为主
rg -n "DORA|Error Budget|冻结" hycad-core/ADVANCED_GEOMETRY_KERNEL.md
```

---

### TASK-AGK-010 文档引用与开发示例闭环

- 关联需求: `REQ-AGK-010`
- 输出: 文档引用可达 + 从需求到代码示例
- 涉及文件:
  - `hycad-core/ADVANCED_GEOMETRY_KERNEL.md`
  - `hycad-core/*.md`

执行步骤:

1. 清理失效引用或补齐文档。
2. 增加“需求 -> 任务 -> 代码 -> 测试 -> 发布”示例。
3. 增加新成员 30 分钟上手流程。

验收标准:

- 文档中无失效关键引用。
- 新成员可按模板发起一个任务分支。

验证命令:

```bash
rg -n "REQ-AGK-|TASK-AGK-|TEST-AGK-" hycad-core/ADVANCED_GEOMETRY_KERNEL.md
```

---

## 12. 迭代执行建议

### Sprint-A（阻断清理，P0）

1. `TASK-AGK-001`
2. `TASK-AGK-002`
3. `TASK-AGK-003`
4. `TASK-AGK-006`（先做可视化最小闭环）

### Sprint-B（一致性与性能）

1. `TASK-AGK-004`
2. `TASK-AGK-005`
3. `TASK-AGK-007`

### Sprint-C（治理与交付）

1. `TASK-AGK-008`
2. `TASK-AGK-009`
3. `TASK-AGK-010`

---

## 13. 风险登记（Risk Register）

| 风险ID    | 描述                            | 概率 | 影响 | 缓解措施                                   |
| --------- | ------------------------------- | ---- | ---- | ------------------------------------------ |
| R-AGK-001 | Spline 闭环牵涉面广，超出估算   | 中   | 高   | 分阶段提交，先 CPU correctness 后 GPU 优化 |
| R-AGK-002 | 边界框策略修改导致裁剪/索引回归 | 中   | 高   | 增加关键场景回归集                         |
| R-AGK-003 | 性能门禁引发 CI 波动            | 中   | 中   | 固定测试机型或统计窗口                     |
| R-AGK-004 | 安全检查流程被绕过              | 低   | 高   | DoD 强制项 + PR 模板阻断                   |

---

## 14. 任务模板（复制即用）

````md
### TASK-AGK-XXX <任务名>

- 状态: BACKLOG|READY|IN_PROGRESS|BLOCKED|REVIEW|DONE
- 关联需求: REQ-AGK-XXX
- 优先级: P0|P1|P2
- 估算: 1d/2d/3d
- 依赖: TASK-AGK-YYY
- 涉及文件:
  - path/a
  - path/b

执行步骤:

1.
2.
3.

验收标准:

-
-

验证命令:

```bash
cargo test -p hycad-core
```

测试ID:

- TEST-AGK-XXX

回滚策略:

-

变更证据:

- PR:
- ADR:
- 日志/报告:
````

---

## 15. 外部参考（互联网来源，2026 核对）

1. ISO/IEC/IEEE 29148:2018（2024 确认 current）  
   https://www.iso.org/standard/72089.html
2. ISO/IEC/IEEE 29148 Edition 3（Committee Draft，under development）  
   https://www.iso.org/standard/94091.html
3. BCP 14（RFC 2119 + RFC 8174）  
   https://www.rfc-editor.org/info/bcp14
4. RFC 2119  
   https://www.rfc-editor.org/info/rfc2119
5. RFC 8174  
   https://www.rfc-editor.org/info/rfc8174
6. ISO/IEC 25010:2023（Product quality model）  
   https://www.iso.org/standard/78176.html
7. NIST SP 800-218 (SSDF) v1.1 final  
   https://csrc.nist.gov/pubs/sp/800/218/final
8. NIST SP 800-218A final  
   https://csrc.nist.gov/pubs/sp/800/218/a/final
9. OWASP ASVS 5.0.0  
   https://github.com/OWASP/ASVS
10. OWASP ASVS 项目页（5.0 发布信息）  
    https://owasp.org/www-project-application-security-verification-standard/migrated_content
11. DORA 2024 Report  
    https://dora.dev/research/2024/dora-report/
12. DORA Metrics Guide（当前指标口径）  
    https://dora.dev/guides/dora-metrics/
13. DORA Four Metrics（历史四指标口径，兼容参考）  
    https://cloud.google.com/blog/products/devops-sre/using-the-four-keys-to-measure-your-devops-performance
14. Google SRE Error Budget Policy 示例  
    https://sre.google/workbook/error-budget-policy/
15. Scrum Guide 官方下载页（2020 为 current official）  
    https://scrumguides.org/download.html

---

## 16. 变更记录

- `2026-02-20`:
  - 将文档升级为“需求规格 + 可执行 TASKS”一体化结构。
  - 引入互联网核对的 2026 基线标准，并映射到本项目需求与任务。
  - 加入代码事实基线、测试基线、风险登记、任务模板、追溯矩阵。
