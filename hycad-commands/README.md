# hycad-commands 文档入口（2026）

## 目的

本文件是 `hycad-commands` 的唯一维护入口文档，用于替代历史上分散且易漂移的模块说明文档。

## 为什么要合并

历史文档（如 `ADVANCED_EDITING_COMMANDS.md`、`PLOT_SYSTEM.md`）存在以下问题：

1. 文档发布时间早，后续代码演进后未同步维护。
2. 部分章节表述“已实现”，但源码仍存在占位逻辑或降级路径。
3. 文档分散，跨模块行为（选择/编辑/显示/导出）难以统一评审。

2026 维护策略采用单一事实来源：

1. 行为真相以源码和测试为准。
2. 设计约束、任务拆分、里程碑以 `docs/` 下主计划文档为准。
3. 本 README 仅保留稳定索引与维护规则，避免重复叙述实现细节。

## 模块索引（按源码）

- `src/drawing_commands.rs`
- `src/editing_commands.rs`
- `src/modification_commands.rs`
- `src/advanced_editing_commands.rs`
- `src/geometry_editing_commands.rs`
- `src/selection_commands.rs`
- `src/selection_operations.rs`
- `src/selection_system.rs`
- `src/view_commands.rs`
- `src/display_commands.rs`
- `src/plot_commands.rs`
- `src/plot_output.rs`
- `src/measurement_commands.rs`
- `src/dimension_commands.rs`
- `src/text_commands.rs`
- `src/snap_system.rs`
- `src/coordinate_input.rs`
- `src/grid_system.rs`
- `src/layer_commands.rs`
- `src/block_commands.rs`
- `src/block_manager.rs`
- `src/boolean_operations.rs`
- `src/storage_engine.rs`（`native-storage` feature）
- `src/version_control.rs`
- `src/command_manager.rs`
- `src/command_trait.rs`

## 当前已知实现状态（重点）

以下模块存在“可用但未完全收口”的实现路径，评审或重构时需优先关注：

1. `src/plot_output.rs`：PDF/PNG 与打印输出仍有占位分支，SVG 以最小可用为主。
2. `src/geometry_editing_commands.rs`：部分几何编辑场景仍偏线实体优先。
3. `src/view_commands.rs`：部分行为仍有临时成功返回逻辑。
4. `src/drawing_commands.rs`、`src/display_commands.rs`：存在 no-op/空 delta 的占位路径。
5. `src/block_commands.rs`、`src/advanced_editing_commands.rs`：部分块/编辑能力仍是过渡实现。

## 规范化维护规则

1. 禁止新增“功能宣称式”长文档（例如“全量已实现”），除非同时提供回归测试清单。
2. 允许写 TODO，但必须带任务编号（例如 `UFX-XXX-001`）并能追踪到 `docs/` 计划。
3. 模块行为变更时，优先更新测试，其次更新本 README 的“已知状态”。
4. 跨模块能力（选择、编辑、导出、协作）的任务拆解统一维护在：
   - `docs/half_implemented_features_master_plan_2026.md`
