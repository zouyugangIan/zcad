# CADCraft 与 HyCAD 技术实现、代码复用及命令升级评估

> 2026-11-16 整理说明：文档已移入 research；本地架构链接指向精简后的主文档，原始版本可按记录的 commit 从 Git 查阅。本文保留为固定版本的调研快照，探针、输出与验证清单保持原样。当前执行状态统一维护在[架构升级计划](../../UPGRADE.md)，大场景任务见[专项计划](../../UPGRADE.md)。下文的“当前”指 2026-11-09 快照；其中 J00 的命令校验锁死问题已在本轮修复并增加回归，其余结论不因本次文档整理视为已实施或重新验证。

> 调研日期：2026-11-09。对象：当前 `zcad` 仓库中的 HyCAD，以及官方 `storytold/cadcraft`。
>
> 核心问题：怎样让 TRIM、EXTEND、STRETCH 等命令真正可用，并支撑 Web 与未来 GPUI 客户端。
>
> 文档性质：源码审阅、隔离构建、命令探针及迁移方案；本次没有修改 HyCAD 的产品代码，也没有实施引擎切换。

阅读导航：[决策结论](#1-决策结论) · [实际命令缺陷](#4-当前命令不生效的具体原因) · [四种复用策略](#6-复用策略的成本与取舍) · [目标架构](#7-推荐目标架构与切换原则) · [GPUI](#10-gpui-客户端可共用核心gpu-集成需要先验证) · [执行任务](#12-分阶段执行任务)

## 1. 决策结论

**推荐：以 CADCraft 的文档模型和命令引擎为基础做受控的核心 fork，通过 HyCAD 自己的运行时接口接入现有 Web 产品；保留并改造现有 WGPU 渲染资产，GPUI 后续接同一运行时。**

这里的“核心 fork”是复用 `geom + color + dxf + doc + constraints + fonts + render + engine` 这组有依赖关系的 Rust 库，文件能力再接 `io/dwg`。它不等于换成 CADCraft 的 egui 应用，也不等于仅复制 `trim.rs`。短期可以用固定 Git revision 验证依赖，正式维护时建议保留自己的上游分支和很小的补丁集。

这个结论的依据是：

1. **当前障碍已经跨越 UI 接线、命令交互、几何算法、事务管理四层。** 逐个修补函数不能解决重复状态机和多套文档状态的问题。
2. **CADCraft 更值得复用的是整套命令执行语义。** 它把程序化调用、交互提示、选择方式、对象身份、关联更新与撤销放在同一个 `Session` 体系中；单独引用 `cadcraft-geom` 得不到这些能力。[命令注册表][C03]、[执行入口][C04]
3. **直接 fork 整个应用会增加与你的产品方向无关的工作。** 现有 Web 产品需要重接，未来 GPUI 仍要重写 egui 界面和 GPU 呈现集成。
4. **CADCraft 也不能直接当作 AutoCAD 兼容性的证明。** 本次实测其基础 TRIM/EXTEND 正确，但圆弧端点 STRETCH 未改变几何；样条、椭圆求交也存在采样路径。采用时仍须维护自己的行为契约。[拉伸实现][C07]、[曲线裁剪][C08]
5. **HyCAD 已有资产应按功能保留，而不是按 crate 原样保留。** WGPU 批处理、字体 GPU 管线、WASM 分发、Web 布局、测试与部署值得继续使用；残缺命令和重复交互状态机不宜继续作为长期权威实现。

建议立即采用的优先级是：**命令正确性 → 文档及文件保真 → Web 接入和响应性 → GPUI → 协作深化和百万图元专项**。不要把换 UI 框架、引入 ECS 或增加工具栏按钮当作修复命令的前置条件。

### 1.1 四种方案的明确判断

| 方案 | 能解决什么 | 主要代价 | 本项目判断 |
| --- | --- | --- | --- |
| A. 阅读 CADCraft，继续在原架构中重写命令 | 能最大限度保持现有类型和 API | 算法、选择协议、事务和文件语义都要自行长期维护 | 作为小范围修复手段，不建议作为整批命令的主路线 |
| B. 仅引入部分库，例如 `cadcraft-geom` | 能补充求交、圆角、曲线与边界算法 | TRIM/STRETCH 的完整行为仍然要自己实现 | 适合独立算法或 SHX 能力，不足以单独解决本次核心问题 |
| C. 核心 fork，复用 `doc + engine` 及依赖，适配 HyCAD 前端和渲染 | 一次获得较完整的命令与文档体系，Web/GPUI 共用 | 文档权威迁移、渲染投影、文件接入、协作协议需要工程投入 | **首选，先做 1–2 周验证，再按命令族切换** |
| D. fork 大部分应用，沿用其 egui UI/GPU 层再改成自己的产品 | 最快得到一个接近上游的独立桌面应用 | 与现有 Web 产品及 GPUI 方向分叉，后续还要再改 UI | 只有你愿意改变产品路线时才合适；当前不推荐 |

**不推荐的折中：在 HyCAD 文档中执行 MOVE，在另一个 CADCraft 文档中执行 TRIM，然后不断双向同步。** 这会形成两套文档身份、两套撤销和两个几何事实来源。允许两种引擎并存用于测试和切换，但一个打开的文档在任一时刻只能有一个写入权威。

## 2. 调研对象、证据及验证边界

### 2.1 固定版本

| 对象 | 本次快照 | 说明 |
| --- | --- | --- |
| HyCAD | `8976ea5e910eb6e1bbb3e6aba61897b27c319613` | 当前工作区 `main`，原始工作区无未提交修改；提交日期 2026-11-02 |
| CADCraft | `a3d9348f63c2ad35391cc93980dc7ee7366f2ad6` | 官方 `storytold/cadcraft` 的调研快照，提交日期 2026-11-09；workspace 版本字段为 `0.17.0`，不代表与同名 release tag 完全相同 |
| GPUI / Zed | `22580c6e6970de1aebf653a012765025fe8bf0f7` | 2026-11-09 的源码快照，用于检查平台分层和 GPU 集成限制 |

截图没有版本号，所以不能保证截图中的二进制与上述 CADCraft 源码一致。本报告采用官方 Rust 项目；搜索中出现的同名 C++ 项目和镜像不混入技术结论。官方仓库及来源链接见[上游 README][C00]。

### 2.2 如何判断证据

- **实测**：本次实际构建和执行，记录输出；可以支持具体案例，不能推导出所有图纸都正确。
- **源码确认**：追踪到具体实现和调用关系，但没有对该能力执行完整产品测试。
- **建议/估算**：本报告提出的架构、工期及验收目标，不代表仓库现有能力。

阅读范围集中在命令入口、状态机、选择、文档存储、渲染构建、字体、DXF/DWG、协作及平台适配。没有宣称逐行审核整个上游，也没有把上游 README 中的功能数量或“兼容百分比”当作成熟度指标。

特别注意文档漂移：这个快照的 README 仍写着 SHX 未实现，但 `fonts/src/shx/` 已有容器解析、笔画程序、BigFont 和 Web 字体注册；架构文档中的若干实体范围也落后于源码。因此，以下判断以固定快照的代码和实际运行结果为准。[SHX 实现][C14]

### 2.3 本次实际运行

| 验证 | 结果 | 能说明什么 |
| --- | --- | --- |
| HyCAD `hycad-commands --lib`，仓库默认 Cranelift 配置 | 进程因未支持的 SIMD intrinsic 中止 | 是本机测试编译后端问题；不能据此判定命令功能失败 |
| 相同 140 个 HyCAD 单元测试，临时以 LLVM 执行 | **140 通过，0 失败** | 现有测试在该配置下通过，但覆盖并不足以保证用户流程正确 |
| HyCAD 自定义命令探针 | 6 组行为观察，见第 4 节 | 复现裁剪、延伸、无操作成功和错误后卡死等具体问题 |
| CADCraft 上游相关测试 | **68 通过，0 失败** | 覆盖所选裁剪、延伸、拉伸、曲线、对象身份和撤销行为 |
| CADCraft 自定义对照测试 | **2 个测试函数通过**，其中包含多个数值案例 | 同坐标基础案例正确，并确认圆弧端点拉伸的现有限制；不是完整兼容性测试 |

CADCraft 的 68 个上游测试由以下集合构成：`--lib trim` 2、`--lib extend_line_to_boundary` 1、`trim_extend_options` 10、`stretch` 3、`stretch_select` 8、`trim_closed_polyline` 6、`break_trim_keep_handle` 13、`modify_curves` 22、`stretch_window_ortho` 3。

本次**未运行**：两套产品的完整 GUI/浏览器端到端测试、GPUI 集成、WASM 接入改造、真实行业图纸的格式往返、DWG 转换质量验证、百万图元性能比较。不能把上述单元/引擎测试通过表述为“已经完成 Web 集成”或“已经达到生产可用”。复现方式与探针源码见附录 A。

## 3. 两者的实际技术架构

### 3.1 CADCraft：UI 可替换的 Rust 文档与命令引擎

```mermaid
flowchart TB
  UI[Desktop / Web egui UI] --> ENG[Session / CommandSpec / Interactive]
  CLI[CLI / MCP / JSON control] --> ENG
  ENG --> DOC[Drawing / EntityStore / Handles]
  ENG --> SOLVE[Constraints / Associativity]
  ENG --> PICK[Selection / Snaps / Spatial index]
  DOC --> GEOM[geom: f64 curves and intersections]
  DOC --> DL[render: DisplayList / text / hatch / dimensions]
  DL --> GPU[ui-egui GPU callback]
  DL --> OUT[PDF / SVG / PNG]
  IO[DXF mapping / DWG bridge] <--> DOC
```

实际 crate 分工如下。下面的“可复用”是工程评价，不能理解为所有库均拥有稳定的公共 API。

| 库/层 | 实现重点 | 对 HyCAD 的价值与限制 |
| --- | --- | --- |
| `cadcraft-geom` | `f64` 向量、曲线、bulge、多种求交、NURBS、圆角构造、平面边界追踪 | 最容易独立复用；不包含完整 TRIM/STRETCH 用户流程 |
| `cadcraft-dxf` | 自有 ASCII/binary DXF tag 读写及编码支持 | 是低层格式工具，不能单独替代文档语义映射 |
| `cadcraft-color` | ACI、真彩色、ByLayer/ByBlock | 可复用或对照，需与现有样式解析统一 |
| `cadcraft-doc` | `Drawing`、实体、图层/样式、块、模型/布局空间、约束、保留的外部数据 | 核心价值很高，代价是迁移现有文档权威 |
| `cadcraft-fonts` | SHX/BigFont、自有笔画字体、TTF 轮廓、文字排版、Bidi/复杂脚本 | 对 CAD 字体保真有直接价值；需要与现有 GPU 文字路径适配 |
| `cadcraft-render` | 文档转显示列表、块展开、线型、填充、标注、文字、裁剪、CPU 光栅化 | 有价值的格式/显示语义层，**本层不依赖 WGPU** |
| `cadcraft-constraints` | 参数/表达式、数值求解、约束报告 | 依赖 `doc`；不是一个完全独立的通用草图求解器 |
| `cadcraft-engine` | 注册表、交互状态机、JSON 命令、选择、捕捉、grips、撤销、关联更新 | 本次最重要的整体复用对象；依赖上述多个库 |
| `cadcraft-io` / `dwg` | 文档与 DXF 映射，打印导出，DWG↔DXF 桥接 | 需要作为文档保真链路整体评估，不能把 DWG 可打开当作无损 |
| `cadcraft-ui-egui` | UI、键盘、调色板、GPU callback、平台对话框等 | 作为交互和布局参考，当前不建议整体引入 |
| 三个 app | desktop、web、CLI | 证明库可在多入口使用；它们不是 HyCAD 的目标产品壳 |

证据：[workspace 依赖][C01]、[引擎 manifest][C02]、[渲染库 manifest][C11]。

#### 命令组织

`CommandSpec` 同时描述命令 ID、别名、菜单/快捷键、参数说明、可用性、JSON `run`、是否可撤销及交互工厂。`Session::execute()` 负责程序化执行；`start/input/cmdline` 提供交互输入。菜单、脚本与自动化不需要各写一份几何逻辑。[注册表][C03]、[Session 定义][C19]

但它不是一个严格意义上的“无状态几何服务”：`Session` 还持有多文档、选择、光标、视口像素尺寸、输入选项等状态。HyCAD 应在自己的接口中封装它，而不是把该类型直接作为前端协议公开。

#### 文档与撤销

`Drawing` 使用 `Handle` 标识对象。`EntityStore` 以共享的 chunk 存储对象，修改时按需复制；当前实现的 chunk 上限为 1024 个实体，索引分 64 个 shard。撤销快照共享未变内容，不是每条命令都深拷贝全部实体。[存储实现][C09]

快照仍有成本，嵌套对象和大范围编辑也会分配内存。更重要的是，**本地文档快照撤销不能直接用作多人协作撤销**，这两者在第 9 节分别处理。

#### 约束求解

当前约束核心采用带阻尼、加权最小范数的 Gauss–Newton / Levenberg–Marquardt 类方法，通过数值 Jacobian 和稠密线性系统求解。它有残差行和计算量预算，当前 `MAX_ROWS` 为 800；适合把局部参数化能力纳入评估，不应据此承诺对整张大型图纸进行无限规模约束求解。[数值求解器][C28]、[约束组织][C29]

#### 渲染

`cadcraft-render` 将文档生成包含对象 handle 的 `DisplayList`，其中有折线、三角形、点、图像和打印文字信息；egui GPU 层负责上传和绘制。CPU 光栅和 PDF/SVG 导出可以复用这一语义层。[显示列表][C10]

这是“同一几何/文字语义服务多种输出”的好设计，但不要照搬其全部性能策略：当前模型空间屏幕显示可原生多线程构建；编辑后仍可能重建显示列表，视图变化的后台重建在 Web 上走同步回退。[构建管线][C12]、[后台重建][C13]

### 3.2 HyCAD：现有资产很多，但活动路径尚未收敛

```mermaid
flowchart TB
  VITE[Vite distribution / Tauri shell] --> WEB[Product: index.html + web/modules]
  WEB --> WASM[CloudApp / wasm_api]
  WASM --> CMD[hycad-commands / CommandManager]
  WASM --> STATE[WebAppState / Scene / GeometryStore]
  CMD --> DELTA[GeometryDelta]
  DELTA --> STATE
  STATE --> REN[CadRenderer / WGPU 29]
  MODEL[hycad-model Document] --> CTRL[hycad-controller / DocumentCommandManager]
  MODEL --> LISTEN[SceneListener]
  LISTEN --> STATE
  COLLAB[yrs / Protobuf / WebSocket server] -. reuse requires integration .-> STATE
```

这里用两条命令/文档路径表示代码现状，不表示两套都已经成为正式产品主链路。

- 正式产品界面是 `hycad-app-cloud/index.html + web/modules/*`；`apps/hycad-web-ui` 负责 Vite 分发和构建，React `RenderTestApp` 是诊断入口。不能把诊断 React 界面当成未来迁移的完整产品界面。[正式前端架构][H01]
- `CloudApp` 实际持有 `Scene`、`CommandManager`、`CommandParser`、`WebAppState` 与可选 `GeometryStore`。它不是简单地把所有动作委托给 `hycad-controller::AppController`。[CloudApp][H02]
- `hycad-controller` 又有直接修改 `Document` 的命令体系和另一套历史管理；同一项目同时存在返回 `GeometryDelta` 的命令与修改 `Document` 的命令。[控制器命令][H06]
- 正式 Web 还在 JavaScript 中维护 modify/trim/offset/fillet/chamfer 状态；Rust parser 的 `ActiveCommand` 则只覆盖部分绘图命令。再加上诊断页的 TypeScript domain 状态机，很容易出现“某层有定义，但正式入口没接通”。[Web 状态][H04]、[Rust parser][H07]
- Tauri 当前主要是文件对话框、文件系统和剪贴板插件壳，运行现有前端；它并不等同于原生 Rust 文档引擎 + 原生 GPU 视口。[Tauri 入口][H11]

因此，HyCAD 不是缺少 Rust、WASM 或 WGPU。最需要升级的是：**把文档写入、命令执行、交互过程和最终提交收敛到一个可验证的运行时边界。**

## 4. 当前命令不生效的具体原因

### 4.1 问题清单与严重性

| 问题 | 证据与观察 | 影响 | 判断 |
| --- | --- | --- | --- |
| STRETCH、EXTEND 没接通正式 UI | `index.html` 的对应分支仅输出 `not yet implemented` | 用户看到命令名称，却没有完整操作流程 | **源码确认；入口缺失** |
| JOIN、EXPLODE、ARRAY 也有相同入口占位 | 同一 `switch` 分支 | crate 内存在命令不代表产品能用 | **源码确认；入口缺失** |
| EXTEND 不向边界求交 | `extend_factor = 1.2`；未使用边界实现目标延伸 | 有几何变化，但行为错误 | **实测；需替换算法** |
| TRIM 只实现直线与直线切边 | 其他实体分支直接不做操作 | 圆、弧、曲线等可能返回空 delta | **源码确认 + 圆裁剪实测** |
| TRIM 中段裁剪只保留一侧 | 找最接近点击点的一个交点，再截取一端 | 应保留两段时丢掉另一段 | **实测；结果错误** |
| 多目标 TRIM 只有一个点击点 | facade 向多个 target 传 `vec![trim_point]`；底层按目标下标取点 | 后续目标跳过；单次点选流程不一定触发此问题 | **源码确认 + API 级实测** |
| 没有改动仍显示成功 | `Ok(empty_delta)` 被上层当作成功，并按目标数显示完成 | 用户难以区分失败、不支持和成功 | **源码确认；反馈契约错误** |
| 参数校验失败后执行状态不复位 | `is_executing = true` 后直接 `command.validate()?` | 一次校验错误后，后续命令持续被拒绝 | **实测；高优先级状态错误** |
| BLOCK 的 EXPLODE 为占位实现 | 删除 INSERT，添加一个点 | 若未来直接接通此底层实现，会破坏预期块内容 | **源码确认；当前 UI 未接通，不应直接开放** |
| FILLET 零半径被拒绝 | `validate()` 及测试认为半径 0 无效 | 缺少常用的相交尖角行为 | **源码确认；与参考语义不符** |

入口证据见 [Web 命令分派][H03]；几何与管理器见 [TRIM/EXTEND][H08]、[命令管理器][H09]、[高级编辑命令][H10]。AutoCAD 的零半径 FILLET 用于形成尖角，这是其公开说明中的行为。[Autodesk FILLET][A03]

### 4.2 六组 HyCAD 探针

探针直接调用当前命令库，避免把界面接线问题与算法问题混在一起。

| 案例 | 输入及预期 | 当前实际结果 |
| --- | --- | --- |
| TRIM 中间区间 | 线段 `(0,0)→(10,0)`，切边 `x=3`、`x=7`，点击 `(5,0)`；应剩 `[0,3]` 和 `[7,10]` 两段 | `added=0, modified=1`；只剩 `[0,3]` |
| EXTEND 到边界 | 线段 `(0,0)→(5,0)`，边界 `x=10`，选择右端 | 右端变为 `x=6`，没有到 `x=10` |
| TRIM 圆 | 圆心 `(0,0)`，半径 5，水平直径为切边，点击上半圆；应保留下半圆弧 | `added=0, modified=0, removed=0`，仍为 `Ok` |
| 两个目标但一个 pick | 两条横线，切边 `x=3`，传两个 target、一个点击点 | 只修改一个 target |
| STRETCH 单直线端点 | 只框中 `(10,0)`，位移 `(5,0)` | 底层结果正确，线变成 `(0,0)→(15,0)`；**所以这里主要还存在 UI 接线缺口** |
| 无效命令后执行有效 MOVE | 先执行空目标 TRIM，再执行参数有效的 MOVE | 前者 `ValidationFailed`，后者 `Command already executing` |

这说明“命令都是坏的”也不准确：部分底层实现可工作，但当前缺乏按实际用户流程定义的完成标准。应按入口、几何、反馈、事务四种原因分别治理。

### 4.3 为什么 140 个现有测试仍能全部通过

以 EXTEND 为例，现有 `test_extend_command` 传空边界，只断言 `modified.len() == 1`，没有检查目标端点是否到达指定边界。这样的测试证明“返回了修改”，不能证明“实现了延伸”。TRIM 的现有测试覆盖一个切边的一端裁剪，不能发现双切边中段裁剪丢段。[现有测试][H08]

后续应采用 **输入场景 → 最终几何 → 对象身份 → 撤销/重做 → 保存重开** 的验证链。不能再用“函数存在、返回 Ok、有一条 delta、按钮不报错”作为完成判据。

## 5. CADCraft 对相关命令到底强在哪里

### 5.1 TRIM / EXTEND

CADCraft 的实现不是一个“最近交点裁掉一端”的函数：

- 直线裁剪先收集交点并转成参数，找出点击位置两侧的边界；中间区间被删除时可以留下两个对象。
- 支持直线、圆弧、圆、带 bulge 的 LWPOLYLINE，并把椭圆/样条分派给其他实现。
- 对裁剪产生的片段有对象身份规则：第一段保留原 handle 和绘制位置，其余片段使用新 handle；关联对象、约束和扩展数据也进入处理链。
- 有 Quick/Standard 模式、显式切边、Fence、Crossing、虚拟延长边及命令内 Undo 等交互。
- EXTEND 按选取端和边界求交，不是固定比例放大。[裁剪与延伸算法][C05]、[命令交互][C06]

这解释了为什么直接引用 `geom` 不够：相当多的价值在 `engine` 对象生命周期和交互协议中。

**需要自己确定的兼容策略：** CADCraft 交互入口默认可采用 Quick 模式，而 JSON 入口不传模式时走 Standard 的逻辑。Quick 模式中没有可用切边的目标还可能被删除。HyCAD 的按钮、命令行、API 必须显式确定模式，不能让不同入口靠各自默认值产生不同结果。[模式实现][C06]、[Autodesk TRIM 说明][A01]

### 5.2 STRETCH

上游已有持续选择直到 Enter、Crossing/Window、CP/WP 多边形、Fence、单独点选、基点、位移与第二点等流程，还区分整对象移动和局部顶点移动，并处理锁定图层。[拉伸状态机][C07]、[拉伸交互测试][C20]

但本次对圆弧做了额外验证：先从圆裁出半圆弧，只框选弧的一个端点并位移，**几何没有改变**。源码的 Arc 分支按“中心在区域内则移动整弧”处理；中心不在时不会重算端点形变。这个观察不能升级为“圆弧 STRETCH 已完整支持”。

而且圆、椭圆、块不能随意按局部顶点拉伸；整体选中与局部交叉选中的语义要区分。相关规则应按公开参考说明冻结，再用真实操作补齐圆弧等细节。[Autodesk STRETCH][A02]

### 5.3 功能差异及采用方式

| 命令/能力 | HyCAD 当前确认的状态 | CADCraft 源码/测试体现 | 推荐做法 |
| --- | --- | --- | --- |
| TRIM | 直线基础路径，双边界/曲线有缺口 | 多片段、多类型、模式、对象身份、关联更新 | 优先整体复用引擎行为 |
| EXTEND | UI 占位，底层固定延长 20% | 真实边界求交、选取端和多种交互 | 替换原实现，不在其上补参数 |
| STRETCH | UI 占位，单直线底层可用 | 较完整交互与选择协议，圆弧仍有限制 | 复用状态机，专项补齐圆弧语义 |
| OFFSET | 已有实现及 `cavalier_contours` 依赖 | 上游有直线/弧/多段线及其他曲线路径 | 先用共同场景对照，保留正确且更稳健的算法，不必为统一来源替换优良库 |
| FILLET/CHAMFER | 主要是直线基础场景，FILLET 零半径不支持 | 有选取位置、Trim/NoTrim、曲线等处理 | 复用命令族，独立核对过大半径、切点和尖角 |
| JOIN/EXPLODE | UI 占位；底层部分路径有简化 | 上游与文档块/曲线类型共同实现 | 与文档权威一起迁移，禁止直接开放原 INSERT 占位分解 |
| MOVE/COPY 等变换 | 有相对完整基础实现，但存在控制器/旧命令两条路径 | 上游与统一文档/撤销体系相连 | 迁移时一起收敛，避免两套写路径长期并存 |
| Undo/Redo | 多个管理器；已发现校验后卡死 | Session 管理快照与命令生命周期 | 用自己的提交契约封装，验证失败原子性，不直接假定上游所有错误都会回滚 |

CADCraft 的椭圆/样条裁剪不是完全精确的通用几何求交：可见固定采样寻找交点，再作局部细化；某些曲线切边也会离散为线段。非常短的特征、切触和高曲率区间仍可能遗漏，必须单列验收。[曲线实现][C08]

## 6. 复用策略的成本与取舍

### 6.1 方案 A：参考代码，保留 HyCAD 全部核心类型

实施内容：把正确的区间裁剪、边界延伸、选择语义和事务管理逐项移植到 `hycad-commands`，再把 JavaScript 交互重建到统一 Rust 运行时。

收益是 API 和 UUID 模型变动相对少，现有渲染/解析路径可渐进修正。代价是需要同时理解两套实现，后续上游修复不能直接合并，移植代码很容易丢掉关联标注、块、未知数据等上下文。即使算法参考上游，责任仍完全落在 HyCAD 自己的命令体系。

**适用条件：** 只要少量命令、需要现有特有模型保持不变，或者验证显示 CADCraft 的文档语义不适合核心业务。当前用户希望补齐大量 CAD 命令，这个方案的持续维护投入偏高。

### 6.2 方案 B：直接依赖少量库

`cadcraft-geom` 只有较轻的依赖，很适合独立求交/曲线能力。SHX 解析也值得单独封装或随核心引入。但有三个边界必须清楚：

1. `TrimCommand` / `StretchCommand` 不是 `geom` 对外提供的完整命令 API；核心算法与 `Session`、`Drawing`、选择及关联更新紧密联系，许多函数还是 `pub(crate)`。
2. `cadcraft-constraints` 依赖 `cadcraft-doc`，不是拿到任意点数组就能替换所有约束求解的库。[求解器 manifest][C16]
3. `cadcraft-render` 是显示列表生成器，不是可以直接接管现有 `<canvas>` 的 WGPU 渲染器。[render manifest][C11]

**适用条件：** 需要补充独立能力，或者作为方案 A 的加速器。它能减少算法代码，却无法消除本项目当前最关键的命令生命周期缺口。

### 6.3 方案 C：核心 fork / 库组复用

这是推荐路线，但必须接受它是一次**领域层迁移**，不是增加一个依赖就完工。

- `cadcraft-doc::Drawing` 成为新文档的唯一写入权威。
- `Session` 提供命令、交互、选择和本地历史，外部包一层 `HyCadRuntime`。
- 现有 `GeometryData/GeometryStore` 转为面向渲染、传输或缓存的投影；不再把投影写回覆盖权威文档。
- DXF 通过新文档链路读写，原始外部数据保留在权威文档中。
- Web 发送输入事件/命令请求，读取提示和结果；GPUI 后续调用同一 Rust 接口。
- 为上游缺口保留明确补丁，例如圆弧 STRETCH、提交结果分类及更高效的增量通知。

**代价最大的部分**是实体身份映射、完整显示语义投影和协作，不是基础几何算法。它们需要在 PoC 中被明确验证，而不能留到正式迁移末尾。

### 6.4 方案 D：fork 整个应用

如果目标改成“先发布与上游近似的桌面 CAD”，这是合理选项。它能直接使用上游 UI、打印对话框和 GPU 绘制层，少写很多界面。

但对当前目标，它有明显的二次迁移：上游 Web 是 egui/WASM，不能自动保留你的 Web 工作区；未来换 GPUI，又必须替换 egui UI 与 GPU callback。HyCAD 的部署、产品布局、协作能力也要重新融合。最后很可能维护上游 UI、现有 Web、GPUI 三套产品表面。

**结论：不以整体应用 fork 作为当前主线，也不要把它当作核心复用失败后的自动退路。** 退路应是缩小能力范围，并采用 A+B 修复关键命令。

### 6.5 工程量级估算

以下是规划估算，假定一名熟悉 Rust/WASM 的工程师，每周约 30 小时有效开发。比较范围是 12 个高频修改命令、选择、撤销、DXF 保存重开及 Web 接入；不含完整 GPUI 产品 UI、DWG 高保真和多人协作完工。未经 PoC 不能作为交付承诺。

| 路线 | 估计投入 | 主要不确定性 |
| --- | --- | --- |
| A. 原体系逐项重写 | 约 10–18 人周 | 原有文档/状态机收敛及遗漏语义不断扩散 |
| B. 少量库 + 自己补命令 | 约 8–14 人周 | 几何库之外仍有大量交互、对象生命周期工作 |
| C. 核心复用 + 适配 | 约 6–10 人周，先投入 1–2 周 PoC | 现有渲染投影、WASM 体积、文档转换和文件保真 |
| D. 基于上游应用重新包装 | 约 4–8 人周可得到接近上游的产品 | 不是保留当前 Web/GPUI 目标的同等交付；后续重接成本另计 |

推荐 C 的原因是减少未来每个命令都重复补齐上下文的投入，不是保证它的首次迁移一定最短。若 PoC 发现投影成本过高，应重新评估，不能因为已经引入依赖而继续扩大迁移。

## 7. 推荐目标架构与切换原则

### 7.1 运行时与平台分离

下面的模块名称均是**拟议名称**，不是仓库已经存在的新模块。

```mermaid
flowchart TB
  WEB[Existing Web product UI] --> WB[WASM bridge]
  GPUI[Future GPUI UI] --> NB[Native bridge]
  AUTO[CLI / automation] --> RT[HyCadRuntime]
  WB --> RT
  NB --> RT
  RT --> SESSION[Controlled CADCraft Session]
  SESSION --> DOC[Authoritative Drawing]
  RT --> COMMIT[Versioned commit / change set]
  COMMIT --> PROJ[Render projection / stable identity map]
  PROJ --> WGPU[HyCAD renderer / GPU resources]
  DOC --> FILE[DXF / DWG / plot services]
  COMMIT --> SYNC[Collaboration / journal adapter]
```

职责边界应当是：

| 层 | 应负责 | 不应承担 |
| --- | --- | --- |
| Web/GPUI UI | 收集事件、显示 prompt/options、工具栏与属性面板 | 几何运算、命令步骤推进规则、文档历史 |
| 平台 bridge | 坐标/键盘/IME、文件选择、剪贴板、平台异步能力 | 各自实现一遍 TRIM/STRETCH |
| `HyCadRuntime` | 文档生命周期、命令目录、输入协议、提交、查询、版本与错误 | 依赖 DOM、GPUI 控件或窗口类型 |
| 上游引擎适配层 | 封装 Session、上游类型和差异补丁 | 直接成为对外永不变化的协议 |
| 渲染投影 | 将权威文档增量变为可丢弃的显示数据 | 反过来覆盖完整权威文档 |
| GPU 层 | Buffer/Atlas/Pipeline/提交/呈现/设备恢复 | 决定某命令是否生效 |

### 7.2 统一交互与程序化执行

需要同时暴露两条入口，它们共享命令注册表和领域实现：

```rust
// 设计示意，非现成可编译 API。
trait CadRuntime {
    fn command_catalog(&self) -> Vec<CommandDescriptor>;
    fn start(&mut self, command: CommandId) -> CommandOutcome;
    fn input(&mut self, event: CadInput) -> CommandOutcome;
    fn execute(&mut self, request: ExecuteRequest) -> CommandOutcome;
    fn inspect(&self, query: Query) -> QueryResult;
}

enum CadInput {
    Point(WorldPoint),
    ObjectPick { entity: StableEntityId, at: WorldPoint },
    Selection(SelectionGesture), // 保留 Crossing/Polygon/Fence/单点来源
    Text(String),
    Enter,
    Escape,
}
```

STRETCH 尤其不能只接收 `selected_ids`：这些 ID 不包含选择区域，也不能说明哪些顶点应该移动。应保留选择方式和区域，交给引擎决定局部拉伸或整体平移。TRIM 的 pick 也必须关联到具体 target，不能拿一个点含糊对应任意数量的对象。

命令目录还应描述“支持实体类型、支持选项、当前可用性、未支持原因”。按钮与自动补全从目录读取能力，不再各维护一份声称已经可用的命令名单。

### 7.3 结果和事务必须升级

建议把结果至少区分为：

- `AwaitingInput`：尚未完成，给出下一步 prompt 和可用选项。
- `Committed`：确实提交了文档修改，给出 revision、对象变化数量和警告。
- `StateChanged`：视图/选择等非文档历史状态变化。
- `NoChange`：没有符合条件的目标或实际无需改动；不能显示成“已修改 N 个对象”。
- `Cancelled`：取消当前交互，按命令契约处理未提交预览。
- `Unsupported` / `Failed`：明确实体或选项限制、错误码和可恢复性。

提交边界应满足：参数校验失败不锁死运行时；历史只在成功提交后推进；不支持的几何不产生伪成功；渲染失败不能令已经提交的文档不知所处状态。命令连续多次选择的阶段性提交、命令内 Undo 与全局 Undo 需要分别定义。

CADCraft 有 panic/非有限数值防护及快照机制，但普通错误、连续交互和后置关联更新仍应逐类验证。**不能把 `catch_unwind` 当作所有 `Result::Err` 都自动回滚的证明。** HyCAD 的封装应先冻结自己的失败原子性契约，再以测试约束引擎适配。[执行实现][C04]

### 7.4 对象身份与增量投影

HyCAD 使用 UUID；CADCraft 使用文档内的整数 handle。建议对外仍使用稳定的 `DocumentId + StableEntityId`，内部维护映射。

1. 初次打开文档时建立映射；不能每次渲染都重新生成 UUID。
2. 原对象被裁成多段时，明确哪一段继承原 ID，新段取得新 ID。
3. Undo/Redo、保存重开和协作补丁都必须维持映射关系。
4. 布局、块定义、块引用和嵌套子对象需要独立的身份空间；屏幕上一个块子图元的命中身份不一定等于可直接编辑的顶层对象身份。
5. 多人离线创建对象时，不能直接假定两个会话生成的 handle 永远不冲突。

第一版可对照旧/新 COW chunk 得到变化对象，当前 `EntityStore` 已有 `same_as/chunk_slices`。但 chunk key 是进程内实现信息，不能当作永久对象 ID 或网络协议字段。规模上来后，建议在受控 fork 中增加命令提交时的结构化变更通知，避免每条小命令遍历整图。[chunk 接口][C09]

### 7.5 切换方式

建议分为旧文档模式和新文档模式，在打开文档时决定写入权威。第一批验证新模式的基础绘图、12 个修改命令、选择、撤销和 DXF 保存；未迁移功能通过能力目录禁用或说明限制。

允许用副本把同一个命令送给两套引擎作离线对照，但只能让一套结果进入用户文档。**不要把“新 TRIM + 旧 MOVE”作为长期生产架构。** 要么把旧功能也适配到新权威文档，要么在验证阶段继续使用旧模式。

切换前补充 ADR，说明它如何调整当前 ADR-0008 的引擎内部边界；正式 `/workspace/` 产品入口和一个文档一个权威的原则继续保留。[现有 ADR-0008][H12]

## 8. 可复用与升级清单

### 8.1 从 CADCraft 引入什么

| 对象 | 优先级 | 引入方式 | 验收重点 |
| --- | --- | --- | --- |
| 命令目录、输入/提示模型 | P0 | 复用引擎，外包稳定接口 | UI/API/脚本结果一致，模式和默认值显式化 |
| TRIM/EXTEND/STRETCH 命令族 | P0 | 随 doc/engine 成套复用 | 多片段、选择来源、对象身份、撤销、已知缺口 |
| `Drawing`、块、样式与布局模型 | P0 | 作为新文档权威 | 现有数据迁移、未知数据保留、绘制顺序 |
| `geom` 与部分边界算法 | P0/P1 | 直接依赖，必要时局部改进 | 尺度公差、近切/共线、bulge 及样条参数 |
| COW 存储和历史 | P1 | 随 doc/engine 采用 | 长历史内存、批量编辑、错误后状态；协作另设计 |
| DXF 的 raw/foreign 保留机制 | P1 | 随 io/doc 使用 | 不能建模的数据往返、handle 引用与删除清理 |
| SHX/BigFont 解析 | P1 | 随 fonts 引入；必要时拆出适配库 | 自带合法字体、Web 字节注册、advance/宽高/竖排 |
| 标注、线型、HATCH、块展开的显示语义 | P1 | 使用 DisplayList 或中立 RenderPacket 适配 | 屏幕、打印、导出表达一致；原实体仍保留 |
| 打印/PDF/SVG | P1 | 使用新文档和显示语义链路 | 比例、布局、字体、颜色、线宽和裁剪 |
| MCP/CLI 的统一命令思想 | P2 | 保留接口模式，按需要接入 | 自动化与人操作共享语义；无需现在就移植 UI 控制通道 |
| 参数约束 | P2 | 文档迁移后采用 | 欠/过约束、尺度、求解上限和编辑偏好 |
| egui 布局、对话框、图标 | P2 | 以参考为主 | 不把 UI 依赖带入运行时核心 |

### 8.2 HyCAD 保留什么、改造什么

| 当前资产 | 处理建议 | 说明 |
| --- | --- | --- |
| Web 工作区、布局、主题与分发 | **保留** | 更换命令协议适配，不必把整个 Web 产品换为 egui |
| `CadRenderer`、批处理、缓存、GPU 裁剪等 | **保留并解耦** | 这些是可用基础设施；本次未证明它们在百万实体下的吞吐 |
| glyphon/cosmic-text 管线 | **保留 GPU 经验与可用部分，审慎调整排版权威** | 不能和上游各自排一次同一段 CAD 文字，见第 8.3 节 |
| rkyv 校验、版本 envelope、归档缓存 | **保留为缓存/传输机制** | 现有 Entity 序列化不能原样代表更完整的新文档 |
| 选择、坐标、帧事务及浏览器回归测试 | **保留并扩展** | 测试最终行为，解除对旧内部类型/状态机的过度绑定 |
| Parser 与现有 DXF corpus | **保留作迁移对照和回归资料** | 新文档最终保存应走新权威链路，避免转换回简化模型丢数据 |
| `hycad-commands` 中残缺命令 | **逐族退役或临时修复** | 不维护两套同义命令作为长期功能来源 |
| controller 的第二套文档命令体系 | **合并职责** | 保留输入/查询等有用接口，移除重复历史与写入权威 |
| Tauri 包装、homelab 部署与静态服务 | **保留过渡能力** | GPUI 成熟前仍有直接价值 |
| CRDT/协议/房间服务器 | **保留基础设施，重做领域提交集成** | 不将字节广播等同于 CAD 命令并发正确性 |
| 插件 API/Designer 骨架 | **后置** | 当前仍有 manifest/Designer 占位实现，不能作为完整插件生态来估算迁移收益 |

相关源码：[渲染器][H13]、[rkyv store][H14]、[插件 API][H20]。

### 8.3 字体与显示语义：必须避免第二次失真

HyCAD 当前把历史字体名映射到固定的 Roboto / Noto Sans SC / Symbols2，保留 SHX 来源标记但没有真实 SHX 笔画解释器。它解决跨端可见性，却不保证与原 CAD 字体相同的字宽、单线笔画、BigFont 行为。[字体映射][H15]

CADCraft 的 SHX 解析器能输出字体单位中的笔画折线和 advance，支持用户注册字体字节；其 TTF 路径还支持轮廓、复杂脚本和 fallback。它的字体表有全局缓存和 generation，接入多文档/多租户场景还需考虑字体同名冲突、隔离和缓存回收。[SHX 接口][C14]、[字体注册表][C15]

推荐顺序：

1. 新运行时先提供与导出同源的文字布局结果。SHX 用笔画几何进入现有 GPU 几何绘制路径。
2. TTF 初期可用上游已定位的轮廓几何保证一致；如需继续用 glyphon 提升交互渲染效率，应确认能消费同一份 glyph 位置/尺度/旋转信息。
3. 若 glyphon 接口无法直接承接上游布局，明确选择一个布局权威并开发适配，不能把“字符串 + 高度”再交给另一个系统自由排版。
4. UI 文字与 CAD 图纸文字仍分开管理，不能把 GPUI 自身的控件字体系统直接当作 CAD 字体实现。

因此，“保留现有渲染资产”不等于保证每个字体实现文件原样保留。取舍应以文字位置、度量、打印一致性为准，并遵守当前 ADR-0006 的坐标/旋转与缓存约束。[字体 ADR][H16]

### 8.4 文件和导出要随文档升级

HyCAD 当前 `GeometryData` 主要包含实体、图层、块、bounds 和线型；parser 对不支持实体可以跳过。原有格式矩阵还明确列出一些近似策略。PDF 生成使用简化绘制及 Helvetica，PNG 文字路径存在块状占位绘制。文件头有效或图片能解码，不能证明工程图可交付。[数据模型][H17]、[parser][H18]、[导出实现][H19]

CADCraft 的 `Foreign` 和 Unknown 机制会保留许多不能编辑的原始对象、xdata、扩展字典、reactor、CLASS 和 ACDSDATA；这比直接丢弃信息更适合继续编辑后保存，但仍有格式版本转换和 DWG 桥接损失。[foreign 数据][C17]、[格式差异文档][C18]

迁移时应做到：

- 保存从权威 `Drawing` 输出，不能从只够绘制的投影恢复完整图纸。
- 不认识的对象保留原始数据与引用；展示不了就明确展示限制，不默默删除。
- 每次导出报告原生保留、近似、未绘制及丢弃的数据项。
- 原有 rkyv 文件/缓存设置版本边界，新格式要能区分完整文档和可丢弃渲染缓存。
- 文字、单位、图纸空间、打印比例与字体供应必须进入测试，不能只测 `%PDF`、PNG 签名或实体数。

DWG 方面，上游通过 `acadrust 0.6.6` 与 DXF 桥接，并对原生转换使用子进程隔离等措施。WASM 目标排除了该原生桥；Web 文件选择器允许 `.dwg` 不代表浏览器内已经具备同等转换能力。[DWG manifest][C21]、[转换实现][C22]

对 HyCAD 的建议是：先把 DXF 闭环做扎实，再将 DWG 作为原生客户端/受控服务端转换服务接入，返回版本、跳过对象和保真报告。不要把 DWG 作为修复 TRIM 的前置任务。

## 9. 协作、离线与撤销的现实边界

HyCAD 仓库已有 `yrs` 实体同步、Protobuf 消息、WebSocket 房间和鉴权，也有 bridge 与离线 journal 模块。源码中 `CrdtSync::apply_remote_update` 会比较更新前后的实体；房间服务器维护和传播 Yrs 状态。但在本次检查的正式 `CloudApp`/Web 工作区中，没有确认出完整的命令提交到这些模块的端到端产品链路。不能把“存在这些 crate”理解为“协作已经全部完成”。[CRDT 实现][H21]、[协作服务端][H22]

核心 fork 对这一层的影响是：

1. 一个 TRIM 会同时修改原对象、新增片段、影响约束/标注等多个对象。必须作为一个领域事务传播，不能让远端先看见半个命令。
2. 本地 snapshot Undo 若直接回写整个图纸，会覆盖他人在该期间的修改。
3. CRDT 能使数据结构收敛，不自动保证“这个片段还连接哪个标注”“这个对象分裂后该删哪一段”在业务上正确。
4. 只广播鼠标/命令字符串、让每端独立执行，也不够：文档版本、选择、数值公差和引擎版本不同，都可能产生不同结果。

建议近期采用清楚的两级模型：

- **单机/离线**：一个本地运行时负责该副本文档，命令提交生成带稳定 ID 的 change set；保存命令及其前提版本用于恢复和审计。
- **在线协作**：先采用服务端串行确定领域提交的模式，客户端携带 `base_revision`，服务端验证后发布权威 change set。过期目标需要重新计算或冲突处理，不能直接重放旧 delta。离线合并单独实现，不承诺随核心迁移免费获得。

现有 Yrs 可继续服务传输/状态同步或经过设计的字段合并，但其更新必须与领域事务和权限一致。若需要真正的多写者离线协作，需另立任务设计实体身份、因果关系、操作变换及协作 Undo。

## 10. GPUI 客户端：可共用核心，GPU 集成需要先验证

### 10.1 当前官方源码情况

这部分使用 2026-11-09 固定源码，避免沿用“GPUI 只有 macOS”或“Linux 仍必然使用 blade”等旧印象。

| 平台/能力 | 本次源码确认 | 对项目的含义 |
| --- | --- | --- |
| macOS | GPUI 平台实现使用 Metal | 与现有 WGPU Metal 后端不自动共享纹理/Device |
| Linux/FreeBSD | `gpui_linux` 的 X11/Wayland 依赖 `gpui_wgpu` | 有共用 WGPU 技术栈的机会，但需要同版本、设备与资源契约 |
| Windows | 平台 crate 使用 Win32、Direct3D11、DirectComposition、DirectWrite 等 | 不能假设与 HyCAD WGPU 的纹理对象直接互用 |
| Web | 已有 `gpui_web`，通过 `gpui_wgpu`；支持单线程入口，多线程涉及隔离条件 | Web 支持代码确实存在，但本次没有验证完整 CAD 产品的成熟度 |
| iOS | 平台 dispatch 中已有 `gpui_ios` | 有实现路径，不等于 HyCAD 已具备 iOS 可交付能力 |
| Android | 本次所查默认平台分派未提供对应分支 | 不应把“多端”直接承诺为桌面、iOS、Android 全部可用 |

证据：[平台入口][G01]、[Linux 依赖][G02]、[Windows 依赖][G03]、[Web 依赖][G04]、[GPUI 使用说明][G05]。GPUI 仍处于活跃开发和 1.0 之前，采用时应固定 revision/版本并验证目标平台；不要跟随浮动 `main` 构建正式版本。

### 10.2 必须分开的三个复用层级

- **可高比例共用**：文档、命令、交互状态机、几何、文件、协议及测试场景。
- **需要适配后共用**：WGPU 渲染器、字体 atlas、绘制缓存、后台任务与输入坐标。
- **主要重写**：Ribbon/工具集、面板布局、菜单、原生快捷键焦点、IME、对话框及平台交互。

当前 `CadRenderer` 自己拥有 Device/Queue/Surface 与呈现流程；CADCraft 的 GPU 绘制又绑定 egui callback。GPUI 的公开 `surface` 实现中，可见的 CoreVideo buffer 路径带 Apple 平台条件。**这些事实都不能证明已经存在可以跨三桌面平台直接拿来用的零拷贝 WGPU 纹理插槽。**[HyCAD 渲染器][H13]、[egui GPU 入口][C23]、[GPUI Surface][G06]

### 10.3 推荐 GPU 集成验证顺序

1. 先将渲染器拆成“绘制准备/编码”与“Surface 呈现”两层，提出 `render_into(texture_view, viewport)` 或等价能力。Device/Queue 的创建与所有权必须可以被宿主适配。
2. 在 Linux、Windows、macOS 分别验证外部纹理/原生表面、帧同步、色彩格式、DPI 和销毁顺序；不要先写完整 GPUI 工具栏再发现视口无法合成。
3. 优先评估受支持的 GPU 共享/嵌入接口，必要时小范围维护适配补丁。独立子窗口可作为实验路径，但要验证面板遮挡、菜单、焦点和坐标；不能无条件当作跨平台最终方案。
4. CPU 读回图片可用于截图/调试和早期连通性验证；正式交互路径应避免每帧 GPU→CPU→GPU 往返。
5. 同一窗口只保留一个平台事件循环和呈现责任。不要在 GPUI 中再启动一个独立 winit 主循环来“复用现成 main”。

WGPU 版本也要注意：HyCAD 固定 `29.0.3`，本次 CADCraft egui GPU 依赖图为 `30.0.1`，GPUI 的 WGPU 另有 workspace/Git 约束。不同版本的 `wgpu::Texture/Device` 不是可直接混用的同一种 Rust 类型；同版本的两个 Device 也不能假定资源相通。复用不含 WGPU 的引擎库能减少这一冲突面。[HyCAD workspace][H00]、[上游 lockfile][C24]、[GPUI WGPU 依赖][G07]、[其根 workspace][G09]

**阶段建议：先保留现有 Web/Tauri 交付，再做 GPUI 视口原型。** GPUI 原型的通过标准是输入与显示集成，不是“窗口能打开”。GPUI Web/iOS 可作为后续专项评估，不应与此次命令修复绑在同一交付承诺中。

## 11. 性能、精度与百万图元方向

### 11.1 两套实现值得互补，但不能用源码名证明性能

HyCAD 有分层缓冲、间接绘制、GPU 裁剪、持久化缓冲、增量更新、rkyv store 和大坐标处理代码。CADCraft 则有 COW chunk、可复用空间索引、原生并行构建、显示列表缓存及大坐标相对原点。这些都是可用设计；本次没有统一硬件、图纸和操作序列下的 A/B 数据。[HyCAD 渲染器][H13]、[上游空间索引][C25]、[上游 GPU][C23]

已确认的潜在瓶颈包括：

- 上游 `edge_segments()` 可能扫描当前空间的可见对象，不应因为拾取用了 R-tree，就假定 TRIM 全流程也都是局部复杂度。
- 上游编辑后显示列表重建、曲线离散和文字轮廓生成可能成为大图瓶颈。
- HyCAD 的多个文档/Scene/Store 副本、完整同步、delta 查找及重新上传也可能增加成本。
- 适配层若每条命令把整张 `Drawing` 转成一个新的 `GeometryData`，会抵消核心复用的价值。

建议把优化中心放在 **一次命令只处理必要对象、一次提交只发布必要变化、一次帧只上传必要数据**。在正确性闭环之前，暂不追加完整 Bevy/ECS 迁移；这也与仓库已有百万图元方案的“不要为此迁移完整 Bevy”结论一致。[现有性能方案][H23]

### 11.2 精度契约

世界坐标保持 `f64`；GPU 可用相对原点后的 `f32`。但几何公差不能由当前显示 tessellation 精度代替：放大或缩小视图不应改变同一 TRIM 的数学结果。

建议分别定义世界几何公差、相对尺度公差、拾取像素公差和显示离散公差。为 `1e-6`、普通尺寸、`1e9` 附近坐标分别测试短线、近切、近共线和闭合性；对样条/椭圆的近似求交明确误差预算。屏幕图像看起来正确不能替代数值检查。

### 11.3 要采集的基准

| 数据集/操作 | 需要记录的指标 | 用途 |
| --- | --- | --- |
| 小型语义图纸 | 最终对象类型、坐标、身份、历史变化 | 保证优化没有改变行为 |
| 1 万/10 万/100 万实体 | 加载时间、峰值内存、投影时间、GPU 上传字节 | 区分解析、文档、适配和 GPU 成本 |
| 1 个目标对 1/100/大量切边 TRIM | p50/p95 命令时间、候选边数、求交数 | 暴露整图扫描和曲线瓶颈 |
| 小区域 STRETCH / 选中 10% 与 100% 对象 | 文档复制量、delta 大小、帧恢复时间 | 评价 COW 和增量投影 |
| 长历史、反复 Undo/Redo | 峰值内存、释放后内存、对象身份稳定性 | 避免快照历史不可控 |
| 中文/SHX 密集图与嵌套块 | glyph/轮廓缓存、块展开预算、首次与稳态帧 | 避免基础线段 benchmark 掩盖真实瓶颈 |

先记录同图同操作基线，再约定不劣化预算。60 Hz 交互约 16.7 ms 的帧预算可以作为目标参考，但它不是本次已经测得的 HyCAD/CADCraft 成绩。

## 12. 分阶段执行任务

### 12.1 P0：先消除当前伪成功与卡死

这些工作无需等待架构迁移；建议单独的小修改完成，随后用回归场景锁住。

| Job | 工作内容 | 验收 |
| --- | --- | --- |
| J00 | 修复 `CommandManager` 校验失败后的执行标记恢复 | 无效命令后有效 MOVE 可执行，历史不被污染 |
| J01 | 空 delta、unsupported 与 success 分类 | 圆 TRIM 不再显示成功；成功数量取实际变更 |
| J02 | 将 UI 占位命令纳入能力目录 | 命令入口如实说明能力；不会表现成已开始一个无法完成的流程 |
| J03 | 阻止有损占位实现直接开放 | INSERT EXPLODE 不会用“删除后变成点”作为成功结果 |
| J04 | 建立行为 corpus 和当前失败记录 | 本报告基础案例可自动复现，测试检查真实几何 |

### 12.2 P1：1–2 周核心复用 PoC

PoC 应在独立目录/分支中进行，先完成可以审阅的结果，再决定正式切换。

| Job | 实现内容 | 必须看到的结果 |
| --- | --- | --- |
| J10 | 固定 CADCraft revision，接入无 GUI 引擎依赖 | native 和 `wasm32-unknown-unknown` 编译；不把 egui/eframe/WGPU UI 依赖带入领域核心 |
| J11 | 做 `HyCadRuntime` 最小封装 | command catalog、execute、start/input、query、undo/redo |
| J12 | 接入 LINE/CIRCLE + TRIM/EXTEND/STRETCH | 同一场景从 JSON 与交互输入获得相同最终几何 |
| J13 | 新 Drawing 到现有 WGPU 的最小投影 | 直线、弧、圆、多段线可显示和选择；裁剪新片段可继续编辑 |
| J14 | DXF 打开/编辑/保存/重开 | 目标图纸语义不丢；未支持内容有保留和报告 |
| J15 | 显式处理上游缺口 | 圆弧拉伸不伪称已支持；准备具体补丁或能力限制 |

**Go 条件：** 上述核心流程闭环，文档只有一个写入权威；小命令增量不会强制整图回写；关键样例没有未解释的数据损失；WASM 体积、首屏和输入响应有可接受实测。建议至少 30 个固定的高价值场景通过，覆盖命令交互、几何、身份、历史和文件，而不是 30 个镜像实现的单元测试。

**No-Go 条件：** 渲染投影必须持续丢弃关键语义、核心需要引入大量宿主专属代码、核心图纸保真明显不足且无法局部补齐，或移植成本实测高于重写。此时回到 A+B，只迁移可独立验证的算法/字体能力；不强行宣布核心迁移成功。

这是推荐 C 的技术准入，不是把路线选择留空：**当前推荐和资源投入方向就是 C，PoC 用于验证和约束其工程风险。**

### 12.3 P2：正式切换与旧路径收敛

1. 补齐基础绘图、12 个高频修改命令、图层、选择与撤销，按文档模式进入灰度使用。
2. 统一显示语义、文字、标注、HATCH、块与打印输出，建立差异 corpus。
3. 将旧 CloudApp 的几何写入改为运行时提交结果；让 UI 只消费 prompt 和 capability。
4. 停止扩展旧残缺命令族，移除重复历史和状态机；保留旧版作为可运行的回退版本，不让同一文档在两套权威之间来回覆盖。
5. 更新 API schema、ADR、发布门禁和格式能力矩阵。原生/WASM 共享场景，浏览器测试走正式 `/workspace/`。

### 12.4 P3：GPUI、协作与大图专项

| 方向 | 开始条件 | 独立交付物 |
| --- | --- | --- |
| GPUI 视口 | 运行时接口稳定，基础命令闭环 | 三桌面平台的 GPU/输入/IME/菜单合成原型；通过后再做完整 UI |
| 协作 | 稳定 ID、commit/change set 已存在 | 命令级事务、版本前提、冲突恢复、协作 Undo 设计与测试 |
| 百万图元 | 单机编辑结果稳定，已有分阶段基线 | 增量通知、局部投影、候选求交、上传与显示构建性能报告 |
| 更完整约束/3D | 2D 产品验收通过，有明确用户场景 | 独立需求和技术选型；不把现有曲线/代理对象等同于 3D 实体内核 |

## 13. 验收场景与采用风险

### 13.1 建议冻结的命令场景

| 类别 | 必测场景 |
| --- | --- |
| TRIM 直线 | 一个交点裁一端；两个交点裁中段；点击反侧；没有交点；端点重合；多条切边；Quick/Standard 差异 |
| TRIM 曲线 | 圆变弧；圆弧端部/中段；带 bulge 多段线；闭合多段线跨首尾；椭圆/样条短区间与近切 |
| EXTEND | 左/右端；最近有效前向边界；反向交点不误用；弧/多段线；虚拟延长边；无可延伸边界 |
| STRETCH | 单端/多端；完全包含/单点选择/局部 crossing；多次框选；CP/WP/Fence；圆/块移动规则；圆弧端点 |
| 其他修改 | FILLET 半径 0、过大半径、选择位置；OFFSET 内外侧/闭合自交；JOIN 间隙与共线；块分解变换与属性 |
| 文档身份 | 裁剪第一片保 ID；新增片段 ID；删除与恢复；块/布局空间；扩展数据与引用 |
| 事务与反馈 | 参数错误后继续操作；空操作不伪成功；命令内 Undo；全局 Undo/Redo；Escape；失败不半提交 |
| 文件/显示 | 保存重开数值一致；未知对象保留；中文与 SHX；图层锁/隐藏；大坐标；屏幕与打印一致 |
| 多端 | JSON、Web 鼠标/键盘、未来 GPUI 输入得到同样结果；DPI 和坐标转换一致 |

测试期望以独立的数学构造、公开行为规范和有授权的真实图纸为准；上游结果可以作为对照对象，但不能作为唯一 oracle，否则两边相同的缺陷会被误判为正确。公开的 TRIM/STRETCH/FILLET 行为参考见 [Autodesk TRIM][A01]、[STRETCH][A02]、[FILLET][A03]。

### 13.2 主要风险及控制

| 风险 | 控制办法 |
| --- | --- |
| 上游能力描述与源码不同步 | 固定 commit，按实现与场景记录 capability；不复制 README 的成熟度结论 |
| 把所有上游库都当成稳定 API | 对外仅暴露 HyCAD 接口，核心依赖集中在一处；升级先跑 corpus |
| 核心 fork 逐渐变成无法合并的分叉 | 保留上游历史，维护补丁清单；UI/产品逻辑放适配层；按固定快照评估升级 |
| 单命令复制丢掉约束/关联/文件上下文 | 优先复用 doc/engine；确需移植时以行为和数据完整性验收 |
| 两个权威文档不断互相覆盖 | 一文档一写入权威；渲染投影可丢弃；灰度按文档模式切换 |
| 初期全量投影导致性能退化 | PoC 就测投影耗时/上传字节；后续引入结构化变更集 |
| 字体和导出再次产生两套排版 | 单一文字度量和布局结果，GPU 与打印消费同源数据 |
| GPU 版本及 GPUI 合成成本超预期 | 先视口原型后完整 UI；固定版本；分平台验证资源所有权 |
| 误把 CRDT 收敛当作编辑正确 | 发布领域事务、前提版本与冲突结果；协作 Undo 单独实现 |
| 文件能打开但保存丢信息 | 原始未知数据保留、差异报告、外部程序交叉打开和往返 corpus |

### 13.3 依赖、许可和维护范围

源码复用应记录来源 commit、修改清单及原始许可。CADCraft 主体采用 `MIT OR Apache-2.0`，与当前 workspace 声明方向一致；其 NOTICE 单独说明 `acadrust` 使用 MPL-2.0，品牌资源也不由主体代码许可一概覆盖。引入代码时应逐项保留并落实这些上游通知，不要顺带复制商标资源。[上游 NOTICE][C26]、[资产来源][C27]

GPUI crate 的 manifest 为 Apache-2.0；“Zed 仓库中的所有编辑器代码都可按相同许可搬入”并不成立。这里只需要 GPUI 和明确许可的组件，不需要复制整个编辑器的业务层。[GPUI manifest][G08]

依赖升级还要注意：上游 workspace 里的 `[patch.crates-io]` 不会作为依赖项目的根 patch 自动生效。固定一个 CADCraft Git revision，不代表它的所有传递依赖和 fork 也自动按上游根工作区的方式解析。正式接入必须审阅并锁定自己的依赖图；尤其是 PDF backends、共享 craft-libs 及 UI fork。[上游 workspace][C01]

推荐的维护形式是：保存官方上游引用与一条内部补丁分支；业务适配在 HyCAD 自己的 crate；只有确需改变上游行为或暴露变更接口时改 fork。每次升级产生差异清单并运行同一 corpus，不自动跟踪 `main`。这不要求现在对外发布 fork，本次任务也没有创建远端仓库或推送修改。

## 附录 A：本次探针与测试复现

### A.1 随报告保存的证据

- [HyCAD 命令探针源码](hycad_command_probe.rs)：六组观察，通过打印实际输出判断差异；它本身不是全部断言应有 CAD 行为的回归测试。
- [CADCraft 对照探针源码](cadcraft_command_probe.rs)：断言基础数值结果、裁剪后的 Undo/Redo，并记录圆弧端点拉伸没有变化的现状。
- [实际探针输出](probe_results.txt)：移除了编译过程噪声，保留运行输出。
- [验证清单与固定版本](verification_manifest.json)：所选上游测试数、工具链、默认测试后端失败原因及未验证项目。

**CADCraft 对照测试中的圆弧测试通过，表示它成功确认了限制，不表示它已经通过圆弧拉伸的目标行为验收。** 引擎测试与用户行为验收必须保持这个区别。

### A.2 HyCAD 单元测试

在当前仓库根目录执行。环境变量只用于这次命令，不改变项目默认配置：

```bash
CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm \
CARGO_PROFILE_TEST_CODEGEN_BACKEND=llvm \
cargo +nightly test -p hycad-commands --lib
```

本次结果为 140 通过。此前默认 Cranelift 执行遇到的错误为 `llvm.x86.sse2.pmulhu.w is not yet supported` 并中止进程；LLVM 运行不受这个问题阻断。没有为了调研修改仓库 toolchain 或 profile。

### A.3 运行 HyCAD 探针

以下从仓库根目录建立一个临时可执行 crate，不把探针加入产品 workspace：

```bash
project_dir="$PWD"
probe_dir="$(mktemp -d)"
mkdir -p "$probe_dir/src"
cp docs/research/cadcraft_hycad_2026-11-09/hycad_command_probe.rs \
  "$probe_dir/src/main.rs"
cp Cargo.lock "$probe_dir/Cargo.lock"
cat > "$probe_dir/Cargo.toml" <<EOF
[package]
name = "zcad-command-probe"
version = "0.1.0"
edition = "2024"
[dependencies]
hycad-commands = { path = "$project_dir/hycad-commands" }
[workspace]
EOF
CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm \
CARGO_PROFILE_TEST_CODEGEN_BACKEND=llvm \
cargo +nightly run --manifest-path "$probe_dir/Cargo.toml" \
  --target-dir "$project_dir/target-linux"
```

关键实际输出：

```text
trim_middle_expected_two_pieces: added=0 modified=1 removed=0
  line=(0,0)->(3,0)
extend_to_x10_expected_end10: added=0 modified=1 removed=0
  line=(0,0)->(6,0)
trim_circle_expected_arc: added=0 modified=0 removed=0
trim_two_targets_one_pick: added=0 modified=1 removed=0
  line=(0,0)->(3,0)
stretch_line_endpoint_expected_end15: added=0 modified=1 removed=0
  line=(0,0)->(15,0)
invalid_then_valid: first=Some(ValidationFailed("No entities specified for trim")); second=Some(ExecutionFailed("Command already executing"))
```

### A.4 CADCraft 的固定快照和对照探针

仍从 HyCAD 根目录开始，所有上游构建与探针文件都放在临时 checkout：

```bash
project_dir="$PWD"
research_dir="$(mktemp -d)"
git clone https://github.com/storytold/cadcraft.git "$research_dir/cadcraft"
git -C "$research_dir/cadcraft" checkout --detach \
  a3d9348f63c2ad35391cc93980dc7ee7366f2ad6
cp "$project_dir/docs/research/cadcraft_hycad_2026-11-09/cadcraft_command_probe.rs" \
  "$research_dir/cadcraft/crates/engine/tests/zcad_command_probe.rs"
cd "$research_dir/cadcraft"
cargo +nightly test -p cadcraft-engine --test zcad_command_probe --locked -- --nocapture
```

关键观察：中段裁剪得到 `[(0,3),(7,10)]`，EXTEND 端点为 `10`，直线 STRETCH 端点为 `15`；圆弧端点拉伸观察值 `changed=false`。

本次另外执行的上游测试命令如下，每项均通过，合计 68 个测试：

```bash
cargo +nightly test -p cadcraft-engine --lib trim --locked
cargo +nightly test -p cadcraft-engine --lib extend_line_to_boundary --locked
cargo +nightly test -p cadcraft-engine --test it 'trim_extend_options::' --locked
cargo +nightly test -p cadcraft-engine --test it 'stretch::' --locked
cargo +nightly test -p cadcraft-engine --test it 'stretch_select::' --locked
cargo +nightly test -p cadcraft-engine --test it 'trim_closed_polyline::' --locked
cargo +nightly test -p cadcraft-engine --test it 'break_trim_keep_handle::' --locked
cargo +nightly test -p cadcraft-engine --test it 'modify_curves::' --locked
cargo +nightly test -p cadcraft-engine --test stretch_window_ortho --locked
```

## 附录 B：关键源码阅读入口

HyCAD 链接指向本仓库相对路径，结论对应第 2 节记录的 commit；CADCraft/GPUI 链接固定到各自不可变 commit。若当前文件以后变化，应通过 Git 对照快照。

| 要验证的结论 | 首要源码 |
| --- | --- |
| 正式 UI 中哪些命令只有提示 | [Web 分派][H03]，关注 `case "extend"`、`case "stretch"`、`case "join"` 等 |
| TRIM/EXTEND 算法缺口和测试为什么没发现 | [HyCAD 几何修改命令][H08]，关注 `TrimCommand::execute`、`ExtendCommand::execute` 及 tests |
| TRIM 的成功反馈和多目标 pick | [Cloud editing facade][H05]，关注 `trim_selection` |
| 参数错误后命令持续被拒绝 | [CommandManager][H09]，关注 `is_executing` 与 `validate()?` 顺序 |
| 两套文档/命令路径 | [CloudApp][H02]、[DocumentCommandManager][H06] |
| 引擎能否脱离 UI 使用 | [CADCraft engine manifest][C02]、[Session][C19] |
| TRIM 为什么应整体复用 | [几何与对象替换][C05]、[交互/模式][C06] |
| STRETCH 的实际边界 | [拉伸实现][C07]、[交互测试][C20]、本报告附带探针 |
| 大图快照与增量候选 | [EntityStore][C09]、[空间索引][C25] |
| SHX 源码比 README 更完整 | [SHX 解释器][C14]、[字体表][C15] |
| 文件保留能力与局限 | [Foreign][C17]、[格式差异][C18]、[DWG 桥][C22] |
| 渲染层到底包含哪些职责 | [DisplayList][C10]、[build pipeline][C12]、[egui GPU callback][C23] |
| GPUI 当前多平台与集成限制 | [平台入口][G01]、[Surface][G06]、[WGPU crate][G07] |




<!-- Fixed source references for this research snapshot. -->

[C00]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/README.md
[C01]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/Cargo.toml
[C02]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/Cargo.toml
[C03]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/cmd.rs
[C04]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/session/execute.rs
[C05]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/cmd/modify/trim.rs
[C06]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/cmd/trimextend.rs
[C07]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/cmd/modify/stretch.rs
[C08]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/cmd/modify2/trimext.rs
[C09]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/doc/src/store.rs
[C10]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/render/src/display.rs
[C11]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/render/Cargo.toml
[C12]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/render/src/pipeline.rs
[C13]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/ui-egui/src/canvas/rebuild.rs
[C14]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/fonts/src/shx/mod.rs
[C15]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/fonts/src/shx/table.rs
[C16]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/constraints/Cargo.toml
[C17]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/doc/src/foreign.rs
[C18]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/docs/file-format-parity.md
[C19]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/lib.rs
[C20]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/tests/it/stretch.rs
[C21]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/dwg/Cargo.toml
[C22]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/dwg/src/lib.rs
[C23]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/ui-egui/src/gpu.rs
[C24]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/Cargo.lock
[C25]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/engine/src/spatial.rs
[C26]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/NOTICE
[C27]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/ATTRIBUTION.md
[H00]: ../../../Cargo.toml
[H01]: ../../ARCHITECTURE.md
[H02]: ../../../hycad-app-cloud/src/lib.rs
[H03]: ../../../hycad-app-cloud/index.html
[H04]: ../../../hycad-app-cloud/web/modules/command_state.js
[H05]: ../../../hycad-app-cloud/src/cloud_app/editing.rs
[H06]: ../../../hycad-controller/src/document_command.rs
[H07]: ../../../hycad-app-cloud/src/command_parser.rs
[H08]: ../../../hycad-commands/src/geometry_editing_commands.rs
[H09]: ../../../hycad-commands/src/command_manager.rs
[H10]: ../../../hycad-commands/src/advanced_editing_commands.rs
[H11]: ../../../apps/hycad-desktop-tauri/src-tauri/src/main.rs
[H12]: ../../ARCHITECTURE.md
[H13]: ../../../hycad-core/src/renderer.rs
[H14]: ../../../hycad-core-types/src/geometry_store.rs
[H15]: ../../../hycad-core-types/src/font_mapper.rs
[H16]: ../../ARCHITECTURE.md
[H17]: ../../../hycad-core-types/src/geometry.rs
[H18]: ../../../hycad-parser/src/dxf_parser.rs
[H19]: ../../../hycad-app-cloud/src/export_manager.rs
[H20]: ../../../hycad-plugin-api/src/lib.rs
[H21]: ../../../hycad-core/src/crdt_sync.rs
[H22]: ../../../hycad-collaboration-server/src/server.rs
[H23]: ../../UPGRADE.md
[G01]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui_platform/src/gpui_platform.rs
[G02]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui_linux/Cargo.toml
[G03]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui_windows/Cargo.toml
[G04]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui_web/Cargo.toml
[G05]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui/README.md
[G06]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui/src/elements/surface.rs
[G07]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui_wgpu/Cargo.toml
[G08]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/crates/gpui/Cargo.toml
[G09]: https://github.com/zed-industries/zed/blob/22580c6e6970de1aebf653a012765025fe8bf0f7/Cargo.toml
[A01]: https://help.autodesk.com/cloudhelp/2026/ENU/AutoCAD-Core/files/GUID-B1A185EF-07C6-4C53-A76F-05ADE11F5C32.htm
[A02]: https://help.autodesk.com/cloudhelp/2020/ENU/AutoCAD-Core/files/GUID-F000A502-D39E-4D31-A8E2-4A626473FB72.htm
[A03]: https://help.autodesk.com/view/ACD/2026/ENU/index.html?guid=GUID-64F8B700-23B3-4BD6-8C03-66121AA13E8F
[C28]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/constraints/src/lm.rs
[C29]: https://github.com/storytold/cadcraft/blob/a3d9348f63c2ad35391cc93980dc7ee7366f2ad6/crates/constraints/src/lib.rs
