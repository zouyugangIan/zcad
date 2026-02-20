# ZCAD 半实现功能全量深化计划（2026 最佳实践）

> 文档版本：1.0  
> 创建日期：2026-02-20  
> 文档状态：Active  
> 适用范围：`zcad/` Rust workspace（Web + Desktop + Parser + Core）  
> 目标：把“写到一半/占位/临时 fallback”的功能系统化收敛为可交付能力

---

## 1. 背景与结论

本计划基于当前仓库上下文扫描与代码评估。结论如下：

1. 当前项目已具备较完整的 CAD 核心框架与测试体系，但仍存在多处“功能骨架化实现”。
2. 这些点并非垃圾代码，大部分是设计上预留的能力扩展口。
3. 如果不系统治理，会导致：
   - 用户侧功能预期与实际能力不一致
   - 不同入口语义不一致（Web UI、egui UI、WASM API）
   - 后续迭代容易出现“补一个点，回退另一个点”

本计划将这些缺口统一纳入一个执行模型：`需求 -> 任务 -> 验收 -> 回归`。

---

## 2. 2026 最佳实践原则（本计划采用）

### 2.1 架构原则

1. 单一事实来源（Single Source of Truth）  
   同一能力只保留一套核心实现，其他层只做薄委托。
2. 能力门面与核心解耦  
   `UI/API` 只负责参数/交互，核心语义在 `core/parser/command`。
3. 渐进式交付  
   每个 Epic 按“先可用，再完整，再高性能”的三段式推进。
4. 明确 fallback 语义  
   允许 fallback，但必须可观测、可追踪、可计划替换，不允许静默降级。

### 2.2 质量原则

1. 合同测试优先  
   先冻结行为契约（输入/输出/语义），再做实现扩展。
2. 回归测试分层  
   单元测试、属性测试、集成测试、端到端测试分层覆盖。
3. 功能完成定义（DoD）强约束  
   “有代码”不等于“完成”，必须满足验收条目。
4. 可运维性内建  
   关键路径需要日志、指标、失败可定位信息。

---

## 3. 范围清单（当前已识别半实现点）

> 说明：以下按业务风险分组，不按代码文件分组。

### 3.1 高优先级（直接影响用户功能）

1. 导出能力缺口（DXF/SVG/PDF/PNG）
   - `hycad-app-cloud/src/export_manager.rs:407`
   - `hycad-app-cloud/src/export_manager.rs:657`
2. egui 主窗口核心命令未落地（Save/Undo/Redo/SelectAll/点选）
   - `hycad-ui-egui/src/main_window.rs:28`
   - `hycad-ui-egui/src/main_window.rs:33`
   - `hycad-ui-egui/src/main_window.rs:46`
   - `hycad-ui-egui/src/main_window.rs:51`
   - `hycad-ui-egui/src/main_window.rs:58`
   - `hycad-ui-egui/src/lib.rs:306`
3. Web 命令行历史导航未实现
   - `hycad-app-cloud/index.html:3297`
   - `hycad-app-cloud/index.html:3300`

### 3.2 中优先级（语义不完整/精度不足）

1. 几何处理器对多实体类型为占位实现
   - `hycad-core/src/geometry_processor.rs:196`
2. 包围盒对多实体类型为默认框
   - `hycad-core/src/geometry_kernel.rs:580`
3. Hatch 边界 edge 类型未完整细分（椭圆弧/样条）
   - `hycad-core/src/batch_manager.rs:2006`
   - `hycad-core/src/batch_manager.rs:2009`
4. DXF Insert 属性未解析
   - `hycad-parser/src/dxf_parser.rs:446`

### 3.3 中低优先级（能力保真/扩展口）

1. CRDT 远端更新未返回变更明细
   - `hycad-core/src/crdt_sync.rs:64`
2. NURBS TrimmedSurface 修剪判断未实现
   - `hycad-core/src/nurbs_surface.rs:501`
3. Parser 恢复路径仍偏简化
   - `hycad-parser/src/streaming.rs:274`
   - `hycad-parser/src/error_recovery.rs:501`
4. UI 细节能力未完成（Close Others、Delete 事件语义）
   - `hycad-ui-egui/src/file_tabs.rs:181`
   - `hycad-ui-egui/src/property_panel.rs:179`

---

## 4. 目标状态定义（完成标准）

### 4.1 用户视角

1. 导出功能覆盖主流实体，且行为可预期、错误可解释。
2. Web 与 Desktop 的核心操作语义一致（保存、撤销重做、选择、命令历史）。
3. 几何命中、边界计算、渲染结果在复杂实体上无明显退化。

### 4.2 工程视角

1. 所有“计划内 TODO”要么消失，要么转为可追踪任务编号注释。
2. 每个 Epic 都有对应回归测试集合，并接入现有 CI 门禁。
3. 关键 fallback 都有显式日志字段与指标计数。

---

## 5. 执行路线图（单文档任务拆解）

> 任务编号格式：`UFX-<域>-<序号>`  
> 优先级：`P0/P1/P2`  
> 估算单位：理想人日（Ideal Day）

---

## Epic A：导出能力补全（P0）

### A.1 需求

补齐当前导出链路中未实现实体，消除 silent skip。

### A.2 任务

1. `UFX-EXPORT-001`（P0，2d）  
   定义导出能力矩阵（DXF/SVG/PDF/PNG × 实体类型），生成契约表。  
   产物：`docs/export_capability_matrix_2026.md`（新增）。

2. `UFX-EXPORT-002`（P0，3d）  
   实现 DXF 导出缺失实体最小可用版本（Spline/Dimension/Insert/Leader 等）。  
   代码入口：`hycad-app-cloud/src/export_manager.rs`。  
   要求：不可导出时返回结构化错误，不允许静默跳过。

3. `UFX-EXPORT-003`（P0，2d）  
   实现 SVG 导出对应实体渲染近似策略（含文本、标注、插入块策略定义）。  
   代码入口：`hycad-app-cloud/src/export_manager.rs`。

4. `UFX-EXPORT-004`（P1，2d）  
   将 PDF/PNG 从“最小占位”升级为“实体可见输出”（至少线、圆、弧、文本、填充）。  
   要求：导出文件可被常见查看器正确打开并呈现实体。

5. `UFX-EXPORT-005`（P0，1d）  
   新增导出回归测试（实体覆盖 + 黄金文件 + 错误场景）。

### A.3 验收标准

1. 能力矩阵中 P0 实体覆盖率达到 100%。  
2. `cargo test -p hycad-app-cloud` 中新增导出测试全绿。  
3. 不再出现“TODO: Implement export...”路径。

---

## Epic B：统一 UI 命令语义（P0）

### B.1 需求

Desktop egui 与 Web UI 在核心命令上保持一致能力与反馈。

### B.2 任务

1. `UFX-UI-001`（P0，1d）  
   抽取“统一命令映射层”（Save/Undo/Redo/SelectAll/Delete/Cancel）。  
   输出：命令映射表与事件流图。

2. `UFX-UI-002`（P0，2d）  
   实现 `main_window` 中 Save/SaveAs/Undo/Redo/SelectAll 真正事件派发。  
   入口：`hycad-ui-egui/src/main_window.rs`。

3. `UFX-UI-003`（P0，2d）  
   实现 `UIEvent::MouseDown` 的实体命中与选择联动。  
   入口：`hycad-ui-egui/src/lib.rs`。  
   依赖：选择核心 API。

4. `UFX-UI-004`（P1，1d）  
   实现 File Tabs 的 “Close Others” 与 Property Panel 的 Delete 事件语义闭环。  
   入口：`hycad-ui-egui/src/file_tabs.rs`、`hycad-ui-egui/src/property_panel.rs`。

5. `UFX-UI-005`（P0，1d）  
   Web 命令行补齐 ArrowUp/ArrowDown 历史导航。  
   入口：`hycad-app-cloud/index.html`。

### B.3 验收标准

1. Web/Desktop 对同一命令返回一致 success/failure 语义。  
2. 新增 UI 交互回归测试全部通过。  
3. “TODO: Implement undo/redo/select all/entity selection”等清零。

---

## Epic C：几何处理与包围盒精度补全（P0）

### C.1 需求

消除默认几何/默认包围盒造成的命中与渲染误差。

### C.2 任务

1. `UFX-GEO-001`（P0，2d）  
   为 `geometry_processor` 补齐 Spline/Hatch/Dimension/Insert/Leader 等处理路径。  
   入口：`hycad-core/src/geometry_processor.rs`。

2. `UFX-GEO-002`（P0，2d）  
   为 `geometry_kernel` 补齐上述实体精准 bounding box。  
   入口：`hycad-core/src/geometry_kernel.rs`。

3. `UFX-GEO-003`（P1，1d）  
   为复杂实体增加 property-based 几何一致性测试。  
   要求：与现有 selection/spatial/culling 逻辑联动验证。

### C.3 验收标准

1. 默认框 `(0,0)-(100,100)` 兜底路径移除。  
2. 复杂实体在选择、裁剪、视图定位中误差显著下降（用测试阈值定义）。  
3. 相关属性测试与回归测试通过。

---

## Epic D：Hatch 边界 edge 完整支持（P1）

### D.1 需求

完整支持 Hatch 边界中的椭圆弧边和样条边细分，提升渲染与导出一致性。

### D.2 任务

1. `UFX-HATCH-001`（P1，2d）  
   实现 `HatchEdge::EllipticArc` tessellation。  
   入口：`hycad-core/src/batch_manager.rs`。

2. `UFX-HATCH-002`（P1，2d）  
   实现 `HatchEdge::Spline` tessellation。  
   入口：`hycad-core/src/batch_manager.rs`。

3. `UFX-HATCH-003`（P1，1d）  
   增加 hatch edge 类型覆盖测试与视觉黄金对比。

### D.3 验收标准

1. Hatch 边界所有 edge 类型可渲染。  
2. 与 parser/export 的 hatch 结果语义一致。  
3. 相关 TODO 清零。

---

## Epic E：DXF Insert 属性与块语义补全（P1）

### E.1 需求

解析并保留 INSERT 的属性（attributes），支撑块参照语义完整性。

### E.2 任务

1. `UFX-PARSER-001`（P1，2d）  
   扩展 DXF parser：Insert 属性提取与映射。  
   入口：`hycad-parser/src/dxf_parser.rs`。

2. `UFX-PARSER-002`（P1，1d）  
   更新 core types 序列化与导出链路，确保属性不丢失。

3. `UFX-PARSER-003`（P1，1d）  
   增加 round-trip 测试（parse -> modify -> export -> parse）。

### E.3 验收标准

1. Insert attributes 在解析、编辑、导出链路中可保持。  
2. 回归样本通过并与基线一致。

---

## Epic F：协作 CRDT 变更明细返回（P1）

### F.1 需求

`apply_remote_update` 需要返回精确变更集合，便于 UI/增量渲染/冲突分析。

### F.2 任务

1. `UFX-CRDT-001`（P1，2d）  
   设计 remote update diff 结构（Add/Modify/Delete + metadata）。

2. `UFX-CRDT-002`（P1，2d）  
   实现变更提取逻辑并替换当前 `Ok(vec![])` 占位。

3. `UFX-CRDT-003`（P1，1d）  
   增加协作增量回归测试（并发更新、乱序、重复应用）。

### F.3 验收标准

1. 远端更新后可获得稳定、可复现的变更明细。  
2. 既有协作测试不回退，新增测试全绿。

---

## Epic G：NURBS TrimmedSurface 真正修剪（P2）

### G.1 需求

实现参数域裁剪判定，避免 `is_inside=true` 造成的错误渲染。

### G.2 任务

1. `UFX-NURBS-001`（P2，2d）  
   实现参数域 point-in-loop 判定（outer/inner loops）。

2. `UFX-NURBS-002`（P2，2d）  
   实现 evaluate 与 tessellation 的修剪一致性。

3. `UFX-NURBS-003`（P2，1d）  
   新增 trimming 精度与边界条件测试。

### G.3 验收标准

1. 修剪区域内外点判定正确。  
2. 修剪后几何与期望一致。

---

## Epic H：Parser 恢复路径从占位到可用（P2）

### H.1 需求

把 streaming/error recovery 从“默认返回/默认实体”升级为“可解释、可恢复策略”。

### H.2 任务

1. `UFX-RECOVERY-001`（P2，2d）  
   实现最小 group code 级别恢复（LINE/CIRCLE/ARC）。

2. `UFX-RECOVERY-002`（P2，1d）  
   引入恢复置信度与错误上下文（line/group/entity type）。

3. `UFX-RECOVERY-003`（P2，1d）  
   增加损坏样本回归集与恢复率指标。

### H.3 验收标准

1. 恢复不再依赖默认固定实体。  
2. 错误报告可定位到可修复范围。

---

## 6. 任务执行顺序与依赖

### 6.1 推荐顺序

1. Epic A（导出）  
2. Epic B（UI 命令语义）  
3. Epic C（几何与包围盒）  
4. Epic D（Hatch edge）  
5. Epic E（Insert attributes）  
6. Epic F（CRDT diff）  
7. Epic G（NURBS trim）  
8. Epic H（恢复路径）

### 6.2 关键依赖

1. B 依赖已有 selection/editing 核心统一结果。  
2. D 与 C、A 强耦合（渲染与导出一致性）。  
3. E 与 A 强耦合（解析能力影响导出保真）。  
4. F 对协作 UI 与增量渲染价值最高，建议在 B/C 后进入。

---

## 7. 里程碑（建议）

### M1（两周）

1. 完成 Epic A + B 的 P0 范围。  
2. 形成导出能力矩阵与 UI 命令一致性基线。

### M2（两周）

1. 完成 Epic C + D。  
2. 几何与 hatch 质量显著提升并有测试证明。

### M3（两周）

1. 完成 Epic E + F。  
2. 解析保真与协作可观测性提升。

### M4（两周）

1. 完成 Epic G + H。  
2. 清理剩余占位，实现完整收官。

---

## 8. Definition of Done（统一完成定义）

每个任务必须满足以下条件才可标记完成：

1. 代码实现：无占位分支，无静默跳过。  
2. 测试覆盖：新增或更新对应测试，且通过。  
3. 文档更新：能力矩阵或模块文档同步。  
4. 回归通过：至少 `cargo test -p <affected-crate>` 全绿。  
5. 可观测性：关键失败路径有明确日志/错误信息。

---

## 9. 风险与缓解

### 风险 R1：一次性改动过大导致回归

缓解：按 Epic 切片；每个 Epic 独立合并与回归。

### 风险 R2：跨模块语义不一致

缓解：先写契约测试，再改实现。

### 风险 R3：性能回退

缓解：对热点路径（几何处理、hatch、导出）增加 benchmark 门禁。

### 风险 R4：历史 TODO 反复引入

缓解：CI 增加“新增 TODO 检测”规则（允许带任务编号的 TODO）。

---

## 10. 下一步执行建议（可直接开工）

1. 先创建任务看板（按 Epic A-H 建 8 个泳道）。  
2. 第一轮只做 P0：A + B + C。  
3. 每个子任务合并前必须附带：
   - 变更说明
   - 验收清单勾选
   - 对应测试结果

---

## 11. 附录：当前已识别典型半实现入口

1. `hycad-app-cloud/src/export_manager.rs:407`  
2. `hycad-app-cloud/src/export_manager.rs:657`  
3. `hycad-ui-egui/src/main_window.rs:28`  
4. `hycad-ui-egui/src/main_window.rs:33`  
5. `hycad-ui-egui/src/main_window.rs:46`  
6. `hycad-ui-egui/src/main_window.rs:51`  
7. `hycad-ui-egui/src/main_window.rs:58`  
8. `hycad-ui-egui/src/lib.rs:306`  
9. `hycad-app-cloud/index.html:3297`  
10. `hycad-app-cloud/index.html:3300`  
11. `hycad-core/src/geometry_processor.rs:196`  
12. `hycad-core/src/geometry_kernel.rs:580`  
13. `hycad-core/src/batch_manager.rs:2006`  
14. `hycad-core/src/batch_manager.rs:2009`  
15. `hycad-parser/src/dxf_parser.rs:446`  
16. `hycad-core/src/crdt_sync.rs:64`  
17. `hycad-core/src/nurbs_surface.rs:501`  
18. `hycad-parser/src/streaming.rs:274`  
19. `hycad-parser/src/error_recovery.rs:501`  
20. `hycad-ui-egui/src/file_tabs.rs:181`  
21. `hycad-ui-egui/src/property_panel.rs:179`

---

## 12. 需求拆分为可执行任务（WBS 版本）

### 12.1 拆分口径

1. 每个 WBS 任务都要求“单一责任 + 可独立验收 + 可在 1~3 人日内完成”。
2. 每个 WBS 必须绑定：
   - 输入（代码路径/文档基线）
   - 输出（代码、测试、文档至少两项）
   - 验收（命令或可重复的人工验收步骤）
3. 所有 WBS 默认遵循四段式：`契约/设计 -> 实现 -> 测试 -> 清理/收口`。

### 12.2 任务主表（可直接排期）

| WBS ID | Epic | 任务描述 | 优先级 | 估时 | 依赖 | 核心路径 | 验收命令/方式 | 完成产物 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| WBS-A-01 | A | 冻结导出能力矩阵与错误语义契约 | P0 | 1d | 无 | `docs/export_capability_matrix_2026.md` | 文档评审通过 + `cargo test -p hycad-app-cloud` | 导出能力矩阵 v1 |
| WBS-A-02 | A | 实现 DXF/SVG 缺失实体导出与结构化错误 | P0 | 3d | WBS-A-01 | `hycad-app-cloud/src/export_manager.rs` | `cargo test -p hycad-app-cloud` | DXF/SVG 导出补全 |
| WBS-A-03 | A | 升级 PDF/PNG 导出为实体可见输出 | P1 | 2d | WBS-A-02 | `hycad-app-cloud/src/export_manager.rs` | `cargo test -p hycad-app-cloud` + 人工打开样例文件 | PDF/PNG 最小可用输出 |
| WBS-A-04 | A | 增加黄金样例回归并清理导出 TODO | P0 | 1d | WBS-A-02 | `hycad-app-cloud/src/export_manager.rs` | `cargo test -p hycad-app-cloud` | 导出回归集 + TODO 清零 |
| WBS-B-01 | B | 建立 Web/Desktop 统一命令映射契约 | P0 | 1d | 无 | `hycad-ui-egui/src/main_window.rs`、`hycad-app-cloud/index.html` | 契约文档评审通过 | 命令映射表 + 事件流图 |
| WBS-B-02 | B | 落地 egui Save/Undo/Redo/SelectAll 事件派发 | P0 | 2d | WBS-B-01 | `hycad-ui-egui/src/main_window.rs` | `cargo test -p hycad-ui-egui` | egui 核心命令闭环 |
| WBS-B-03 | B | 落地 MouseDown 命中与选择联动 | P0 | 2d | WBS-B-02、WBS-C-02 | `hycad-ui-egui/src/lib.rs` | `cargo test -p hycad-ui-egui` | 点选选择能力 |
| WBS-B-04 | B | 补齐 Web 历史导航与 UI 边缘语义（Close Others/Delete） | P1 | 2d | WBS-B-01 | `hycad-app-cloud/index.html`、`hycad-ui-egui/src/file_tabs.rs`、`hycad-ui-egui/src/property_panel.rs` | `cargo test -p hycad-ui-egui` + Web 手工回归 | UI 语义一致性补全 |
| WBS-C-01 | C | 补齐 geometry_processor 的复杂实体处理路径 | P0 | 2d | 无 | `hycad-core/src/geometry_processor.rs` | `cargo test -p hycad-core` | 几何处理路径补全 |
| WBS-C-02 | C | 补齐 geometry_kernel 精准包围盒 | P0 | 2d | WBS-C-01 | `hycad-core/src/geometry_kernel.rs` | `cargo test -p hycad-core` | 精准 bounding box |
| WBS-C-03 | C | 建立几何属性测试与性能基线 | P1 | 1d | WBS-C-02 | `hycad-core/src/geometry_processor.rs`、`hycad-core/src/geometry_kernel.rs` | `cargo test -p hycad-core` | property tests + 基线记录 |
| WBS-D-01 | D | 实现 Hatch 椭圆弧边 tessellation | P1 | 2d | WBS-C-01 | `hycad-core/src/batch_manager.rs` | `cargo test -p hycad-core` | EllipticArc 支持 |
| WBS-D-02 | D | 实现 Hatch 样条边 tessellation | P1 | 2d | WBS-D-01 | `hycad-core/src/batch_manager.rs` | `cargo test -p hycad-core` | Spline 支持 |
| WBS-D-03 | D | 建立 Hatch 视觉黄金与回归测试 | P1 | 1d | WBS-D-02 | `hycad-core/src/batch_manager.rs` | `cargo test -p hycad-core` | Hatch 全 edge 回归集 |
| WBS-E-01 | E | 解析 DXF Insert attributes 并映射到模型 | P1 | 2d | 无 | `hycad-parser/src/dxf_parser.rs` | `cargo test -p hycad-parser` | Insert 属性解析 |
| WBS-E-02 | E | 打通 core types 与导出链路属性保真 | P1 | 2d | WBS-E-01、WBS-A-02 | `hycad-core-types`、`hycad-app-cloud/src/export_manager.rs` | `cargo test -p hycad-core-types && cargo test -p hycad-app-cloud` | 属性端到端保留 |
| WBS-E-03 | E | 增加 parse/export round-trip 回归 | P1 | 1d | WBS-E-02 | `hycad-parser`、`hycad-app-cloud` | `cargo test -p hycad-parser && cargo test -p hycad-app-cloud` | round-trip 回归样例 |
| WBS-F-01 | F | 定义 CRDT remote diff 数据结构 | P1 | 1d | 无 | `hycad-core/src/crdt_sync.rs` | `cargo test -p hycad-core` | diff schema v1 |
| WBS-F-02 | F | 实现 `apply_remote_update` 变更明细提取 | P1 | 2d | WBS-F-01 | `hycad-core/src/crdt_sync.rs` | `cargo test -p hycad-core` | 非空稳定 diff 输出 |
| WBS-F-03 | F | 增加并发/乱序/重复应用回归 | P1 | 1d | WBS-F-02 | `hycad-core/src/crdt_sync.rs` | `cargo test -p hycad-core` | 协作确定性回归集 |
| WBS-G-01 | G | 实现 TrimmedSurface 点在环内判定 | P2 | 2d | 无 | `hycad-core/src/nurbs_surface.rs` | `cargo test -p hycad-core` | trimming classifier |
| WBS-G-02 | G | 实现 evaluate/tessellation 与 trimming 一致性 | P2 | 2d | WBS-G-01 | `hycad-core/src/nurbs_surface.rs` | `cargo test -p hycad-core` | 修剪一致性实现 |
| WBS-G-03 | G | 增加 trimming 精度与边界回归 | P2 | 1d | WBS-G-02 | `hycad-core/src/nurbs_surface.rs` | `cargo test -p hycad-core` | 修剪回归基线 |
| WBS-H-01 | H | 实现 LINE/CIRCLE/ARC 的最小恢复策略 | P2 | 2d | 无 | `hycad-parser/src/streaming.rs` | `cargo test -p hycad-parser` | streaming 恢复最小可用 |
| WBS-H-02 | H | 输出恢复置信度与错误上下文 | P2 | 1d | WBS-H-01 | `hycad-parser/src/error_recovery.rs` | `cargo test -p hycad-parser` | 可定位错误报告 |
| WBS-H-03 | H | 建立损坏样本集与恢复率指标门禁 | P2 | 1d | WBS-H-02 | `hycad-parser/src/streaming.rs`、`hycad-parser/src/error_recovery.rs` | `cargo test -p hycad-parser` | 恢复率回归指标 |

### 12.3 执行顺序（Now / Next / Later）

1. Now（立即执行，M1-M2）  
   WBS-A-01~A-04、WBS-B-01~B-04、WBS-C-01~C-03
2. Next（稳定后执行，M2-M3）  
   WBS-D-01~D-03、WBS-E-01~E-03、WBS-F-01~F-03
3. Later（能力深化，M4）  
   WBS-G-01~G-03、WBS-H-01~H-03

### 12.4 可直接复制的勾选任务清单

- [ ] WBS-A-01 冻结导出能力矩阵与错误语义契约
- [ ] WBS-A-02 实现 DXF/SVG 缺失实体导出与结构化错误
- [ ] WBS-A-03 升级 PDF/PNG 导出为实体可见输出
- [ ] WBS-A-04 增加黄金样例回归并清理导出 TODO
- [ ] WBS-B-01 建立 Web/Desktop 统一命令映射契约
- [ ] WBS-B-02 落地 egui Save/Undo/Redo/SelectAll 事件派发
- [ ] WBS-B-03 落地 MouseDown 命中与选择联动
- [ ] WBS-B-04 补齐 Web 历史导航与 UI 边缘语义
- [ ] WBS-C-01 补齐 geometry_processor 的复杂实体处理路径
- [ ] WBS-C-02 补齐 geometry_kernel 精准包围盒
- [ ] WBS-C-03 建立几何属性测试与性能基线
- [ ] WBS-D-01 实现 Hatch 椭圆弧边 tessellation
- [ ] WBS-D-02 实现 Hatch 样条边 tessellation
- [ ] WBS-D-03 建立 Hatch 视觉黄金与回归测试
- [ ] WBS-E-01 解析 DXF Insert attributes 并映射到模型
- [ ] WBS-E-02 打通 core types 与导出链路属性保真
- [ ] WBS-E-03 增加 parse/export round-trip 回归
- [ ] WBS-F-01 定义 CRDT remote diff 数据结构
- [ ] WBS-F-02 实现 `apply_remote_update` 变更明细提取
- [ ] WBS-F-03 增加并发/乱序/重复应用回归
- [ ] WBS-G-01 实现 TrimmedSurface 点在环内判定
- [ ] WBS-G-02 实现 evaluate/tessellation 与 trimming 一致性
- [ ] WBS-G-03 增加 trimming 精度与边界回归
- [ ] WBS-H-01 实现 LINE/CIRCLE/ARC 的最小恢复策略
- [ ] WBS-H-02 输出恢复置信度与错误上下文
- [ ] WBS-H-03 建立损坏样本集与恢复率指标门禁
