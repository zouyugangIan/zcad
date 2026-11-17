# 架构升级计划

> 更新：2026-11-17。当前事实见 [ARCHITECTURE](ARCHITECTURE.md)。这里只维护当前实现状态和后续验收；历史方案与已删除代码从 Git 查询。

## 当前命令改造

已按本轮要求采用代码质量优先、少量必要验证的方式完成核心切换。固定 CADCraft `a3d9348f63c2ad35391cc93980dc7ee7366f2ad6`；所需核心源码、许可和补丁记录在 [third-party/cadcraft](../third-party/cadcraft/README.md)，宿主无关入口在 [hycad-runtime](../hycad-runtime/src/lib.rs)。

| 范围 | 当前实现 |
| --- | --- |
| 权威与历史 | 一个 Session/Drawing；命令、图层、选择、捕捉和 Undo/Redo 共用运行时。原 commands/controller/model 和 SceneListener 已删除 |
| Web 交互 | 按钮、命令行、点和选区转发 Rust 会话；核心提供目录、别名、提示、参数语法、预览和命令步骤。旧 JS 状态机及 Rust CommandParser/CloudUiBridge/SnapManager 已删除 |
| 修改工具 | 移动、复制、旋转、缩放、镜像、裁剪、延伸、偏移、圆角、倒角、拉伸、打断、连接、分解、阵列已接入；后六项补上 Ribbon 按钮 |
| 图纸与显示 | WGPU、glyphon、UI 和部署链路保留；以 COW chunk 差异更新投影，符号表/块变化重建；对象 ID 由文档 handle 稳定映射，展开显示图元可追溯到原对象 |
| 文件 | 原 DXF 与投影一起通过版本化 rkyv envelope 交接；保存从权威文档导出。旧 ExportManager 的有损 DXF 拼接实现已删除，SVG/PDF/PNG 等显示导出单独保留 |
| 补丁 | 修复圆弧端点局部拉伸，补齐 3D 多段线和样条局部拉伸；Result 失败回滚、交互失败重新提示、no-op 保留 redo、TRIM/EXTEND Shift 临时互换与标注 override 生效 |
| 验证 | 两项核心烟测覆盖关键几何/身份/历史/DXF、全部按钮目录与错误恢复；workspace/WASM 构建和前端类型检查通过，四项浏览器烟测覆盖打开/重复打开、命令输入与 WASM 编辑历史。没有完成 AutoCAD 实机对照、桌面实测、大规模图纸或性能验收 |

## 手工验收与后续修正

“不差于 AutoCAD”以常规二维场景逐项对照为目标，不能从引入核心或编译通过推导。按用户本轮要求不先铺开 30 场景 PoC 或完整回归矩阵；以下验收保留为实测清单，发现问题在当前实现中修复，不恢复旧命令链路。

- 每个现有按钮走完有效操作：绘图、修改、标注、文字、图层、测量、视图与文件；不能通过隐藏按钮减少范围。按钮、命令行与键盘应得到相同文档结果。
- 本轮已补按钮真实点击、交互输入、命令中框选、重生成/redo、实时缩放、图层及文件往返回归，逐项结果与剩余语义差异见 [按钮审计](benchmarks/cadcraft-button-audit-2026-11-17.md)。
- 优先核对 TRIM 中段保留两片、EXTEND 选取端到最近前向边界、STRETCH crossing 局部顶点与整体移动、零半径 FILLET、反向 JOIN、嵌套块及属性的 MOVE/COPY/EXPLODE。圆弧拉伸当前沿用核心端点 grip 的三点重建规则，需要与参考软件实测确认。
- 核对先选后命令/先命令后选、Window/Crossing、追加/移除选择、OSNAP、Ortho、相对/极坐标、连续命令、命令内 Undo、Esc、无变化及错误后的 redo 分支。复合显示部件高亮须对应同一个源对象。
- 用真实 DXF 打开→多次编辑→保存→重开，检查几何、图层、线型、文字、标注、块属性、布局和未编辑的未知数据；文件保留、屏幕画面与可编辑能力分别核对，复杂实体显示不因可往返就视为完整支持。
- Web 与 Tauri 使用同一工作区；核对本地挂载路径打开/重复打开、文件取消、保存以及不同 DPI。浏览器使用标准文件 input；不恢复会拦截 `/run/media` 的 File System Access 导入路径。
- 记录冷启动、WASM 体积、输入/命令延迟和增量上传；当前核心增加了包体积，主线程仍需从 Worker 携带的 DXF 重建文档。后续优化不能通过丢弃源数据或重新建立第二个写入文档实现。

参考 [Autodesk EXTEND](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Core/files/GUID-89DD7B0F-F4F1-410D-9A3A-5847CA5F8744.htm)、[TRIM](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT/files/GUID-B1A185EF-07C6-4C53-A76F-05ADE11F5C32.htm) 和 [STRETCH](https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-LT-DidYouKnow/files/GUID-19FDC9E4-049E-40BA-AB6D-58A4C2557570.htm) 核对语义。固定调研保留为 [历史证据](research/cadcraft_hycad_2026-11-09/report.md)，不代表此次完整人工验收。

## 维护边界

每个修正同时检查运行时、WASM 导出、宿主事件、显示投影和文件结果；迁移有效行为测试后删除失效的旧测试。回滚使用完整已验证版本。后续不引入按命令分派两个引擎、双写文档或长期旧实现 fallback。

## 4. 大场景渲染与加载

命令切换后的大场景观测按以下阶段执行。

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
cargo +nightly test -p hycad-runtime --test editing --locked
```

Cranelift SIMD 不支持时临时用 LLVM，不修改项目默认 profile。更多构建与守卫入口见 [ARCHITECTURE](ARCHITECTURE.md) 和[根 README](../README.md)。
