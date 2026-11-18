# 架构升级计划

> 更新于 2026-11-18。运行时、渲染与发布约束见 [当前架构](ARCHITECTURE.md)。

## HyCAD 与 CADCraft 对比

以 HyCAD `03e50dc` 和上游 `storytold/cadcraft` 的发布版 `v0.20.1` 为基线。HyCAD 的命令、几何和权威文档来自固定的 CADCraft `a3d9348`（当时的 workspace 版本为 `0.17.0`），有本地补丁。两者的基础绘图能力有共同来源，差异主要体现在宿主、渲染、文件工作流和功能接入。 [核心来源与补丁](../third-party/cadcraft/README.md) · [CADCraft 发布记录](https://github.com/storytold/cadcraft/releases/tag/v0.20.1)

HyCAD 目前更适合自托管 Web 工作区，以及浏览器中直接打开 DWG、编辑后交付 DXF 的场景。CADCraft 的原生桌面分发、DWG 写回、布局出图和自动化入口更完整。CADCraft 的路线图仍将自身标为 pre-alpha，生产图纸的往返结果需要按样本验证。 [CADCraft 路线图](https://github.com/storytold/cadcraft/blob/v0.20.1/ROADMAP.md)

| 维度 | HyCAD 的现状及相对差异 | 依据 |
| --- | --- | --- |
| 浏览器与自托管 | 两者都有 WASM 工作区。HyCAD 提供 Cloudflare、homelab 的打包部署路径，并处理压缩引擎分块、校验、缓存和 WebGL2 回退。明确的功能差异是 HyCAD 可在浏览器内用 Worker 解码本机 DWG、取消并查看打开报告，图纸字节留在本机。CADCraft `v0.20.1` 的 Web 构建停用 DWG 桥。 | [HyCAD 架构](ARCHITECTURE.md) · [DWG 验收](benchmarks/dwg-open-2026-11.md) · [CADCraft DWG 构建配置](https://github.com/storytold/cadcraft/blob/v0.20.1/crates/dwg/build.rs) |
| 渲染与中文图纸 | HyCAD 有独立 `CadRenderer`、局部几何投影、大坐标处理，以及随发行物提供的中文和符号字体。它们为 Web 图纸显示和后续桌面复用提供了基础。主引擎 WASM 仍有 23.99 MiB（优化后、传输压缩前），DWG 交接仍在主线程解析中间 DXF。大图流畅度、字体保真和启动速度都待同条件对测。 | [渲染与字体契约](ARCHITECTURE.md) · [DWG 首帧测量](benchmarks/dwg-open-2026-11.md) |
| 二维绘图与编辑 | HyCAD 已核验绘图、修改、基础标注、图层、框选与撤销的实际入口，并有错误回滚等本地补丁。CADCraft 的桌面端有更完整的夹点与属性编辑、图纸空间视口、页面设置、矢量 PDF 出图和参数化约束工作流。核心命令可调用、图纸记录可保留、界面可完成操作分别需要证据。 | [HyCAD 按钮审计](benchmarks/cadcraft-button-audit-2026-11-17.md) · [CADCraft 功能清单](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#what-works-today) |
| 文件互通 | HyCAD 正式工作区的保存和导出走 DXF。DWG 输入上限为 64 MiB，编辑后可保存 DXF 副本。CADCraft 桌面可直接另存 DWG，也有 SVG、PNG 和 PDF 出口。双方均可保留部分 DXF 原始记录，DWG 转换与复杂实体仍有保真边界。 | [HyCAD 格式边界](benchmarks/dwg-open-2026-11.md) · [HyCAD DXF 保留代码](../third-party/cadcraft/crates/io/src/dxf_raw.rs) · [CADCraft I/O](https://github.com/storytold/cadcraft/blob/v0.20.1/crates/io/src/lib.rs) · [CADCraft 格式差距](https://github.com/storytold/cadcraft/blob/v0.20.1/docs/file-format-parity.md) |
| 桌面交付 | HyCAD Tauri 复用 Web 工作区和原生文件对话框，原生壳的现有 CI 覆盖配置与元数据检查。CADCraft 已发布 Windows、macOS、Linux 等原生 egui 安装包。HyCAD 的真实 WebView 烟测和三平台安装包发布仍需补齐。 | [HyCAD Tauri 配置](../apps/hycad-desktop-tauri/src-tauri/tauri.conf.json) · [HyCAD CI](../.github/workflows/unified-frontend-ci.yml) · [CADCraft 下载说明](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#downloads) |
| 扩展与维护 | HyCAD 有宿主无关的 `CadRuntime`、插件 API 和 WebSocket/CRDT 基础，适合继续接入多个宿主。协作工作区仍需产品验收，核心固定版与本地补丁也增加了合并和回归成本。CADCraft 已交付 CLI、桌面 JSON 控制协议和 MCP。 | [HyCAD 运行时](../hycad-runtime/src/lib.rs) · [协作服务](../hycad-collaboration-server/src/server.rs) · [核心补丁](../third-party/cadcraft/README.md) · [CADCraft 控制协议](https://github.com/storytold/cadcraft/blob/v0.20.1/docs/control-protocol.md) · [CADCraft CLI 与 MCP](https://github.com/storytold/cadcraft/blob/v0.20.1/README.md#agents-mcp-and-the-cli) |

本次在 HyCAD 基线上以 LLVM 运行 `hycad-runtime` 和 `hycad-dwg` 的 Rust 测试，22 项通过。已有 Web 记录中，33.36 KiB 的 AutoCAD 样本和 2.00 MiB 的合成样本，冷打开首个几何帧 P95 分别为 0.796 秒和 3.409 秒，计时从已就绪的工作区选定文件开始。本次比较了上游发布说明与源码，同机 GUI、性能和完整文件对测待完成。 [测量环境与原始口径](benchmarks/dwg-open-2026-11.md#首帧测量)

## 后续改进优先级

| 优先级 | 交付 | 验收 |
| --- | --- | --- |
| P0 | 固化正式工作区的高频编辑和文件往返。优先补 TRIM/EXTEND/STRETCH、取消和 redo、嵌套块、中文标注及布局记录；引入有授权的建筑、机械、测绘图纸。 | 从打开、编辑、撤销到保存重开核对几何、句柄、图层、布局、文字与可见结果。对未知记录报告保留或损失。 [手工验收](#手工验收与后续修正) |
| P0 | 巩固浏览器 DWG 优势。对网络冷启动、DWG 解码、主线程交接分别计时，优先压缩已测出的阻塞与峰值内存；把打开报告的实体损失和外参限制放到用户可见处。 | 同图复测冷/热打开、取消、超限、损坏重试，并补 10–64 MiB 真实样本、峰值内存和首个可编辑时刻。 [DWG 验收](benchmarks/dwg-open-2026-11.md) |
| P1 | 做 GPUI 原生桌面原型，同时比对固定核心与上游发布版。对照本地补丁清单，按共享回归结果选择性移植上游修复。 | Windows、macOS、Linux 实测同一最小工作流和 GPU 合成。核心升级通过现有命令、投影和 DXF 回归。 [GPUI 路线](#gpui-多端桌面客户端) · [上游差异](https://github.com/storytold/cadcraft/compare/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6...v0.20.1) |
| P1 | 补二维生产工作流。先交付布局/图纸空间、视口比例和矢量 PDF，再按真实交付需求评估原生 DWG 写回与 Xref。 | 用带多个视口、不同图层和中文标题栏的实图检查比例、裁切、字体与线宽。DWG 写回需经独立读取器和真实图纸往返验收，报告不可写记录。 |
| P2 | 扩展大图与自动化。按实测瓶颈做分块驻留、增量上传和可见提交；先给共享运行时提供可回放的 CLI 查询、转换和命令入口，协作以稳定事务为前提。 | 保存 Web 与桌面同图基线。CLI 回放的几何、句柄和撤销与界面一致；协作逐项核验权限、持久化、重连与冲突恢复。 [大场景计划](#大场景渲染与加载) |

性能对照固定同机、同图纸哈希、字体、视口和 DPI，记录版本、GPU/驱动与后端。区分应用冷启动、首个有几何帧和首个可编辑时刻，冷/热各至少 30 次。报告 P50/P95、交互帧时间、峰值内存及往返差异；保真和选择正确性通过后再比较速度。 [现有测量流程](benchmarks/dwg-open-2026-11.md#首帧测量)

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
cargo test --locked -p hycad-runtime -p hycad-dwg \
  --config 'profile.test.codegen-backend="llvm"'
```

Cranelift SIMD 不支持时临时用 LLVM，不修改项目默认 profile。更多构建与守卫入口见 [ARCHITECTURE](ARCHITECTURE.md) 和[根 README](../README.md)。
