# Text Stack 升级窗口（2026）

更新时间：2026-02-08

## 1. 当前基线

- `wgpu`：`27.0.1`（`wgpu-core` `27.0.3`，`wgpu-hal` `27.0.4`）
- `glyphon`：`main` 分支（锁定提交 `2b3e0906a67e71f48b29131b25a81e46794967ca`）
- `cosmic-text`：`Cargo.lock` 当前解析版本 `0.14.2`

以上版本来自当前仓库 `Cargo.lock`，作为升级窗口的回归基线。

## 2. 升级分支策略

推荐使用独立分支：`text-stack-upgrade`。

执行原则：

1. 先升级依赖并修复 API 适配，不混入业务功能改动。
2. 主线只接收回归修复和指标修复，不并行做大迁移。
3. 每次升级都输出 canary 报告（编译 + 关键测试 + 小基准）。

## 3. 已落地的适配缓冲

- 文本稳定性路径（Atlas 预算梯度、关键文本优先、critical mode）已与依赖实现解耦，升级主要影响 API 层而不是策略层。
- SHX 回退走独立矢量几何通道，不依赖 glyphon 具体排版细节。
- 文本元数据快照读写链路独立于渲染栈，便于升级期间保持解析/缓存可用。

## 4. Canary 命令

仓库新增脚本：`scripts/run_text_stack_canary.sh`

执行内容：

- `hycad-core`（含 `rayon` 特性）编译检查
- 关键文本渲染测试
- SHX 回退测试
- `hycad-app-cloud` 集成编译
- 文本预处理串并行冒烟基准

运行方式：

```bash
scripts/run_text_stack_canary.sh
```

## 5. 升级验收门禁

1. Canary 全绿。
2. `scripts/run_text_stress_regression.sh <sample.dxf> <iterations>` 产出报告且不回退。
3. 文本关键指标（`atlas_full_events`、`prepare_fail_frames`、`key_text_rendered_count`）不劣化。
4. Web 端 worker 路径仍可消费 `text_meta_bytes`。

## 6. CI 强制门禁

- 工作流：`.github/workflows/perf-budget-gate.yml`
- PR 门禁：
  1. 运行 `scripts/run_text_stack_canary.sh`
  2. 基于 PR base 分支生成 baseline，并与 PR head 进行预算对比
  3. `python3 scripts/check_perf_budget.py ... 10` 超预算即失败
