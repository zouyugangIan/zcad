# 架构升级计划

> 2026-12-21 评估基线为 HyCAD `640f89b`。下文保留当时的复现步骤、成本与验收目标。工作区的现行行为见[当前架构](ARCHITECTURE.md)，长期路线见[上游对比](#hycad-与-cadcraft-对比)。

## 后续改进优先级

### 2026-12-29 工作区更新

大图打开现在有独立的候选文档、渲染批次和 GPU 缓冲区。取消会释放候选，保留当前图纸。WebGL2 对至少 4,096 条线且满足纹理容量的批次用浮点纹理读取线段，保留端点高低位、线宽和选择颜色。

在 Linux、Edge 159、WebGL2、1280 × 850、DPR 1 下，以 `22c7584` 为对照，用相同 64,000 条线的合成 DXF 交替快速复测两轮。计时从工作区就绪后提交内存字节，到下一帧能拾取已知线段并启动 LINE。首张图由 442–457 ms 变为 377–382 ms，第二张由 684–721 ms 变为 194–197 ms。交接量由 4,800,468 B 降至 2,240,444 B。这是小样本范围，不能代替 30 轮 P95、行业实图或 AutoCAD 同机对测。可用 [工作区基准](../scripts/benchmark-workspace-open.cjs) 运行 `node scripts/benchmark-workspace-open.cjs 30 /path/to/previous/public`。

| 优先级 | 工作区操作 | 保护措施 |
| --- | --- | --- |
| 1 | Recovery 或 DRAWINGRECOVERY 打开本地恢复副本 | 每个标签独立保存已提交内容。新副本保留未保存状态，确认写入或明确移除后清理 |
| 2 | 布局中用双击、MS / PS 或视口菜单进入和退出模型编辑 | 活动视口保留模型句柄，其他视口为背景。支持比例、锁定和 Ctrl+R 切换 |
| 3 | Properties 或 PR 批改图层、颜色、线型、线宽和适用的几何属性 | 只提交改动字段，整批一次撤销 |
| 4 | 拖动夹点或点夹点后指定目标位置 | Esc 取消，原始句柄与夹点序号交给核心。最多显示 64 个选中对象、256 个夹点 |
| 5 | Quick Select 或 QS 按类型、属性、数值或通配符筛选 | 实时计数不改变选集。支持替换、追加、排除和基于现有选择再筛选 |

交互参考 [AutoCAD 2027.1](https://www.autodesk.com/blogs/autocad/autocad-2027-1/)、[布局视口](https://help.autodesk.com/view/ACD/2027/ENU/?guid=GUID-EF13A95F-380E-4276-B668-C98C9719BB75)和[属性面板](https://help.autodesk.com/view/ACD/2027/ENU/?guid=GUID-0AA644F1-1165-492F-A4D1-3EDA8598C644)。[浏览器回归](../apps/hycad-web-ui/tests/e2e/workspace-tools.spec.ts)覆盖上述入口。

### 2026-12-21 基线与原验收目标

五项工作区改进已接入 Web 与 Tauri 共用入口。保存期间的块处理、纸面编辑和 PDF、旋转选区、图层事务、分阶段打开分别有[工作区回归](../hycad-runtime/tests/workspace.rs)、[出图测试](../hycad-runtime/tests/plot.rs)和[交接测试](../hycad-runtime/tests/import.rs)。[DWG 画布探针](research/drawing_2026_12_21/report.md)保留原始问题证据。当前 `--check` 要求五项画布检查和两项结构检查全部通过，包括原图与副本的比例往返。

**仍需验证的范围**　复杂裁剪视口的跨平台验证、原生 DWG 写回与多平台桌面验收仍在后续路线中。组码解析后，实体映射与投影分批让出事件循环。表和块读取、跨节修复与最终渲染器切换仍有同步区段。不要据此承诺任意图纸均能在 100 ms 内响应取消。授权大图、完整进程内存峰值及多 GPU 对照仍需测量。

**本地对照**　64,000 条线、2,601,816 B 的合成 DXF，旧交接为 16,428,016 B，组码交接为 24 块、4,800,468 B（减少 70.8%）。在 Linux Edge 159 WebGL、1280 × 850、DPR 1 下交替运行两种路径 30 轮。每轮创建新页面，工作区就绪后打开内存字节，再在同页打开第二份。计时到请求绘制后下一帧能拾取已知线段并启动 LINE。首次打开 P50/P95 为旧路径 529/603 ms、分块 407/444 ms，第二次打开分别为 687/725 ms、666/713 ms。该测试不含引擎启动和文件选择时间，也没有测量 DWG 解码。第二次打开未达到建议的 20% 改善目标。

以下按原评估优先级列出基线问题与需求。

排序首先看出错后能否挽回，再看影响范围、复现证据和改造成本。本次没有线上使用频次数据。P0 针对保存错误内容、编辑不可见对象或改错对象的风险。P1 减少重复操作和等待时间。图层问题的撤销成本已复现，大图打开还缺当前版本的浏览器分段耗时，因此图层排在大图之前。

| 顺位 | 用户能完成的事 | 本次运行时观测 | 首批交付及成本 |
| --- | --- | --- | --- |
| 1 · P0 | [块编辑后安全保存整图](#1-块编辑后安全保存整图) | `BEDIT` 导出的模型缺少原图对象。`REFEDIT` 的移动未写入文件，保存回执却清除了修改标记 | 统一保存检查和写入回执，中 |
| 2 · P0 | [编辑布局并按比例出图](#2-编辑布局并按比例出图) | `Layout1` 新增一条线，拾取命中 1，投影为 0 | 统一当前空间，中。后续矢量 PDF 工作量大 |
| 3 · P0 | [旋转视图中准确框选](#3-旋转视图中准确框选) | 45° 视图中，框内线漏选，框外线被选中，命中总数仍是 1 | 预览、提交和修改命令共用屏幕选区，中 |
| 4 · P1 | [批量管理图层并一次撤销](#4-批量管理图层并一次撤销) | 7 层全部锁定，触发 7 次完整投影，需要 7 次撤销 | 先合并事务，再按变更类型刷新，小到中 |
| 5 · P1 | [大图分阶段打开并随时取消](#5-大图分阶段打开并随时取消) | 64,000 条线的 DXF 交接快照约为源文件 6.31 倍，主线程还会再解析一次 | 先补分段计时和取消，再改交接协议，大 |

**实施顺序。** 首批交付第 1 项的保存保护、第 2 项的空间一致性和第 3 项的选区正确性。第 4 项可先独立合并事务，局部刷新复用第 2、3 项的空间与对象索引。第 5 项先采集基线，按实测决定是否替换默认交接路径。PDF 依赖布局显示正确，安排在空间回归通过之后。保留 [GPUI 原型计划](#gpui-多端桌面客户端)、DWG 写回和协作规划。新宿主也会复用这些运行时接口，先修正它们能减少跨端返工。

### 1 块编辑后安全保存整图

**现象与根因。** 在模型中把 `(0,0)–(10,0)` 定义为块 B，保留一个参照和一条起于 `(100,0)` 的独立线。进入 `BEDIT`，即使不改块，导出的 DXF 重开后模型也只剩起于 `(0,0)` 的线。另起同样的图，`REFEDIT` 将工作集移动 `(10,20)` 后直接导出，重开的块起点仍为 `(0,0)`。模拟写入成功调用 `mark_saved`，未保存标记从有变无。先执行 `REFCLOSE` 保存再导出，起点才是 `(10,20)`。

[运行时](../hycad-runtime/src/lib.rs)的 `export_dxf` 克隆 `state.doc`，而 `mark_saved` 记录 `state.drawing()`。进入[块编辑器](../third-party/cadcraft/crates/engine/src/blockedit.rs)后，前者是临时编辑内容，后者是主图。就地编辑时 [DXF 写入器](../third-party/cadcraft/crates/io/src/dxf_write/sections.rs)使用 `committed()` 去掉工作副本，宿主直接导出绕过了[核心保存前的 REFEDIT 检查](../third-party/cadcraft/crates/engine/src/cmd/file.rs)。

**需求与实现。**

1. Save、Save As、Ctrl/⌘+S、关闭时保存、Export DXF 和 DWG 转存副本共用运行时检查。首版在块编辑中明确显示块名，提供“提交块并返回主图”“放弃块内修改”“继续编辑”。默认继续编辑。未完成处理前不打开写入流。选择提交或放弃后走核心关闭命令，失败保留现场，再由用户确认保存整图。普通绘图命令仅保存已提交内容。
2. 增加 `prepare_save` 和 `finish_save`。前者检查编辑上下文，固定主图 `Arc`、模型视图、文档实例、修订号和保存用途，返回一次性凭据。宿主保留[先选目标、后序列化](../hycad-app-cloud/web/modules/drawing_save.js)的顺序，按凭据从同一主图生成字节。后者只接受对应写入结果，核对[标签](../hycad-app-cloud/src/cloud_app/tabs.rs)、修订号和主图身份，成功才更新保存基准。取消、失败、陈旧回执、单纯导出和无法确认落盘的下载都不能清除新改动。
3. [Tauri 宿主](../apps/hycad-desktop-tauri/src-tauri/src/main.rs)增加专用写入命令，校验对话框授权的目标，在同目录写临时文件，完成写入并同步后替换，失败保留原文件并清理临时文件。浏览器等 `stream.close()` 成功。两端均区分“块已提交到主图”和“图纸已写入文件”。DWG 始终只交付 DXF 副本。

**验收。** 两组样图各走提交、放弃和取消。重开逐一比对参照、独立线、块内端点、句柄和未编辑的属性。取消或写入失败时原文件字节不变。用两个同名标签模拟延迟回执，文件只包含实际写入的版本，较新的修改和另一标签的保存状态均不受影响，仍有未保存内容的标签不能自动关闭。扩展[多图保存用例](../apps/hycad-web-ui/tests/e2e/cadcraft-buttons.spec.ts)，增加真实 Tauri 文件替换失败测试。

### 2 编辑布局并按比例出图

**现象与根因。** 新图依次输入 `LAYOUT → Set → Layout1 → LINE → 0,0 → 10,0 → Enter`。切换空间没有产生投影更新，画线提交的增量新增 0。布局已有 1 条线，在 `(5,0)` 拾取命中，强制取全量投影仍有 0 个图元。[投影](../hycad-runtime/src/projection.rs)的 `full/delta` 读取模型，缓存主要比较文档引用。[拾取](../hycad-runtime/src/drafting.rs)用会话当前空间，选择快照却枚举模型。单纯增加布局按钮或调用 REGEN 都无法让它们一致。

**首批交付。** 文件标签下提供“模型 / 布局”切换，明确显示当前编辑空间。切换时恢复各自视图，清除跨空间预选，图层计数、框选、捕捉和绘制指向同一空间。每张图仍共用一套历史，切换空间不入栈，跨空间撤销时展示受影响的页面。图纸空间允许编辑标题栏和纸面图元，视口内的模型内容先作为只读背景。暂未支持的视口内编辑须在进入前提示，保留原空间。

1. 在 `CadRuntime` 分别暴露 `Session::layout_space()` 的显示空间和 `Session::space()` 的编辑空间。投影缓存加入这两个空间及活动视口标识，在文档指针相同的快速返回之前检查。布局发生切换、重命名、删除或视口参数变化时先完整重建该页。普通平移和缩放沿用现有相机路径。
2. 模型沿用现有增量投影。布局使用[纸张尺寸和可打印范围](../third-party/cadcraft/crates/render/src/paper.rs)及[视口裁切](../third-party/cadcraft/crates/render/src/viewports.rs)生成纸面和视口内容。纸面保留源句柄，区分视口边框与只读内容，避免把共用的 `VIEWPORT_CONTENT` 当作可编辑实体。选择快照、图层计数同步改为按空间遍历。
3. **第二批交付按比例 PDF。** 正式 Export 当前固定下载 DXF。现有[显示导出](../hycad-app-cloud/src/export_manager.rs)使用固定页面和 Helvetica，[核心 PLOT](../third-party/cadcraft/crates/engine/src/cmd/layout.rs)则缺少绘图回调。新增共享出图服务，预览和 PDF 共用纸型、方向、边距、视口比例与[打印显示列表](../third-party/cadcraft/crates/render/src/pipeline.rs) `build_plot`。首版支持单张 A3/A4、原布局比例、矢量线条及中文字体嵌入或轮廓。不能输出的对象列出类型和句柄，禁止静默交付残页。出图不清除 DXF 修改标记。

**验收。** 复现用例中新增线立即可见且可选，切回模型不可选，切回布局、撤销、重做、保存重开后归属和端点一致。用一张含中文标题栏、两个视口、视口冻结层及不打印层的图，验证纸面对象只绘制一次、裁切无溢出。建议用独立阅读器量测 PDF，毫米制模型中 1,000 mm 的线在 1∶50 与 1∶100 视口中分别为 20 mm 和 10 mm，误差各不超过 0.1 mm，中文无缺字。

### 3 旋转视图中准确框选

**现象与根因。** 视口 800 × 600，中心 `(0,0)`，可见高度 600，旋转 45°。从屏幕 `(340,200)` 向右下拖到 `(460,400)`。线 A 为 `(45,0)–(50,0)`，完全在框内。线 B 为 `(0,95)–(0,100)`，完全在框外。按现有空闲路径只选到 B，传入四角进行窗口多边形选择只选到 A。只断言选中数量会漏掉这个错误。

[工作区](../hycad-app-cloud/index.html)的 `drawBoxSelectPreview` 和命令提交用屏幕 X，预览查询和空闲提交却用世界 X。样例中世界 X 从约 28.28 变为 −28.28，方向恰好相反。即使改正方向，[用两个世界坐标构造的轴对齐矩形](../hycad-runtime/src/drafting.rs)也无法表达旋转后的屏幕矩形。

预览还存在重复查询和高亮范围差异。[Worker](../hycad-app-cloud/selection_worker.js)返回候选 ID，[预览控制器](../hycad-app-cloud/web/modules/selection.js)收到后只传原矩形重新查询。正式高亮按句柄展开图元，[预览高亮](../hycad-app-cloud/src/cloud_app/selection.rs)直接使用逻辑 ID。

**需求与实现。**

1. 在运行时增加 `SelectionRegion`，输入为画布物理像素起终点、视图版本和空间。普通左向右为 Window，反向为 Crossing。用同一视图反算四角，保留首角和顺序。预览、释放和命令消费同一区域。释放时以最终坐标重算，切图、失焦、取消或视图失效时废弃旧结果。
2. 未旋转时保留矩形快速路径。旋转时复用[核心空间索引和多边形选择](../third-party/cadcraft/crates/engine/src/select.rs)，补齐恰好压边、文字、块和实心区域内部的判定。普通对象提示与 [STRETCH](../third-party/cadcraft/crates/engine/src/cmd/modify/stretch.rs) 保留 WP/CP 的四角信息，局部拉伸按顶点判断。[TRIM/EXTEND 目标阶段](../third-party/cadcraft/crates/engine/src/cmd/trimextend.rs)仍用 Crossing，把边界求交和距离首角最近的拾取点计算扩展到四边形。
3. 预览和提交共享“源句柄 → 全部显示部件”索引，计数按源对象去重。先用已有 `ff_selection_worker` 做同轨迹对照。若核心直接查询满足预算，移除这条未消费候选的往返。保留 Worker 时，候选须为保守超集，经过文档、视图和请求版本校验后交由核心精判，失效时走同步查询。

**验收。** 扩展[手势测试](../hycad-app-cloud/web/modules/selection_gesture.test.mjs)及[高分屏测试](../apps/hycad-web-ui/tests/e2e/rendering-hidpi.spec.ts)。覆盖 0°、45°、90°、反向拖动、非等比像素、同帧释放、迟到响应、锁定层、含属性块和虚线。逐项比对预览命中句柄、应用修饰键后的选集及实际移动的端点。样图只能移动 A，B 坐标不变。取消无历史，预览不得修改文档，Worker 开关两组结果一致。

### 4 批量管理图层并一次撤销

**现象与根因。** 打开 [test_colors.dxf](../test_colors.dxf)，运行时得到 7 层，包含 `0` 和 `Defpoints`。按现有“全部锁定”循环，版本增加 7 次，收到 7 次 `ProjectionUpdate::Replace`。按一次 Undo 仍有 6 层锁定。现有[按钮测试](../apps/hycad-web-ui/tests/e2e/cadcraft-buttons.spec.ts)检查了最终显隐与锁定结果，未检查这次批量操作的历史长度。

[界面](../hycad-app-cloud/index.html)逐层调用 [CloudApp](../hycad-app-cloud/src/lib.rs) 的 toggle，每次 `edit_layer` 都可能压入历史并同步。[metadata_changed](../hycad-runtime/src/projection.rs)将任意图层表变化归为完整重建。锁定只影响编辑资格，也走了整图几何替换。这里统计的是投影替换次数，GPU 上传量还需单独测量。

**需求与实现。**

1. 保持“全部”作用于整张图，另提供“对筛选结果应用”，执行前显示命中层数和目标状态。显隐、锁定采用显式目标值，单层操作复用批量入口。显示冻结层沿用当前的开启并解冻行为，撤销必须还原原始 `on/frozen` 组合。
2. 在 `CadRuntime` 增加 `edit_layers`，一次接收文档版本、层名集合和目标属性。先校验全部名称和版本，去重后在一次 `apply` 中修改，保存一份修改前的文档与选集。无变化不入栈、不破坏 Redo。失效请求整批拒绝。成功后只同步一次，沿用现有撤销栈。
3. 首版容许一次完整同步。随后增加图层差量，纯锁定只更新图层元数据、可选集合和高亮，移除已不可编辑的选中对象。显隐合并提交到[批处理器](../hycad-core/src/batch_manager.rs)，按层更新文字、图元和拾取。块内图层、已展开的 ByLayer 样式或视口依赖无法准确定位时，回到一次完整重建。Undo/Redo 走同一差异判断。

**验收。** 同图从 7 次撤销降为 1 次，Redo 一次还原 7 层。纯锁定最终要求完整投影替换 0 次，显隐整批最多 1 次。筛选 `RED` 只改 1 层，重复设为相同状态不新增版本。补测混合冻结、锁定、无效层名、Undo 后立即再选和保存重开。对 100k 实体、100 层，按点击至正确帧统计，建议批量显隐 P95 ≤ 120 ms，详见[待验证预算](#待验证预算)。

### 5 大图分阶段打开并随时取消

**现象与根因。** [解析 Worker](../hycad-app-cloud/parse_worker.js)经[快照编码](../hycad-runtime/src/snapshot.rs)读取 DXF、构造文档和投影，`HYDOC004` 同时携带源 DXF 与几何。[open_snapshot](../hycad-runtime/src/lib.rs)在主线程再次 `read_dxf`。DWG 先本地解码成 DXF，也走这一步。[loadSelectedDrawing](../hycad-app-cloud/index.html)在安装前隐藏取消按钮，DXF 的 Worker 失败还可能触发主线程同步重试。

本次合成 DXF 为 2,601,816 B，快照为 16,428,016 B，前后均为 64,000 条线。该比值仅描述这个样本的序列化体积，不代表内存峰值或提速倍数。[11 月 DWG 测量](benchmarks/dwg-open-2026-11.md#首帧测量)使用另一张 2 MiB 合成图，冷打开几何首帧 P95 为 3.409 秒，尚缺首个可编辑时刻和峰值内存。

**需求与实现。**

1. 用户能区分读取、DWG 解码、建立文档和准备画布四个阶段。最终切换前均可取消。保留顺序开多图、坏图跳过、取消停止后续队列和本地处理。给每次打开分配 `job_id`。先记录各阶段耗时、交接字节、主线程长任务和峰值内存，再用同一输入对照新路径。
2. 首个原型把 [DXF 读取](../third-party/cadcraft/crates/io/src/dxf_read.rs)的组码解析与文档映射拆开。Worker 只解码并产生带版本的有序组码块，二进制传输，限制在途块数。主线程按批构造候选文档，保留句柄预扫描、记录顺序、编码、未知记录及跨节引用修复。实现可暂停的映射、投影和上传，每批检查取消并让出事件循环。DWG 的映射报告改从候选文档生成。新路径只做一次组码解析和一次文档映射，需实测分块本身的开销。
3. 保留现有 DXF 256 MiB、DWG 64 MiB、DWG 中间 DXF 64 MiB 限制，另检查累计展开量和块序号。超限、损坏、取消不转为无提示的同步重试。候选图完成校验和显示准备后才激活，失败释放临时资源，迟到结果不得换图。继续支持 `HYDOC001–004` 读取，旧路径仅用于兼容和对照，禁止从显示几何反写文档。

**验收。** 用同图对比，建议该合成 DXF 的累计交接字节至少减少 30%，取消到原图恢复输入 P95 ≤ 100 ms。分别测 DXF 与 DWG 的冷、热打开，建议 1–10 MiB 组首个可编辑时刻 P95 缩短至少 20%，峰值内存不增加。按现有 [DWG 门槛](benchmarks/dwg-open-2026-11.md)复测首帧，并用 10–64 MiB 授权实图验证取消和超限。任何一组出现漏实体、原始记录变化、损坏报告丢失或取消后旧图历史改变，均不切换默认路径。

### 复测方法与证据边界

2026-12-21 在 `640f89b` 运行 `cargo test --offline --locked -p hycad-runtime -p hycad-dwg`，26 项通过。运行 `bun run --cwd apps/hycad-web-ui test:cloud-modules`，34 项通过。另用[五组运行时探针](research/refactor_probe_2026_12_21.rs)观察上述场景，保存回执为模拟，框选与逐层修改按当前宿主逻辑调用 Rust 接口。本次没有重跑浏览器 E2E、真实 Tauri 或 GPU 性能测试。上述时间、精度和改善幅度均为建议验收目标，历史数据已单独标出。

在仓库根目录用 Bash 运行下列命令，依赖需已缓存。脚本只创建一个临时集成测试，退出时清理。探针打印基线，运行成功只说明场景执行完毕。改造时要把预期行为写成正式断言，框选、批量图层和交接改用新入口后再对照。

```bash
(
  set -eu
  probe=$(mktemp --suffix=.rs hycad-runtime/tests/review_XXXXXXXX)
  trap 'unlink "$probe"' EXIT
  cp docs/research/refactor_probe_2026_12_21.rs "$probe"
  cargo test --offline --locked -p hycad-runtime --test "$(basename "$probe" .rs)" -- --nocapture --test-threads=1
)
```

性能对照固定机器、图纸哈希、版本、字体、视口、DPI、浏览器、GPU 和后端。冷、热各至少 30 次，报告 P50/P95、交互帧时间、峰值内存及往返差异。引擎启动单独计时。开图从选定文件起算，分别记录首个含几何帧，以及基准图上能成功拾取已知对象并开始命令的时刻。正确性先通过，其他同条件 P95 指标沿用[架构约束](ARCHITECTURE.md)的 8% 回退预算。

## HyCAD 与 CADCraft 对比

以下对比保留 2026-11-18 的评估口径，以 HyCAD `03e50dc` 和上游 `storytold/cadcraft` 的发布版 `v0.20.1` 为基线。HyCAD 的命令、几何和权威文档来自固定的 CADCraft `a3d9348`（当时的 workspace 版本为 `0.17.0`），有本地补丁。两者的基础绘图能力有共同来源，差异主要体现在宿主、渲染、文件工作流和功能接入。 [核心来源与补丁](../third-party/cadcraft/README.md) · [CADCraft 发布记录](https://github.com/storytold/cadcraft/releases/tag/v0.20.1)

HyCAD 目前更适合自托管 Web 工作区，以及浏览器中直接打开 DWG、编辑后交付 DXF 的场景。CADCraft 的原生桌面分发、DWG 写回、布局出图和自动化入口更完整。CADCraft 的路线图仍将自身标为 pre-alpha，生产图纸的往返结果需要按样本验证。 [CADCraft 路线图](https://github.com/storytold/cadcraft/blob/v0.20.1/ROADMAP.md)

| 维度 | HyCAD 的现状及相对差异 | 依据 |
| --- | --- | --- |
| 浏览器与自托管 | 两者都有 WASM 工作区。HyCAD 提供 Cloudflare、homelab 的打包部署路径，并处理压缩引擎分块、校验、缓存和 WebGL2 回退。明确的功能差异是 HyCAD 可在浏览器内用 Worker 解码本机 DWG、取消并查看打开报告，图纸字节留在本机。CADCraft `v0.20.1` 的 Web 构建停用 DWG 桥。 | [HyCAD 架构](ARCHITECTURE.md) · [DWG 验收](benchmarks/dwg-open-2026-11.md) · [CADCraft DWG 构建配置](https://github.com/storytold/cadcraft/blob/v0.20.1/crates/dwg/build.rs) |
| 渲染与中文图纸 | HyCAD 有独立 `CadRenderer`、局部几何投影、大坐标处理，以及随发行物提供的中文和符号字体。它们为 Web 图纸显示和后续桌面复用提供了基础。主引擎 WASM 仍有 23.99 MiB（优化后、传输压缩前），DWG 交接仍在主线程解析中间 DXF。大图流畅度、字体保真和启动速度都待同条件对测。 | [渲染与字体契约](ARCHITECTURE.md) · [DWG 首帧测量](benchmarks/dwg-open-2026-11.md) |
| 二维绘图与编辑 | HyCAD 已核验绘图、修改、基础标注、图层、框选与撤销的实际入口，并有错误回滚等本地补丁。CADCraft 的桌面端有更完整的夹点与属性编辑、图纸空间视口、页面设置、矢量 PDF 出图和参数化约束工作流。核心命令可调用、图纸记录可保留、界面可完成操作分别需要证据。 | [HyCAD 按钮审计](benchmarks/cadcraft-button-audit-2026-11-17.md) · [CADCraft 功能清单](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#what-works-today) |
| 文件互通 | HyCAD 正式工作区的保存和导出走 DXF。DWG 输入上限为 64 MiB，编辑后可保存 DXF 副本。CADCraft 桌面可直接另存 DWG，也有 SVG、PNG 和 PDF 出口。双方均可保留部分 DXF 原始记录，DWG 转换与复杂实体仍有保真边界。 | [HyCAD 格式边界](benchmarks/dwg-open-2026-11.md) · [HyCAD DXF 保留代码](../third-party/cadcraft/crates/io/src/dxf_raw.rs) · [CADCraft I/O](https://github.com/storytold/cadcraft/blob/v0.20.1/crates/io/src/lib.rs) · [CADCraft 格式差距](https://github.com/storytold/cadcraft/blob/v0.20.1/docs/file-format-parity.md) |
| 桌面交付 | HyCAD Tauri 复用 Web 工作区和原生文件对话框，原生壳的现有 CI 覆盖配置与元数据检查。CADCraft 已发布 Windows、macOS、Linux 等原生 egui 安装包。HyCAD 的真实 WebView 烟测和三平台安装包发布仍需补齐。 | [HyCAD Tauri 配置](../apps/hycad-desktop-tauri/src-tauri/tauri.conf.json) · [HyCAD CI](../.github/workflows/unified-frontend-ci.yml) · [CADCraft 下载说明](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#downloads) |
| 扩展与维护 | HyCAD 有宿主无关的 `CadRuntime`、插件 API 和 WebSocket/CRDT 基础，适合继续接入多个宿主。协作工作区仍需产品验收，核心固定版与本地补丁也增加了合并和回归成本。CADCraft 已交付 CLI、桌面 JSON 控制协议和 MCP。 | [HyCAD 运行时](../hycad-runtime/src/lib.rs) · [协作服务](../hycad-collaboration-server/src/server.rs) · [核心补丁](../third-party/cadcraft/README.md) · [CADCraft 控制协议](https://github.com/storytold/cadcraft/blob/v0.20.1/docs/control-protocol.md) · [CADCraft CLI 与 MCP](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#agents-mcp-and-the-cli) |

11 月在上述 HyCAD 基线上以 LLVM 运行 `hycad-runtime` 和 `hycad-dwg` 的 Rust 测试，22 项通过。已有 Web 记录中，33.36 KiB 的 AutoCAD 样本和 2.00 MiB 的合成样本，冷打开首个几何帧 P95 分别为 0.796 秒和 3.409 秒，计时从已就绪的工作区选定文件开始。当时比较了上游发布说明与源码，同机 GUI、性能和完整文件对测待完成。 [测量环境与原始口径](benchmarks/dwg-open-2026-11.md#首帧测量)

## 当前命令改造

核心切换已完成。宿主通过 `hycad-runtime` 使用同一套文档和命令接口。 [运行时源码](../hycad-runtime/src/lib.rs)

| 范围 | 当前实现 |
| --- | --- |
| 权威与历史 | 一个 Session/Drawing；命令、图层、选择、捕捉和 Undo/Redo 共用运行时。原 commands/controller/model 和 SceneListener 已删除 |
| Web 交互 | 按钮、命令行、点和选区转发 Rust 会话；核心提供目录、别名、提示、参数语法、预览和命令步骤。旧 JS 状态机及 Rust CommandParser/CloudUiBridge/SnapManager 已删除 |
| 修改工具 | 移动、复制、旋转、缩放、镜像、裁剪、延伸、偏移、圆角、倒角、拉伸、打断、连接、分解、阵列已接入；后六项补上 Ribbon 按钮 |
| 图纸与显示 | WGPU、glyphon、UI 和部署链路保留；以 COW chunk 差异更新投影，符号表/块变化重建；对象 ID 由文档 handle 稳定映射，展开显示图元可追溯到原对象 |
| 文件 | 原 DXF 与投影一起通过版本化 rkyv envelope 交接；保存从权威文档导出。旧 ExportManager 的有损 DXF 拼接实现已删除，SVG/PDF/PNG 等显示导出单独保留 |
| 补丁 | 修复圆弧端点局部拉伸，补齐 3D 多段线和样条局部拉伸；Result 失败回滚、交互失败重新提示、no-op 保留 redo、TRIM/EXTEND Shift 临时互换与标注 override 生效 |
| 验证 | 核心回归覆盖几何、身份、历史、DXF、命令注册和错误恢复；浏览器按钮及 DWG 端到端结果见 [按钮审计](benchmarks/cadcraft-button-audit-2026-11-17.md) 和 [DWG 验收](benchmarks/dwg-open-2026-11.md)。AutoCAD 实机、真实桌面和大规模图纸仍待对测。 |

## 手工验收与后续修正

AutoCAD 对照先验证常规二维场景。优先使用少量高频操作和真实图纸，根据复现结果补充回归。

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

## GPUI 多端桌面客户端

首批建议面向 Windows x64、macOS arm64、Linux x86_64（Wayland 与 X11），交付本地优先的二维 CAD 工作区。拟建 `apps/hycad-desktop-gpui`，原生调用 `hycad-runtime`、`hycad-core` 与 `hycad-dwg`。GPUI 管理窗口、菜单、面板、焦点和系统交互，图纸业务由共享 Rust 运行时执行。GPUI 上游仍处于 1.0 之前，原型需锁定实际验证过的 GPUI 修订、依赖和 Rust 工具链。 [GPUI 平台与依赖说明](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md) · [运行时接口](../hycad-runtime/src/lib.rs)

### 复用接口与视口风险

- 每张打开的图纸有一个 `CadRuntime` 和一套历史。工具栏、命令行与鼠标走 `start`、`text`、`point`、`window` 等既有接口。界面消费 `CommandOutcome`，视口消费 `take_projection()` 的全量、增量和单帧刷新结果。选择、捕捉、保存和 Undo/Redo 直接调用共享接口。 [运行时与投影](../hycad-runtime/src/lib.rs) · [现有 WASM 宿主接线](../hycad-app-cloud/src/cloud_app/runtime.rs)
- `CadRenderer` 自持 WGPU `Device`/`Queue`，窗口构造函数接收 winit 窗口。以已有 `render_to_view` 验证离屏绘制与宿主合成，核对 WGPU 版本、设备与纹理归属、格式、同步及重建顺序。GPUI 公共 `surface` 的 `CVPixelBuffer` 入口受 Apple 平台条件约束，Linux 和 Windows 需各自验证 GPU 合成路径。每个窗口由 GPUI 驱动事件循环，原型须明确视口最终由谁呈现。CPU 读回用于诊断与连通性验证。 [HyCAD 渲染器](../hycad-core/src/renderer.rs) · [GPUI Surface 源码](https://github.com/zed-industries/zed/blob/main/crates/gpui/src/elements/surface.rs)
- 指针与捕捉先从 GPUI 逻辑坐标转换为视口局部的物理像素，再交给共享相机和命中逻辑。世界坐标保持 `f64`。GPUI 使用系统文本输入处理中文 IME，组合文本提交后再进入命令。CAD 图纸文字继续使用现有 glyphon/cosmic-text 与字体配置。 [共享坐标与字体规则](ARCHITECTURE.md)

### 交付阶段

| 阶段 | 实现 | 通过条件 |
| --- | --- | --- |
| 1. 视口原型 | 用真实 DXF 和中文标注验证 GPUI 面板与 WGPU 视口同窗合成。接通滚轮、平移、框选、OSNAP 和命令输入，记录 GPU 路径及生命周期。 | 三平台实测菜单和面板遮挡、跨屏 DPI、最小化与恢复、缩放锚点、中文 IME 和视口重建。100k 同场景记录帧时间、峰值内存和每帧拷贝量，平移/缩放 P95 按现有 16.6 ms 目标评估。 [大场景预算](#待验证预算) |
| 2. 最小可用客户端 | 增加原生打开/拖放、命令行、图层与属性面板、选择/捕捉、LINE/CIRCLE、MOVE/TRIM 和 Undo/Redo。后台准备图纸，当前打开任务解析成功后才提交。复用 `hycad-dwg` 与打开报告，保存 DXF 副本。保存用同目录临时文件原子替换，关闭或切换图纸时提示未保存修改。 | 断网完成 DXF/DWG 打开、编辑、撤销、保存和重开，与 Web 操作配方比较几何、句柄、图层、选择和历史。核验取消或打开失败后仍可编辑原图，保存失败时保留旧文件与未保存修改，并覆盖快速连开和中文路径。 [操作配方](../apps/hycad-web-ui/tests/fixtures/cadcraft-buttons.json) · [DWG 解码器](../hycad-dwg/src/lib.rs) |
| 3. 桌面预览发布 | 加入恢复副本，建立目标 OS 原生 CI、安装包与校验和。首批建议 Windows MSI 签名、macOS DMG 签名及公证、Linux `.deb`，记录各平台运行依赖。 | 干净机器安装后离线启动，核验快捷键、剪贴板、崩溃恢复和版本回退。Windows 验证分数缩放，macOS 验证 Retina 与 `⌘`，Linux 分别验证 Wayland 和 X11。发布前核对 GPUI、字体与 DWG 依赖的许可随包交付。 [仓库许可证说明](../LICENSING.md) |

三平台视口与输入原型通过后再扩展完整界面。若某平台暂时只能靠持续 CPU 读回或无法满足交互预算，GPUI 先作为预览，Tauri 继续作为桌面构建入口。安装包、文件往返、输入和恢复实测达标后，再决定桌面默认入口。 [现有 Tauri 入口](../apps/hycad-desktop-tauri/README.md)

## 大场景渲染与加载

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

## 持续回归与后续能力

- 导出区分原生、近似和拒绝；不静默丢实体，错误聚合为 `export_failed / failed_entities`，硬失败不输出部分文件。曲线采样、PNG 文字块、INSERT 占位不视为全保真；检查 PDF/PNG 实际可见及 parse→modify→export→parse。
- 复杂实体边界与命中一致；精度配置传播至 kernel/processor 并使缓存失效；Spline、Hatch 孔洞和各类边、嵌套块与属性保持显示和文件语义。
- CRDT diff 检查稳定 Add/Modify/Delete、幂等、并发和乱序；曲面检查参数域内外环；parser 恢复需定位损坏上下文，不伪造默认实体。
- 协作/离线在稳定 ID 与版本化提交后推进：权限、持久化、断线重连、冲突恢复和协作 Undo 独立验收，不能直接恢复整份本地快照。
- 更完整的约束与 3D 在二维工作流通过验收后立项，按目标用户场景和独立的数值预算推进。
- 部署、HTTPS/WSS、跨源隔离、鉴权限流、健康检查与回滚按[部署说明](../deploy/homelab/README.md)执行；QA 和回退随每阶段实施。

## 验证与维护

按行为边界小批修改，附复现和必要回归。仅在实际运行后记录已验证；文档只保留当前架构、这份计划和原始调研证据，历史设计从 Git 查，不再新增专项看板或完成总结。

```bash
cargo test --locked -p hycad-runtime -p hycad-dwg
```

使用仓库指定的 Rust stable。更多构建与守卫入口见[当前架构](ARCHITECTURE.md)和[中文 README](../README.zh-CN.md)。
