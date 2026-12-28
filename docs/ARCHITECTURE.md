# HyCAD 当前架构与工程约束

> 更新于 2026-12-21。本文维护当前入口及其契约。后续任务见[升级计划](UPGRADE.md)，历史方案见 Git 记录。
>
> **工作区边界**　DWG 在本机打开，保存和导出均生成 DXF 副本。块编辑期间先选择提交、放弃或继续，处理完块后另行确认写出整图。布局中双击视口可编辑模型，双击外部返回纸空间。验收入口见[升级计划](UPGRADE.md#后续改进优先级)。

## 1. 正式入口与资源归属

| 范围 | 当前实现 |
| --- | --- |
| 正式工作区 | `hycad-app-cloud/index.html` 与 `web/modules/*`，包含 Ribbon、命令行、图层和视口交互 |
| Web 发布 | `apps/hycad-web-ui` 使用 Vite；根 `/` 跳转到 `/workspace/index.html?source=canonical-workspace` |
| React 诊断 | 仅 `/?surface=render-test` 加载 `RenderTestApp`；不能成为第二套产品命令实现 |
| 桌面 | Tauri v2 使用相同 `out/`，原生入口注册文件、对话框和剪贴板插件；尚不是原生文档引擎或原生 GPU 视口 |
| 渲染 | 正式与诊断入口使用同一个 Rust/WASM `CadRenderer` 实现；不同页面不共享文档实例 |
| 文档和命令 | `hycad-runtime::CadRuntime` 持有固定版本 CADCraft Session/Drawing，统一命令、选择、捕捉与撤销；CloudApp 的 Scene 和 Renderer 是显示投影，WebAppState 是宿主显示状态。旧 commands/controller/model 已退役 |

`hycad-app-cloud` 是源码目录名；旧 Next 选型、React 默认产品壳、`/cloud-shell/` 和 compat 切换路线已失效。

构建链为 `build-cloud-wasm.cjs → 生产 Binaryen -O3 → sync-workspace-assets.cjs → Vite out → Web/Tauri`。生产构建使用固定版本优化器；开发启动跳过 Binaryen，避免重复优化延迟。同步脚本把工作区和解析 worker 指向同一份引擎包；`public/workspace`、`public/engine`、`public/ui-fonts` 和 `out` 均为可再生产物，只修改源文件。文件选择/drop 只有工作区的一条 JS→WASM 边界，不重新引入 body 监听器、旧 service worker 或第二套缓存生命周期。

开发命令见[中文快速开始](../README.zh-CN.md#快速开始)，安装、代理、升级与版本回滚见[部署说明](../deploy/homelab/README.md)。

## 2. 文档、命令与接口契约

浏览器启动优先下载和验证引擎分块。单个分块超时后会重试，并可从独立的同源地址补下载该分块。分块恢复耗尽时自动切换到完整 WASM。所有路径均校验 SHA-256，通过校验的分块和完整引擎可在同源缓存中复用。下载中持续收到数据时允许超过三分钟，单个无数据请求仍受空闲超时限制。

- 一个打开的文档只允许一个写入权威和一套提交历史；渲染数据始终是可重建投影。文档模式切换前必须验证身份、事务、保存和恢复，禁止两个文档双向覆盖。
- 按钮、文本、点和选区经 `web/modules/command_ui.js → CloudApp → CadRuntime` 进入同一个 Session；原 WASM 绘图/编辑函数保留为参数转发。`cloud_app::runtime::sync` 只更新显示投影；COW chunk 未变时不转换实体，普通局部编辑返回 GeometryDelta，符号表或块改变时重建显示。不得从显示数据反写权威文档。
- UI 收集输入、显示 prompt/options 与结果；领域层决定几何、交互步骤和提交。平台适配只处理坐标、键盘、IME、文件和剪贴板。
- 命令目录和别名来自 Rust 核心；正式入口已连接 EXTEND、STRETCH、BREAK、JOIN、EXPLODE、ARRAY，新增相应修改按钮。移除手写 JS 命令分派、坐标语法和各命令阶段状态。命令名和编译通过仍不代表全部边界场景已验收。
- 结果区分等待输入、提交、状态变化、无变化、取消、不支持和失败。空 delta 不显示“已修改”；校验失败不能锁死命令系统或污染历史。
- 多选和拖放按顺序解码。每个标签保留独立的 CadRuntime、历史、选择与视图，切换时共用同一个渲染器。保存和导出共用 `prepare_save`。一次性凭据持有标签、主图实例、已提交的 Arc、修订、模型视图和用途。选择目标后才序列化。Tauri 用原生对话框分配一次性目标，同目录临时文件写完并同步后[原子替换](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist)。浏览器等[写入流关闭](https://developer.mozilla.org/en-US/docs/Web/API/FileSystemFileHandle/createWritable)成功。`finish_save` 仅为仍匹配的保存更新基准，下载、导出、取消和陈旧回执保留修改标记。
- 显示空间、编辑空间和活动视口共同标识投影。布局走 CADCraft 纸张及视口裁切，背景没有实体句柄。单页出图使用 `build_plot`，按布局、A3 或 A4 的纸面单位生成矢量预览与 PDF，保留边距、视口比例和文字轮廓。报告不支持的图元或展开超限时拒绝下载。
- `edit_layers` 先核对版本与全部层名，一次提交和撤销。锁定只更新元数据与选择。简单模型的显隐合并一次刷新，含块、布局或已展开样式的图走完整投影。
- Save/Save As 区分取消与成功；Undo/Redo 作用于已提交事务，按钮状态跟随真实历史栈；Delete 使用当前选择快照；重复命令按钮不创建重复会话；命中和 Select All 使用共同选择策略。
- 关键 WASM `get_*` 响应携带 `schema_version`、`build_id`；required exports 与结构由契约测试保护。协议破坏性变更须有兼容窗口，HTML/JS/WASM 必须来自同一版本。
- CADCraft 保留 DXF 原记录与模型视图。默认 Worker 解析有序组码，按 `HYTAG002` 编码（兼容接收 `HYTAG001`），每块至多 16,384 组，确认后发送下一块。接收端校验序号、末块、类型和累计展开预算，在独立候选中分批映射、放置实体、投影、生成批次和上传。每次最多处理 2,048 个显示实体或 8,192 个绘制实例。取消或解析失败终止该任务，不在主线程重试。激活前再核对任务和取消状态。输入上限为 DXF 256 MiB、DWG 与中间 DXF 各 64 MiB。组码和显示实体设有额外容量限制。
- `?open=snapshot` 用于对照。当前 `HYDOC005` 仍携带源 DXF 和显示几何，读取 `HYDOC001–004` 时从内嵌源文件重新投影。仅含几何的旧快照用于诊断导入。
- 正式 Web 与 Tauri 的本地打开使用同一 DWG Worker。独立 `hycad-dwg` WASM 按需加载，通过有界 DXF 桥复用权威文档与显示链路。DWG 可取消，Worker 出错或超时后终止，先前文档和历史保留。成功时提供打开报告，编辑结果可导出 DXF 副本。版本、限制及验收见 [DWG 打开计划](benchmarks/dwg-open-2026-11.md)。
- 普通失败和被拒绝的交互输入恢复当前输入前文档；无变化保留 redo。多点连续命令使用核心的提交/分组语义，Esc 丢弃未提交输入；交互失败保留有效提示。Arc STRETCH、交互错误反馈、普通 Result 错误回滚和 no-op 历史为本地补丁，来源与补丁清单见 [core README](../third-party/cadcraft/README.md)。
- 热路径使用 bytes，结构化持久化采用 rkyv，协议互通使用 protobuf/prost；CRDT 传输保留版本头与兼容策略。更换格式必须验证读写和历史数据迁移。
- Tauri capabilities 仅授予实际所需文件、对话框和剪贴板权限；CSP/COOP/COEP/CORP 在静态服务、代理和桌面边界保持一致。公开协作服务前验证权限、限流、传输与持久化。

- 工作区默认在最后一次修改约 3 秒后将已提交的 DXF 备份写入当前站点的 IndexedDB，连续编辑最长等待 20 秒触发一次。可在 Recovery 关闭。每个标签独立，保存回执和恢复副本版本分别校验。未完成的块编辑不写入恢复副本，清除站点数据或存储不足会影响恢复。
- MSPACE 下输入使用模型相机，渲染仍使用纸面相机。活动视口裁切后保留顶层模型句柄，拾取和捕捉使用共享几何的只读过滤视图。非活动视口与纸面辅助线不提供模型句柄。

## 3. 选择、坐标、帧与缓存

- 选择命中、Window/Crossing 和 OSNAP 查询权威文档；选区作为选区输入 STRETCH/TRIM/EXTEND，不能只传实体 ID。选择 `apply / preview / clear` 明确 modifier、mode、source 和 generation。正式提交统一更新选择、高亮和重绘；预览不写历史，no-hit 的清空策略与 reason code 显式化。
- 框选方向按画布物理像素的横向位移决定。未旋转时使用矩形查询，旋转时反算四角并走多边形查询，保留首角供 TRIM/EXTEND 判断拾取点。预览与释放都直接查询 CADCraft，按源句柄高亮全部部件。历史 `ff_selection_worker` 参数不再改变框选路径。
- 释放时重算最终坐标。切图、相机导航、失焦与取消清理拖框、预览与暂存输入。实时缩放通过结构化 `realtime_zoom` 状态和核心 dy 接口驱动。
- CADCraft 命令返回显示刷新请求。`REGEN` 和 `REGENALL` 各触发一次完整显示投影，更新空间索引并重传 GPU 实例。`REDRAW` 请求呈现一帧。相机移动和 OSNAP 复用当前投影。导航稳定后对图案及曲线填充按当前像素和带余量的视区更新，保留每个填充 8,192 段预览预算。通知层不得改变画布布局或拦截鼠标。
- 模型空间线型按 DXF 图纸单位及 `LTSCALE × 实体线型比例` 计算。CADCraft 展开显示线型、宽多段线及填充边界，同一源对象生成的图元保留源 handle。普通线型在打开、修改、缩放和重生成时保持相同图纸长度。[AutoCAD 2027 线型规则](https://help.autodesk.com/cloudhelp/2027/ENG/AutoCAD-Core/files/GUID-20B4D4B3-1220-426A-847B-5BBE36EC6FDF.htm)
- CADCraft 持有视图中心、可视范围、旋转和视图历史。滚轮在同一帧依次处理各个指针锚点，连续滚动或中键拖动各记录一个 Previous 视图。窗口缩放沿当前屏幕轴计算。画布尺寸变化保留世界中心和可视高度。
- CAD 世界几何和选择边界保留 `f64` / `Float64Array`；GPU `f32` 只能是显示派生数据，不能反写权威几何。
- WGPU 以坐标高位和余量存储实例，先减世界视图中心，再旋转、投影。线条和圆的线宽与抗锯齿按物理像素计算。圆弧、椭圆、样条和带弧多段线在缩放稳定后按屏幕容差重建，细分受 CADCraft 采样上限约束。
- 所有指针、滚轮、平移、选择、捕捉和命令输入进入 WASM 时统一使用 backing-store 像素，比例为 `canvas.width / rect.width`、`canvas.height / rect.height`，不得直接乘 DPR。
- backend、AA、bundle、overlay 与单源选择着色由同一帧策略决定。帧开始捕获失效 generation；帧结束不能清除帧内新产生的失效。
- 浏览器自动模式优先使用硬件 WebGPU。有 WebGL2 时，先用独立 4 × 4 画布核对 WebGPU 清屏颜色，无法呈现则切到 WebGL2。若 WebGPU 仅提供回退适配器，且 WebGL2 可用并通过浏览器性能探测，工作区使用 WebGL2。
- 延迟重建先于同帧 culling、AABB 上传和 indirect 参数准备；buffer、bundle 与派生绘制数据必须同代。实质更新推进 generation；缓存 key 包含相关 generation 和 sample/AA 配置。
- RAF 只消费 `CloudApp::needs_render()`；有限待处理工作保持调度直到收敛，再真正 idle。输入合并，React 不持有整图纸、逐帧数据或 GPU 资源，诊断 scheduler 不接管产品调度。
- 空缓冲、设备恢复、overlay 更新、resize 和陈旧 cache 均有失效与有界恢复；非空场景无 draw call 必须诊断。GL/safe 降级应稳定，不能在同会话抖动。

## 4. 字体与图纸文字

- UI 字体来自固定版本 Fontsource 包，构建自动生成同源 WOFF2；不依赖运行时 CDN 或人工复制发布文件。
- TEXT/MTEXT 和普通标注标签经同一 TextStyle/MTEXT 控制解析进入 `CadRenderer` 的 glyphon + cosmic-text GPU 路径，与线、面和选择覆盖在同一帧提交；导入标注保留原匿名块画面。复杂核心实体的显示列表可提供向量几何，但不增加 Canvas 2D 文字覆盖或独立坐标系；原字体、旋转和复杂标注仍需实图验收。
- `CAD_Compat_2026.json` 定义基础字体 Roboto、Noto Sans SC、Noto Sans Symbols2 和各自的许可与 SHA-256。Web/Tauri 工作区就绪后，从同源内容寻址资源后台加载 Noto Sans SC，校验后自动重绘已打开图纸；原生和单独构建的 WASM 仍使用内嵌字体。发布校验限制启动引擎的压缩分块总量为 8 MiB。
- 运行时字体先在隔离 fontdb 校验 OpenType face/family，再提交共享 FontSystem；内容指纹去重，并失效布局缓存和 atlas。FontSystem 每 renderer 初始化一次，原生系统字体只扫描一次。
- 当前 glyphon 0.11、cosmic-text 0.18、wgpu 29 的兼容组合单独治理；依赖迁移不与字体行为改造捆绑。仓库 glyphon 适配提供屏幕旋转、分页图集和超页字形的同字体轮廓，同一文字 pass 合成。
- 仅 DXF 插入点/对齐点经过相机变换，局部对齐偏移保持屏幕像素；屏幕角为 `-(entity_rotation + camera_rotation)`，绕插入点屏幕投影旋转。
- parser 还原 TEXT Middle/Aligned/Fit 与 MTEXT X 方向；MTEXT group 50 按弧度处理，仅作为旧角度形式回退。旋转文字按四角保守 bounds 剔除。
- 字号满足 `screen_font_px = abs(drawing_text_height * view_scale)`，不设 3px 最小或 64px 最大钳制；静止时小于 0.5 物理像素可剔除。交互期间暂缓绘制小于 4 物理像素的文字，结束后恢复完整帧。
- 排版使用固定 em。文字内容、样式、高度、图纸和字体版本决定布局复用，相机只改变最终 scale 和位置。字形边界独立于排版缓存保留，用于筛选候选，缺少边界时由字形级裁剪判断。当帧布局持有到绘制编码，缓存限额约束闲置布局。
- 字形图集按实际字形分配，在同一帧内提交多个页面并锁定当前绘制使用的字形。每个 renderer 最多 8 页，每页最大 2048²，遮罩与彩色纹理的名义上限共 160 MiB。单个字形超出页尺寸时用相同字体轮廓绘制；资源上限导致局部缺字时报告降级，由后续视图或数据变更触发重试。
- stats 报告候选输入、亚像素和屏外剔除、空字形、图集拒绝、提交的栅格与轮廓字形、图集页数和纹理字节数，以及字体就绪和缺字。画布回归单独验证首帧实际像素。

### 文字显示与 DXF 保真

- 默认的“HyCAD 舒适阅读”使用 Roboto 排英文和数字，Noto Sans SC 排中文，Noto Sans Symbols 2 补充工程符号。“原图兼容”按原字体族名、文件名或 PostScript 名匹配已加载字体，并检查字符覆盖。缺字或缺少原字体时使用内置字体。SHX 使用替代字体。切换只更新本地偏好与排版缓存。
- 含嵌套箭头或组码 12 偏移的标注由 CADCraft 展开几何，保留匿名块内文字与覆盖值。舒适阅读模式允许相邻尺寸数字沿基线移动最多半个字高以减少遮挡，原图兼容保留原有位置。两者都不改写尺寸数据。
- [TEXT 组码 41](https://help.autodesk.com/cloudhelp/2023/ENU/AutoCAD-DXF/files/GUID-62E5383D-8A14-47B4-BFC4-35824CAE8363.htm) 作为实体有效字宽应用一次。[字宽因子](https://help.autodesk.com/view/OARX/2026/ENU/?guid=OARX-RefGuide-AcDbText__setWidthFactor_double) 同时缩放字形和横向推进量，高度保持独立。FIT 按两点距离调整宽度，ALIGNED 等比调整宽高。
- [MTEXT 组码 41](https://help.autodesk.com/cloudhelp/2024/ENU/AutoCAD-DXF/files/GUID-5E5DB93B-F8D3-4433-ADF7-E92E250D2BAB.htm) 给出换行宽度。先处理局部 `\W`、`\T` 和 `\H`，再换行和对齐。组码 44 控制行距。重排后按实际行高定位，不用旧的组码 43 截断文字。
- [TSSDENG.SHX 钢筋代码](https://www.gstarcad.com/cmsDetail/24070/) 仅在对应字体范围内将 `%%130` 到 `%%132` 显示为 ⅠΦ、ⅡΦ、ⅢΦ。[不同字库对后续编号的解释有差异](https://www.gstarcad.com/cmsDetail/12205/)，`%%133` 和未识别的代码原样显示。内置字体缺少 ⌀ 时用 ∅ 显示。正式 DXF 保存沿用文档中的原文本、控制串、字体和大字体记录。仅含几何的诊断输入只能重建现存的样式字段。
- `scripts/run_text_stack_canary.sh` 验证排版、字形、符号与保存往返。Web 端的 `rendering-hidpi.spec.ts` 在 2 倍像素密度下直接测量画布墨迹，用相同文本的正常字宽校验 0.68、0.70、0.75、0.80 和 0.82。

## 5. 验证与发布

纯文档整理检查引用和守卫；领域、渲染、字体、构建变更运行对应 Rust/前端测试与正式工作区 E2E。Web/Tauri/E2E/visual 默认从当前源码生成 WASM；只有显式 `*:prepared` 复用同流水线已构建包。本地开发、测试、CI 和正式发布统一使用 Rust stable 与默认 LLVM 后端。

仓库的 [Rust 工具链](../rust-toolchain.toml) 同时安装 `rust-analyzer` 和 `rust-src`。若编辑器在 `HatchEdge` 等枚举变体上报告 `E0220`，先在仓库根目录运行 `cargo check --locked -p hycad-core-types --all-targets` 和 `rust-analyzer --version`。[Zed 默认优先使用 PATH 中可运行的分析器](https://zed.dev/docs/languages/rust#binary)。本次独立版 `0.3.3154` 对 `rkyv::Deserialize` 生成的匹配代码有误报，工具链版 `1.100.1` 复测通过。切换版本后重启 Rust 语言服务，保留全部诊断。

本轮按钮逐项证据与保留边界见 [CADCraft 按钮审计](benchmarks/cadcraft-button-audit-2026-11-17.md)；按钮目录存在或仅 start/cancel 不作为完整功能通过的依据。

回归覆盖选择 modifier/no-hit/取消、乱序预览、DPR 2/非等比 backing ratio/尺寸上限、大坐标、帧内失效、有限收敛、stale cache、设备恢复和后端回退；文字覆盖 1x→100x 线性比例、中英文/符号、样式、旋转与可视结果。

性能 D8 约束同场景、同环境、同指标的 P95 回退 ≤ 8%；parser 的 `total_ms` 和 CPU 模拟 `first_frame` 不是浏览器渲染。parity 脚本只做静态 token 检查，不能代替 Web/Tauri 行为验收。合成 JSON、历史基线与样例通过均不是当前产品实测完成。

### Error Budget / Canary / Freeze / Rollback

| 门槛 | 契约 |
| --- | --- |
| SLO | `black_frame_rate ≤ 0.2%`；`command_failure_rate ≤ baseline + 1.0%`；恢复延迟 P95 ≤ 120 ms；选择事务回放一致率 ≥ 99.995% |
| 回放 | 每个候选版本至少 `50,000` 次固定场景交互，保存 seed/step、版本、环境、原始结果；不可恢复空白帧判失败 |
| Error Budget | 周期 28 天；不可恢复空白帧为 critical burn，同问题反复回退为 major burn；耗尽即 Freeze 功能发布，只允许可靠性/安全修复，事件复核后解冻 |
| Canary | `canary → 10% → 50% → 100%`；每阶段无 SLO 违规、无未解决 critical incident、适配与治理门禁通过才推广 |
| Rollback | 黑帧或命令失败率越界、恢复延迟较基线回退 >20%、同阶段反复 canary_blocked 即回退；关闭 selectionOverlay → GL 安全模式 → 完整稳定产物 |
| 发布证据 | clean checkout 产物、build_id/schema_version、SHA-256 与团队签名；真实 canary JSON、门禁结果、E2E/可视与桌面烟测、诊断包和回退步骤 |

门禁命令：`python3 scripts/check_error_budget_policy.py`；`python3 scripts/check_release_slo_canary_gate.py <metrics.json>`。选择基准使用 [固定样本](benchmarks/autocad_selection_usability_baseline_2026.json) 与 `check_autocad_usability_benchmark.py`；sample 仅检查格式/阈值，不作为放量证据。

故障直接在 `/workspace/index.html` 添加诊断参数（根重定向不保留任意 query），可用 `?backend=gl` 对照。记录 `get_render_stats`、feature flags、backend/AA/fallback reason、图纸/hash/视口、浏览器/GPU/backing-store 和 console；区分数据为空、draw 未提交与 cache 代次不符。回滚 HTML/JS/WASM 整套产物，旧 compat 路由不作回退。

## 6. 遥测契约

这些是事件契约，不宣称每条产品路径已具备完整采集。指标标签限定低基数枚举；frame ID、cache hash、时间、缺失导出、文档/租户标识只进日志/trace，不能成为 metric tag。指标保留至少 30 天，事件日志/trace 至少 14 天。

| 事件 | 必需字段 | 告警条件 |
| --- | --- | --- |
| `render.blank_frame_suspect` | backend、aa_profile、draw_calls、instance_count、frame_id（log-only）、scene_generation | 非空实例但无 draw call；连续 >3 帧为 critical |
| `render.cache_stale_mismatch` | cache_key_hash（log-only）、buffer_generation、bundle_generation、backend | 60 秒重复 >5 次 |
| `selection.no_hit` | reason_code（empty_pick/locked_layer/tolerance_small/not_selectable/unknown）、modifier（replace/add/toggle）、mode（pick/window/crossing/command）、pick_tolerance_px | unknown >1% |
| `runtime.export_degraded` | missing_exports（采样，log-only）、pkg_version、fallback_mode（webgpu_primary/gl_fallback/safe_mode） | 生产出现即 warning |
| `runtime.backend_fallback` | backend（webgpu/gl/safe）、aa_profile（msaa/post_aa/off）、fallback_reason（webgpu_available_but_no_adapter/device_lost/webgpu_unavailable/webgl_unavailable）、adapter_status（webgpu_ready/webgpu_available_but_no_adapter/webgpu_unavailable/device_lost/unknown）、at_ms（log-only） | 同场景/session 重复 warning，同会话 profile 抖动 page |
| `release.canary_blocked` | slo_name（black_frame_rate/command_failure_rate/recovery_latency_ms）、current_value、budget_remaining、phase（canary/10/50/100） | 阻断发布并建立 incident |
| `sync.offline_queue_flushed` | doc_id_hash（log-only）、queue_depth_before、flushed_ops、batch_bytes、flush_result（success/retry/drop）、latency_ms | 5 分钟 retry >3 次 warning，生产 drop 即 page |
| `security.offline_license_blocked` | feature（edit_2d/export_2d/sync_delta/cloud_solver_3d）、tier（online_full/offline_2d_edit/offline_readonly）、license_state（valid/grace_period/expired/revoked/missing）、reason_code（license_blocked/license_expired/offline_lease_stale/encrypted_store_required/readonly_tier_blocks_edit_or_export） | 活跃付费租户 license_blocked warning，发布后阻断比例 >5% page |
