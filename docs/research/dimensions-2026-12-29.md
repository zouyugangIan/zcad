# HyCAD 尺寸标注调研、需求与验收

2026-12-29 · 面向钢箱梁横隔板等密集二维工程图。以下比较依据源码、产品帮助和本地 DXF 记录。交互效率需在相同图纸、字体、捕捉和显示比例下实测。文中的 2027 目标是本项目的验收约定。

## 先解决哪条工作流

横隔板截图有三种不同的读图任务。先看 10000 总长，再看 1500、3500、3500、1500 分段，最后核对 400、连续的 300 和端部 400。后两行尺寸还要能反向续标。左侧有竖向数字、中文说明、不同层级的平行尺寸线。仅凭截图无法判定小尺寸的点、错行、断线是样式、人工编辑还是导入缺陷。验收时应对照原文件的标注块、文字及覆盖。

对本机 `artifacts/dxf` 下 13 份样本只读扫描 ASCII 组码。逐个统计组码 0 为 DIMENSION 的记录，包含块内记录，未按图纸来源去重。48,806 条均有组码 2 块名，48,341 条为线性或对齐，13,267 条设置组码 70 的 128 位，8,917 条组码 1 非空且不等于 `<>`，140 条有非零组码 12 或 22。块名不保证块有效，标志位也不说明作者为何移字。样本只用于确定优先级，不代表截图原图或行业分布。

因此，优先保证原图可读、原位可编辑，再提高成排标注的创建效率。视图缩放、字体加载或选中对象不能悄悄改写尺寸。对新尺寸，可在落点前预览如何避让。对已有尺寸，整理必须由操作者发起，能预览、撤销，保留已指定的位置。

## 逐项取舍

| 对照对象 | 代码或操作证据 | 对 HyCAD 的决定 |
| --- | --- | --- |
| CADCraft，main 的 [ded0507](https://github.com/storytold/cadcraft/commit/ded0507586a18f5c76022e22e6eb58e26eef5cca)，工作区 0.22.1 | [线性命令](https://github.com/storytold/cadcraft/blob/ded0507586a18f5c76022e22e6eb58e26eef5cca/crates/engine/src/cmd/annotate/linear.rs)处理复选、最近段、圆投影和 UCS。[布局](https://github.com/storytold/cadcraft/blob/ded0507586a18f5c76022e22e6eb58e26eef5cca/crates/render/src/dim/linear.rs)考虑旋转、文字移出和引线。[公共提交](https://github.com/storytold/cadcraft/blob/ded0507586a18f5c76022e22e6eb58e26eef5cca/crates/engine/src/cmd/annotate/common.rs)处理重测和关联模式。其 [F7 清单](https://github.com/storytold/cadcraft/blob/ded0507586a18f5c76022e22e6eb58e26eef5cca/docs/gaps.md)仍列出智能 DIM 缺口。链式命令无上一个尺寸时结束，列出 Select 却无对应分支 | 文档、样式、测量、块和出图链路适配度最高。保留本仓库 0.17.0 与本地补丁，在原分层改进。避免替换整套依赖 |
| OpenCAD Studio，main 的 [3543f72](https://github.com/HakanSeven12/OpenCADStudio/commit/3543f72ffc3afd1284c5d2809fe3027e36c579cb)，包版本 2026.53.0 | [DIM 路由](https://github.com/HakanSeven12/OpenCADStudio/blob/3543f72ffc3afd1284c5d2809fe3027e36c579cb/crates/ocs_commands/src/modules/annotate/dim_cmd.rs)串联多种子命令，遇重叠提供选项。[续标](https://github.com/HakanSeven12/OpenCADStudio/blob/3543f72ffc3afd1284c5d2809fe3027e36c579cb/crates/ocs_commands/src/modules/annotate/dim_continue.rs)保存选择端与撤销状态。[文字布局](https://github.com/HakanSeven12/OpenCADStudio/blob/3543f72ffc3afd1284c5d2809fe3027e36c579cb/crates/ocs_model/src/entities/dimension/text_layout.rs)考虑实际字宽、引线与原位。[块处理](https://github.com/HakanSeven12/OpenCADStudio/blob/3543f72ffc3afd1284c5d2809fe3027e36c579cb/crates/ocs_render/src/scene/convert/dim_block_trim.rs)关注选中箭头下的穿线 | 智能命令和编辑流程更完整。只借鉴可观察行为，在现有 Rust Session 中独立实现。保留按段确认和键盘入口，不引入其 GPL 代码、界面或第二套文档 |
| AutoCAD 2027 | [DIM](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Core/files/GUID-45C1A271-9650-4927-858F-B3BDB19B3E6C.htm)悬停预览、多次放置、按段识别。[续标](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Core/files/GUID-27CF5248-EECB-4F5E-9A25-39ED399EA1EC.htm)与[基线](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Core/files/GUID-19EA3161-D4A0-4280-9707-0A003C5B8A90.htm)可选已有基准、回退一步。[继承模式](https://help.autodesk.com/cloudhelp/2027/CHS/AutoCAD-Core/files/GUID-2424CA1C-B005-449B-A61A-C4F2D38C4E66.htm)控制样式与图层 | 保留 DLI、DAL、DCO、DBA、DRA、DDI 等熟悉的输入。对象、明确指定的点和当前会话的最近标注有不同含义 |
| AutoCAD 2027 | [调整](https://help.autodesk.com/view/ACD/2027/ENU/?guid=GUID-17FAE4A5-34C7-4D87-BFC5-E3791C083E73)区分箭头和文字空间、强制居内、移字及引线。[QDIM](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Core/files/GUID-1FB628B7-C2AF-4B6D-B83E-20ADDD70614D.htm)有连续、交错、基线等模式。[DIMSPACE](https://help.autodesk.com/cloudhelp/2027/ENU/AutoCAD-Core/files/GUID-18DF8B02-3E43-4531-ACE0-75FA7161F209.htm)的 Auto 取两倍字高，零表示对齐 | 同一几何结果供预览、提交、选择与 DXF 使用。分清基线间距、平行尺寸整理、同一排的文字避让 |
| 中望 CAD | [官方下载页](https://www.zwsoft.cn/download)列出的二维中望 CAD 为 2026。其[标注优化说明](https://forum.zwsoft.cn/archives/50913)覆盖按对象选型、夹点菜单与独立图层。[DIMLAYER](https://www.zwsoft.cn/tutorial-gc/15262.html)允许不切绘图层就标注 | 智能入口、可发现的编辑选项和专用层优先。中望 3D 2027 属于另一产品，本次未核实二维版 2027 的新增行为 |

## 本仓库的断点

- 命令目录中 DIM 与 DLI 共用线性状态机。选多段线取第一段，圆的界点固定在 X 轴。DCO 的 Undo 回到第一段前会丢基准，显式 Select 无效。批量路径绕过测量初始化。DIMSPACE 对非平行对象也会移动，还会清除手动位置。
- 预览只描轮廓，丢失 Text 和实心箭头，附加的橡皮筋会穿过标注。夹点只显示浮动方块。尺寸夹点直接使用 p13、p14、defpt、text_mid，径向标注会产生无意义的原点，线性尺寸缺一个箭头端。属性面板未开放核心已支持的标注参数。
- 线性适配用未旋转的文字预留间隙，在最后才旋转。用户定位的文字不参与断线。文字在尺寸线上方时仍将箭头长度和整段字宽相加，容易把本可居中的字推向相邻尺寸。匿名块与动态投影走不同路径，单改旧 DimensionRenderer 无法覆盖工作区。

## 按实际操作验收

| 场景 | 达标条件 | 重点检查 |
| --- | --- | --- |
| 混合几何 | 一次 DIM，悬停识别，选对象加落点两次点击完成一条，下一条无需重启。两点模式可强制进入 | 多段线第二段、斜线、圆、弧、端点捕捉、竖直尺寸在外角不误报零。切换方向后标签与提交一致 |
| 横隔板 | 两个 3500 分跨各由 400、九段 300、400 构成。按相邻测点批量标出 22 段，端点总差 7000，分段和不变 | 同投影的多个点取靠近放置侧的点。自动整理保留短间距的每条测量和相同的尺寸线，不靠改数字、缩字或删段解冲突 |
| 主动整理 | 先看整排候选再确认，手动移字和锁层有保护。平移、缩放、重开后位置可解释 | 检查正反向、上下两排、竖排、旋转、超窄段。没有安全位置时保留原位置并明确告知 |
| 接续 | 无历史时点图内基准，有历史时直接点下一界线。选靠近另一端可反向续标。一步撤销后仍能重做该段 | 原图重开、第一段 Undo、重复点、切换基准、覆盖值与图层继承、基线逐层外移。Esc 保留已落图尺寸 |
| 编辑 | 两个界点、两个箭头和文字各有明确用途。拖动前后可见尺寸，能恢复自动位置 | 移字、箭头拖离、改变真实测点、旋转文字不穿线。属性只改用户指定的字段。一个操作一次撤销 |
| 显示和交付 | 正式工作区预览包含可读数值、实心箭头、界线和引线，鼠标移动不写文档或历史。小比例仍有可读的测量提示 | 原匿名块、偏移、嵌套箭头、中文、样式和覆盖不得被仅查看动作重建。新建和明确修改后的尺寸需核对 DXF 重开和图纸空间出图 |

目标中的增益是把逐段处理短尺寸冲突提前到整排预览，把已有标注的端点选择、文字保护和回退合并到同一次编辑。对比时记录命令启动次数、有效点击、需人工移字数、文字相交数、保存前后尺寸差和撤销次数。不能仅凭功能列表判定全面领先。角度与坐标链、任意障碍物自动避让、全套公差和专业行业规范另行验收。
