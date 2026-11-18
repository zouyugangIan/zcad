# HyCAD 打开 DWG 实施计划

## CADCraft 如何打开 DWG

1. 桌面版把文件读取和文档构建交给后台线程。渲染线程显示打开进度，等待后台把图纸交给会话。[后台打开](https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/ui-egui/src/opening.rs)
2. `cadcraft_io::read_source` 先看文件头的 `AC10xx` 签名，再将 DWG 字节交给 `cadcraft_dwg::decode`。应用配置了解码子进程时，桥接以有界 IPC 传输字节，处理超时及子进程退出。[I/O 分流](https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/io/src/lib.rs#L76-L100) · [子进程](https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/dwg/src/worker.rs)
3. `acadrust` 解出文件头、压缩节、对象索引及实体。CADCraft 用 `failsafe` 保留还能读出的记录，拒绝无法读取对象流的文件。随后修正合并单元格、排序句柄、代理对象和 MTEXT 等已知差异，写入有字节上限的 ASCII DXF，将读取备注附到文档。[DWG 桥](https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/dwg/src/lib.rs)
4. CADCraft 的 DXF 映射重建图层、块、实体、布局、扩展字典和其它受支持数据。引擎打开该文档时优先恢复有效的保存视图，否则适配模型范围。上游 Web 构建明确排除了 DWG 桥。HyCAD 引入的是固定版本的 DXF 映射和文档核心。[格式与已知缺口](https://github.com/storytold/cadcraft/blob/v0.20.1/docs/file-format-parity.md) · [HyCAD 的 CADCraft 依赖](../../third-party/cadcraft/README.md)

## HyCAD 实施顺序

| 阶段 | 实现 | 检查 |
| --- | --- | --- |
| 1. 解码 | 单独构建 `hycad-dwg` WASM，固定 `acadrust` 0.6.8，关闭默认 Rayon 特性。按文件头校验 `AC1009`、`AC1012`、`AC1014`、`AC1015`、`AC1018`、`AC1021`、`AC1024`、`AC1027`、`AC1032`。DWG 输入、解压节、中间 DXF 设 64、128、64 MiB 上限，加上单网格与诊断条数上限。 | 逐版本读取、区分空图和损坏对象流，跳过和损失有记录。检查坏签名、未来版本、截断和超限。 |
| 2. 文档 | worker 中把中间 DXF 交给现有 CADCraft 映射，传回带源记录的文档快照，复用 HyCAD 的会话、保存视图和 GPU 投影。报告解码器、映射和模型显示三个环节中可识别的缺口。 | 断言几何、文字、图层、块和句柄，检查布局及外部引用提示，并从 DXF 副本重新打开。 |
| 3. 产品入口 | 正式 Web 和 Tauri 工作区的打开对话框与 Web 拖放统一接入。首次打开 DWG 才加载解码器，图纸字节留在本机，使用可转移缓冲区。取消、超时或 worker 故障终止任务，旧图纸和命令历史保留。成功后才更新文件名、视图和打开报告。编辑结果可保存为 DXF 副本。 | 通过文件选择器及拖放打开真实二进制图纸，在画布显示后执行命令。测试取消、超时、错误后重试、报告、DXF 保存名和原有 DXF 行为。 |
| 4. 构建 | 同一流水线打包主引擎和 DWG 解码器，分别检查 WASM 和 Cloudflare 资产上限。随包分发 `acadrust` 的许可与源码入口，保留依赖文件级 MPL-2.0 边界。 | 锁文件构建、Rust 测试、前端静态检查、无头浏览器和正式静态包核验。 |
| 5. AutoCAD 对标 | 以 AutoCAD 2027 及其 AC1032 写入格式作为基线，使用授权的建筑、机械及测绘图纸。对齐保存视图、单位、模型与布局、图层、嵌套块与属性、中文标注、填充和标注。单测外参、行业对象及坏图恢复。 | 标准 2D 图纸集要求可见实体、句柄对应和关键坐标完整，几何误差 ≤ `max(1e-9 × 图纸跨度, 1e-6 图纸单位)`。按版本、实体类型和样本逐项记录差异。 |

第 5 阶段的性能门槛使用同图、同机、同分辨率，冷启动与热启动分别采样。每档至少 30 次，记录从选择确定到首个有几何帧、可输入命令、峰值内存及主线程长任务。目标是 1 MiB 内首帧 P95 ≤ 2 秒、1–10 MiB 首帧 P95 ≤ 5 秒、10–64 MiB 可取消且无不可恢复空白帧。若要宣称性能高于 AutoCAD，指定图纸集的同图首帧 P95 至少快 10%，且通过前述保真门槛。以断网后的本地处理、取消后继续工作和损失诊断覆盖独立的体验指标。[Autodesk 版本表](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Customization/files/GUID-D029509F-A2A0-4A7E-BDD5-FE95E7235C5C.htm) · [AutoCAD 2027 打开和恢复](https://help.autodesk.com/cloudhelp/2027/ENG/AutoCAD-Core/files/GUID-99DFC05F-FE8E-480D-9AD6-BCA127EA2FA3.htm) · [AutoCAD Web 功能](https://www.autodesk.com/uk/products/autocad-web/features)

当前交付验收面向本地打开、编辑及导出 DXF 副本。布局数据的保存与布局画布应分别验证。超早期 DWG、原生 DWG 写回、Xref/栅格的自动加载、行业对象语义及 AutoCAD 原生恢复属于需要独立证据的能力。

## 实现与验收记录

- 正式工作区支持打开按钮、`Ctrl/⌘+O` 和 Web 拖放。Tauri 先通过文件对话框授予所选文件的访问权限，再读取大小和内容。DWG Worker 复用已经编译的主引擎模块，首次需要时加载解码器。Worker 取消、超时和故障都保留上一个文档，解析完成后通过已有快照格式交接给主线程。
- 九种 `AC1009` 至 `AC1032` 文件头通过合成线段样本验证。R11/R12 样本核验 XY 坐标，后续版本同时核验 Z 和源句柄。`AC1032` 样本核验中文、真彩色、图纸单位、保存视图以及图纸空间实体导出重开。独立样本由 AutoCAD 2025 保存为 `AC1027`，核验两条线的坐标、线段句柄和标注实体。[样本来源](../../hycad-dwg/tests/fixtures/README.md)
- 最终静态包通过 76 项浏览器端到端测试，其中包括真实文件选择打开 DWG、渲染和编辑、DXF 副本下载、坏图与取消之后的重试，以及 Tauri IPC 模拟。网络检查观察到静态资源请求，图纸字节留在本机。浏览器首次打开需要能加载工作区和解码器资源。当前 Linux 环境缺少 GTK3 和 WebKitGTK 4.1，真实 Tauri WebView 验证待具备相应环境。
- Rust 测试使用 LLVM 执行 `cargo test --locked -p hycad-dwg -p hycad-runtime --config 'profile.test.codegen-backend="llvm"'`。Cranelift 对本次 Unicode 回归所用到的 `llvm.x86.sse2.pmulhu.w` 尚未实现。
- 正式打包验证包含 176 项资产。Binaryen `-O3` 产物中主引擎为 23.99 MiB，独立 DWG 解码器为 4.14 MiB。Vite 预览按原始 gzip 字节交付引擎分块，校验的压缩大小、SHA-256 与发布清单一致。

### 首帧测量

Linux x86-64、Ryzen 7 5700G、无头 Edge 157.0.4341.60，视口 1440 × 900，使用 WebGL2 和最终 Vite 静态包。从选择文件事件计时，到包含几何批次的首次渲染返回后的下一次动画帧回调。冷打开在新的浏览器上下文内等待主引擎就绪后打开首张 DWG，热打开在同一已打开过 DWG 的上下文内重复。每个组合采样 30 次。

| 样本 | 大小 | 冷打开 P50 / P95 | 热打开 P50 / P95 |
| --- | ---: | ---: | ---: |
| AutoCAD 2025 写出的 AC1027 标注样本 | 33.36 KiB | 0.660 / 0.796 秒 | 0.676 / 0.870 秒 |
| 合成 AC1032，64,000 条线段，保存视图覆盖模型 | 2.00 MiB | 2.970 / 3.409 秒 | 2.180 / 2.450 秒 |

两张样本均达到各自文件大小档的首帧门槛。四个组合中每次打开的主线程长任务数量 P95 均为 2。最终交接阶段仍需在主线程解析中间 DXF 以安装权威文档。AutoCAD 2027 同机对照、峰值内存、10–64 MiB 实图和授权行业图纸库验证仍待补齐，整体性能与保真超越结论留待对测。
