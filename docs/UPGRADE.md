# 架构升级计划

> 更新：2026-11-16。当前事实见 [ARCHITECTURE](ARCHITECTURE.md)。本文只维护仍需执行的任务和验收；有源码不等于产品验收通过。

## 顺序与边界

命令正确性 → 单文档写入权威 → CADCraft 核心复用验证 → 增量渲染和加载 → 可选 ECS / GPUI。

- CADCraft 核心复用是优先验证的候选路线；在独立 PoC 中通过准入后才替换产品核心。
- 一个打开的文档只允许一个写入权威、一套提交历史。渲染数据是可重建的投影。
- 保留现有 Rust/WASM/WGPU 渲染、字体与部署资产；不同时替换文档模型、渲染缓存和调度框架。
- 事实和测试以当前代码为准；[调研快照](research/cadcraft_hycad_2026-11-09/report.md)保留固定版本依据，不能作为已接入证明。

## 1. 先修命令安全性

| ID | 状态 | 任务与验收 |
| --- | --- | --- |
| CMD-01 | 已验证 | 校验失败不留下执行锁或污染历史；无效 TRIM 后 MOVE、Undo/Redo 可执行，原历史分支保留。见[行为回归](../hycad-commands/tests/command_manager_recovery.rs) |
| CMD-02 | 待做 | 统一等待输入、提交、状态变化、无变化、取消、不支持、失败；圆 TRIM 空 delta 不显示修改成功，无变化不消耗编辑历史，数量取真实变更 |
| CMD-03 | 待做 | UI/API 共用能力目录；占位命令如实说明不可用，有损 INSERT 分解不能作为成功能力开放 |
| CMD-04 | 待做 | 冻结真实几何 corpus：TRIM 单端/中段/圆弧/闭合曲线，EXTEND 前向最近边界，STRETCH 局部 crossing/整体移动；覆盖身份、历史、取消和保存重开 |
| CMD-05 | 待做 | DrawLineCommand 保存撤销所需实体身份；批次错误恢复执行前状态，回滚错误不能被吞掉 |

CMD-01 已在 LLVM 后端通过 140 个原有单元测试和 2 个新增回归；未据此宣称完整浏览器流程或所有命令撤销已验收。

当前已收敛 Cloud 几何变更提交入口，并移除无活动引用的旧字体加载器、前端 HUD/主题/文件包装和 worker 占位；Cloud 的未用直接依赖与空 build script 同步清理。后续核心替换仍须按以下准入执行。

## 2. 核心复用 PoC

从调研固定的 CADCraft revision 起步，不追踪上游 main。产品文档不双写。

| 交付物 | 准入条件 |
| --- | --- |
| 无 UI 的核心依赖与 HyCAD 适配层 | native / wasm32 均构建；领域接口不依赖 DOM、egui、GPUI；核对根 patch、锁文件、许可和补丁清单 |
| 统一运行时 | 文档生命周期、能力目录、execute、start/input、query、Undo/Redo；程序化与交互输入结果一致，选择保留 pick 位置和区域来源 |
| LINE/CIRCLE + TRIM/EXTEND/STRETCH | 中段裁剪得到正确两片，向真实边界延伸，局部拉伸移动正确顶点；上游圆弧拉伸缺口修复或显式限制 |
| 稳定身份与 WGPU 投影 | UUID/handle 映射在修改、撤销、保存重开中稳定；新增片段可继续编辑；小操作不强制整图复制/上传 |
| 文件往返 | DXF 打开→编辑→保存→重开；图层、样式、块、属性、布局和未知数据无未解释损失，有差异报告 |

至少 30 个高价值固定场景，覆盖几何、交互、身份、事务与文件；记录 WASM 体积、首屏、命令延迟、投影与上传成本，并预先冻结比较预算。1–2 周仅为 PoC 估算。

关键语义持续丢失、必须混合写入权威、无法隔离宿主依赖或成本高于局部重写时停止切换，只保留独立验证过的算法/字体复用。

## 3. 产品切换与旧代码删除

1. 先明确唯一权威、版本化提交、失败原子性、ID、文件兼容与恢复方法，更新架构文档。
2. 按文档模式切换全部领域写入；基础绘图、修改、选择、图层与撤销走同一运行时，UI 只收集输入并消费提示和能力。
3. 字体、标注、HATCH、块和打印共享显示语义；设备故障可重建投影，不丢已提交文档。
4. 在正式 `/workspace/` 验证鼠标、键盘、DPI、文件与桌面适配；静态 token/parity 比例不能代替真实端间交互测试。
5. 搜索构建入口、导出 API 和运行时调用，确认无活动依赖后再删除旧命令、历史、JS/TS 状态机和桥接；回退使用已验证整包，不从显示投影覆盖新权威。

## 4. 大场景渲染与加载

浏览器观测可与命令 PoC 并行；以下实现分阶段验收。

| 顺序 | 交付与验收 |
| --- | --- |
| 基线 | 固定 100k / 500k / 1M 合成与授权真实 corpus；区分 CAD 实体数和展开图元数；正式工作区 runner 保存 commit、数据 hash、浏览器/OS/GPU/后端、DPR、视口、缓存条件和原始采样 |
| 遥测 | total / visible / submitted、uploaded_bytes、dirty_chunks、evictions、hydration_backlog；区分 CPU/GPU 与不可用测量 |
| Chunk/cache | 稳定身份、revision、bounds、图层/样式/块/字体依赖、GPU 范围、dirty 与驻留状态；修改/Undo/Redo 增量抽取，视图变化不重建整图 AABB |
| 上传与容量 | 范围上传、重用 staging、每帧预算和背压；按设备限制扩容/回退；compute 顶点/索引原子分配检查容量，溢出不会越界 |
| 可见提交 | 真正 dispatch culling、压缩可见实例/索引，再以可见数生成 indirect draw；不能只缩小 count 却读取原数组前 N 项 |
| 快照与 hydration | 版本不匹配显式报告；首个可交互渲染早于全量 hydration；驻留预算、淘汰、进度、取消、资源清理与重建可观察 |
| 回退与 ECS | CPU 可见性、非 GPU-driven、非 ECS 路径独立可恢复；通路稳定且有调度瓶颈证据后才做 bevy_ecs 同语料 A/B，记录采用或撤销理由 |

现有缺口：启用 GPU-driven 时整图 AABB 构建/上传；默认容量 100,000；indirect count 使用总数；culling compute 未完成主帧闭环；tessellation 输出容量无检查。源码从 `renderer.rs` 的 `set_gpu_driven_rendering / build_aabbs_for_culling / setup_indirect_draw_commands`、`gpu_culling.rs` 与 `shaders/tessellation_compute.wgsl` 定位。GPU-driven 默认未启用。RenderChunk/RenderCache、完整浏览器百万图元 runner 和 render-ecs 都是待实现目标。

### 待验证预算

先固定硬件档位、图纸组成、网络和可交互标准；预算变更须记录原因。

| 规模 | 快照首个可用渲染 | 平移/缩放 P95 | 图层切换 P95 |
| --- | --- | --- | --- |
| 100k | ≤ 1000 ms | ≤ 16.6 ms | ≤ 120 ms |
| 500k | ≤ 1500 ms | 高配 ≤ 16.6 ms；回退 ≤ 25 ms | ≤ 180 ms |
| 1M | ≤ 2000 ms | 高配 ≤ 20 ms；回退 ≤ 33 ms | ≤ 250 ms |

同环境、同语料、同指标的 P95 回退预算为 8%。`run_large_scene_benchmark.sh` / `run_perf_baseline.sh` 只测 native parser；`simulate_first_frame_workload` 是 CPU 模拟，不能用其 `total_ms / first_frame` 宣称浏览器渲染达标。历史登记 FPS 和 sample JSON 也不是当前实测。

正确性覆盖全可见/全不可见、混合图元、选择覆盖层、极端缩放、大坐标、退化实体和图层/块/字体变化。对照 CPU/GPU，少画、错画或漏选先于性能判失败；记录局部/全图修改的上传、内存与恢复帧。设备丢失、溢出、导入取消及回退后仍可编辑，工作集避免多套完整场景副本。

## 5. 持续回归与后续能力

- 导出区分原生、近似和拒绝；不静默丢实体，错误聚合为 `export_failed / failed_entities`，硬失败不输出部分文件。曲线采样、PNG 文字块、INSERT 占位不视为全保真；检查 PDF/PNG 实际可见及 parse→modify→export→parse。
- 复杂实体边界与命中一致；精度配置传播至 kernel/processor 并使缓存失效；Spline、Hatch 孔洞和各类边、嵌套块与属性保持显示和文件语义。
- CRDT diff 检查稳定 Add/Modify/Delete、幂等、并发和乱序；曲面检查参数域内外环；parser 恢复需定位损坏上下文，不伪造默认实体。
- 协作/离线在稳定 ID 与版本化提交后推进：权限、持久化、断线重连、冲突恢复和协作 Undo 独立验收，不能直接恢复整份本地快照。
- GPUI 在共享运行时稳定后先做目标平台 GPU 所有权、呈现、输入、IME 和 DPI 视口验证，再扩展完整客户端；约束/3D 需独立场景与数值预算。
- 部署、HTTPS/WSS、跨源隔离、鉴权限流、健康检查与回滚按[部署说明](../deploy/homelab/README.md)执行；QA 和回退随每阶段实施。

## 验证与维护

按行为边界小批修改，附复现和必要回归。仅在实际运行后记录已验证；文档只保留当前架构、这份计划和原始调研证据，历史设计从 Git 查，不再新增专项看板或完成总结。

```bash
CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm \
CARGO_PROFILE_TEST_CODEGEN_BACKEND=llvm \
cargo +nightly test -p hycad-commands --lib --test command_manager_recovery --locked
```

Cranelift SIMD 不支持时临时用 LLVM，不修改项目默认 profile。更多构建与守卫入口见 [ARCHITECTURE](ARCHITECTURE.md) 和[根 README](../README.md)。
