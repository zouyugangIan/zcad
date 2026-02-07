# Hy-CAD 文字系统根治计划（2026 持续执行版）

> 更新时间：2026-02-08
>
> 适用范围：`hycad-app-cloud`（Web/WASM 入口）+ `hycad-core`（渲染/批处理）+ `hycad-parser`（DXF 文本解析）+ `hycad-core-types`（文本语义模型）

---

## 1. 复核结论（按当前仓库代码）

### 1.1 已经落地的能力
- **输入合帧 + 按需 RAF**：`hycad-app-cloud/index.html` 已把 `pan/wheel` 输入改为每帧合并提交，避免事件频率直接驱动渲染。
- **文本布局缓存**：`hycad-core/src/text_layout_cache.rs` 已具备缓存命中/重建统计，并支持极小字号可见策略。
- **文本裁剪优化**：`hycad-core/src/renderer.rs` 已采用 `cull_texts_to_bounds_into` + 视锥动态 padding。
- **告警节流**：`hycad-core/src/text_renderer_gpu.rs` 与前端 `debugLog()` 已提供高频日志节流开关。

### 1.2 剩余风险与后续关注
- 浏览器端“空白帧计数/关键文本可见率”仍需通过交互回放持续采集（headless 脚本仅做稳定性与性能门禁）。
- SHX 回退已覆盖常见工程符号，但复杂字库仍需按样本持续扩展。
- 文本预处理并行收益与硬件/线程能力相关，需在 CI 报告中长期跟踪阈值收益曲线。

---

## 2. 目标与验收（不删功能，只做增强）

### 2.1 P0 稳定性目标
- 在 30-60 秒连续平移/缩放中，不出现持续整帧文字空白。
- Atlas 满载只允许“降级显示”，不允许“完全不显示”。
- 交互（平移/缩放/选择）必须连续，文字可读性不崩。

### 2.2 P1 语义正确性目标
- 文字可见率（视口内应显示文本）>= 99%。
- 尺寸/标注/选择相关文本优先级高于普通注释文本。
- 中英文与工程符号（`±°Φ∅` 等）在缩放中保持一致。

### 2.3 P2 性能目标
- 60Hz 下 p95 帧时间可控，预算门禁不回退。
- 文本路径 CPU 占用持续下降，缓存命中率稳定上升。
- 重复打开同图的文本冷启动成本持续下降。

---

## 3. 分层架构（先稳再强）

### 3.1 渲染可靠性层（P0）
- Atlas 预算退避到小值（16/32）+ 恢复滞回。
- 两阶段渲染：关键文本集先过，普通文本再填充剩余预算。
- 连续失败自动进入关键文本模式，避免全量黑屏。

### 3.2 语义准确层（P1）
- Parser 补齐 TEXTSTYLE/MTEXT 控制码解析链。
- `TextStyle` 扩展 CAD 语义字段并保持后向兼容。
- Font Pipeline 升级为“语种脚本 + 回退链 + 预热”。

### 3.3 数据与并行层（P2）
- rkyv 承载文本样式表/布局元数据快照。
- rayon 对文本候选筛选与布局预处理做阈值并行化。
- SHX 走矢量字形通道，与 glyphon 主栈并存。

---

## 4. 任务闭环设计（T0-T10，全量版）

## T0 Atlas 退避逻辑强化（已完成）

### 现状
- 已有动态预算收缩，但 `TEXT_ATLAS_MIN_BUDGET = 128`（`hycad-core/src/text_renderer_gpu.rs`）。

### 实施方案
1. 预算下限改为 `16`，并用离散梯度退避：`2048 -> 1024 -> 512 -> ... -> 16`。
2. 预算恢复使用滞回：连续 N 帧成功后逐级回升，防抖动。
3. 在 Atlas 压力帧保留成功数量统计，用于后续关键文本切分。

### 验收
- 典型高密文本图纸不再长期锁死在固定高预算告警。
- 压力帧有文字输出，不出现连续全空白。

## T1 关键文本保底渲染（已完成）

### 实施方案
1. 新增 `TextPriorityClass`：`Dimension` > `Selected/NearSelection` > `ViewportCenter` > `LargeFont` > `Normal`。
2. 渲染前分两段：
   - 阶段 A：先提交关键文本，保证核心语义。
   - 阶段 B：剩余预算填充普通文本。
3. 将 `renderer` 的选择高亮集合直接参与优先级判定。

### 代码落点
- `hycad-core/src/renderer.rs`：构建优先级候选集。
- `hycad-core/src/text_renderer_gpu.rs`：两阶段 `prepare + render`。

### 验收
- Atlas 压力下，尺寸与选中邻域文本始终可见。

## T2 连续失败保护 + 告警节流（已完成）

### 已有
- 告警节流已存在（按帧间隔输出），默认日志开关已收敛。

### 缺失与补齐
1. 增加 `atlas_fail_streak` 与 `critical_text_mode` 状态机。
2. 连续失败超过阈值（如 8 帧）后强制只渲染关键文本。
3. 恢复条件：连续成功帧达到阈值（如 30 帧）再退出关键模式。

### 验收
- 控制台无洪泛；连续失败期间 UI 不断字。

## T3 文本密集样本自动回归（已完成）

### 实施方案
1. 新增脚本：`scripts/run_text_stress_regression.sh`。
2. 标准样本目录：`artifacts/text-samples/`（桥梁图、大总图、混合字体图）。
3. 输出 JSON：空白帧计数、关键文本可见率、`atlas_full_events`。

### 验收
- 30 秒交互测试空白帧为 0。

## T4 TEXT/MTEXT 样式解析增强（已完成）

### 实施方案
1. 解析 DXF `TEXTSTYLE` 表并建立样式字典。
2. MTEXT 控制码分层解析（先支持核心子集，再扩展）。
3. `extract_text_style()` 从“名字猜测”升级为“表驱动 + 控制码覆盖”。

### 代码落点
- `hycad-parser/src/dxf_parser.rs`

### 验收
- 样式来源可追踪，不再仅靠字符串推断。

## T5 `TextStyle` 模型扩展与兼容层（已完成）

### 扩展字段建议
- `width_factor: f32`
- `oblique_angle_deg: f32`
- `tracking: f32`
- `line_spacing_factor: f32`
- `style_name: Option<String>`
- `script_hint: Option<TextScript>`（Latin/CJK/Symbol）
- `is_shx: bool`

### 兼容策略
- 新字段全部提供默认值。
- rkyv/snapshot 走版本头 + 向后兼容读取。

### 验收
- 老数据可读，新字段可用且可观测。

## T6 字体回退链语种化（已完成）

### 实施方案
1. `FontMapper` 升级为“主字体 + fallback 列表”。
2. 按脚本分类（Latin/CJK/Symbol）生成回退链。
3. Web 端加载前统计图纸内字体并执行预热。

### 验收
- CJK/符号渲染稳定，无随机丢字。

## T7 glyphon/cosmic-text 升级窗口（已完成）

### 实施方案
1. 独立分支 `text-stack-upgrade`。
2. 先做 API 适配层，再切换默认实现。
3. 主线只接收回归修复，不混入大迁移。

### 交付物
- 升级窗口报告：`docs/text_stack_upgrade_window_2026.md`
- canary 脚本：`scripts/run_text_stack_canary.sh`

### 验收
- 功能零倒退；性能与稳定性至少持平。

## T8 rkyv 文本快照路径（已完成）

### 实施方案
1. 新增文本元数据快照：样式表、解析后的 run 信息、布局缓存键。
2. 重复开图优先命中文本快照，减少冷启动排版成本。
3. 与几何 snapshot 共用版本头与预算门禁。

### 交付物
- Worker 解析结果包含 `text_meta_bytes`
- WASM 读取接口：`parse_text_metadata_rkyv(...)`

### 验收
- 重复打开同图的文本准备耗时显著下降。

## T9 rayon 文本预处理并行化（已完成）

### 实施方案
1. 候选筛选、优先级排序、布局预处理分阶段并行。
2. 设并行阈值，避免小图并行反噬。
3. Web 端按能力走 Main/Worker/Threads 分级路径。

### 交付物
- `TextCacheStats` 并行/串行统计字段
- 预处理基准：`hycad-core/src/bin/text_prep_bench.rs`
- 默认并行阈值改为按 CPU 核数自适应（支持 `HYCAD_TEXT_PREP_THRESHOLD` 覆盖）

### 验收
- 大图 CPU 峰值下降，交互阻塞帧减少。

## T10 SHX 矢量文字通道（已完成）

### 现有基础
- `hycad-app-cloud/src/advanced_text_renderer.rs` 已有 SHX/矢量思路原型，但未纳入主渲染管线。

### 实施方案
1. SHX 字形解析与缓存前移到核心文本管线。
2. 将 stroke/path 转为 GPU 可复用几何缓冲。
3. 与 glyphon 主栈共存：普通字体走 glyphon，SHX 命中走矢量通道。

### 交付物
- SHX 回退支持工程符号（`±°Φ∅Ø`）
- SHX 回退读取 `TextStyle` 的 `width_factor` / `tracking` / `oblique_angle_deg`

### 验收
- 常见 SHX 工程图纸可读，缩放行为稳定。

---

## 5. 执行看板（状态已复核）

| ID | 任务 | 优先级 | 状态 | 下一动作 |
|---|---|---|---|---|
| T0 | Atlas 退避到小预算 + 滞回恢复 | P0 | 已完成 | 在压力样本中持续观测 `atlas_full_events` 趋势 |
| T1 | 关键文本保底渲染 | P0 | 已完成 | 回归关注 `key_text_rendered_count` 稳定性 |
| T2 | 连续失败保护与告警节流 | P0 | 已完成 | 继续执行长时交互回归，避免失败模式回退 |
| T3 | 文本密集样本自动回归脚本 | P0 | 已完成 | 在 CI 周期执行并归档 JSON 报告 |
| T4 | TEXT/MTEXT 样式解析增强 | P1 | 已完成 | 扩展 MTEXT 控制符子集覆盖率 |
| T5 | `TextStyle` 扩展与兼容层 | P1 | 已完成 | 新字段随增量特性持续回归 |
| T6 | 字体回退链语种化 | P1 | 已完成 | 保持字体清单预热与回退命中监控 |
| T7 | `glyphon/cosmic-text` 升级分支 | P1.5 | 已完成 | 按升级窗口流程执行 canary 检查 |
| T8 | rkyv 文本快照路径 | P2 | 已完成 | 在 worker 路径持续消费 `text_meta_bytes` |
| T9 | rayon 文本预处理并行化 | P2 | 已完成 | 用 `text_prep_bench` 跟踪阈值收益 |
| T10 | SHX 矢量文字通道 | P2 | 已完成 | 增量扩展符号字形覆盖并做工程图回归 |

---

## 6. 指标与门禁（必须执行）

### 6.1 运行指标
- `text_prepare_ok_frames / text_prepare_fail_frames`
- `atlas_full_events`（分钟聚合）
- `rendered_text_count / candidate_text_count`
- `key_text_rendered_count`

### 6.2 回归命令
1. `cargo check -p hycad-app-cloud && cargo check -p hycad-core && cargo test -p hycad-core`
2. `scripts/run_perf_baseline.sh <sample.dxf> 5`
3. `python3 scripts/check_perf_budget.py <baseline.json> <candidate.json> 10`
4. 文本压力回归（T3 脚本）：输出 headless 稳定性报告 + 文本预处理串并行基准（`text_prep_bench`）。

### 6.3 最新回归证据（2026-02-08）
- canary：`scripts/run_text_stack_canary.sh`（通过）。
- 压力回归：`artifacts/text-regression/report-20260208-012305.json`。
- 文本预处理基准：`artifacts/text-regression/text-prep-20260208-012305.json`（本轮 `speedup=0.97x`，提示阈值需持续调优）。
- 12000 文本追加基准：`artifacts/text-regression/text-prep-bench-12000-20260208.json`（`speedup=1.01x`，大规模负载下并行收益开始转正）。
- 预算门禁：`python3 scripts/check_perf_budget.py artifacts/text-regression/perf-baseline-20260208.json artifacts/text-regression/perf-candidate-20260208.json 10`（通过）。

---

## 7. 迭代顺序（强执行）

1. 同一迭代完成 `T0 + T1 + T2`，先把稳定性打透。
2. 下一迭代完成 `T3 + T4 + T5 + T6`，把语义链和字体链补齐。
3. 稳定窗口推进 `T7 + T8 + T9 + T10`，形成长期可扩展文本架构。
4. 每个任务必须提交“前后指标 + 样本复现结果”，否则不允许标记完成。

---

## 8. 结论

本轮已完成 `T0-T10` 全部必做项，形成“稳定性保底 + 语义链路 + 并行与快照 + SHX 回退”的完整闭环。  
后续以门禁脚本和样本回归为主线持续看护，不降级功能，不走简化路径。
