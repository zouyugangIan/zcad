# CADCraft 按钮逐项核验（2026-11-17）

范围为正式工作区 `hycad-app-cloud/index.html`，包括 Ribbon 44 个按钮、底部 17 个快捷按钮以及文件、图层、显示与状态控件。重复按钮复用同一个 CADCraft 命令会话，不另建命令实现。

## 核验方式

- 追踪按钮 → `command_ui` → `CloudApp` → `CadRuntime` → CADCraft Session → 权威文档 → 显示投影/renderer。
- 原始 WASM 领域探针用 `start_command + parse_command` 完成真实操作；没有通过 JSON execute 捷径创建测试几何。`drawing.inspect` 只用于读取权威实体、实际坐标和标注测量值。
- 浏览器测试真正点击按钮、输入参数、拖动鼠标和下载/重开 DXF；原生颜色选择器使用选择事件模拟，之后的权威颜色、DOM 样式和 Undo 均走真实链路；测试观测对象只注入测试响应，不进入产品页面。框选不使用强制点击规避遮挡。
- 新增 Rust 回归检验完整投影仅重建一次、重生成后 redo 保留、表格公式重新计算、普通编辑仍走增量，以及实时缩放的视图历史和 backing-store 比例。

最终浏览器结果：**65 项通过、0 失败、0 跳过**（headed Edge，37.8 秒）。其中新增按钮/交互测试 56 项，既有打开/启动/历史回归 9 项；另有 DPR=2 的真实浏览器坐标回归 4 项、Rust 回归 10 项、模块测试 17 项、前端单元测试 85 项与 TypeScript 检查全部通过。原始修复前领域探针为 38 个按钮中 37 个有效完成，Text 错误映射至 MTEXT；额外 TEXT 控制场景证明核心单行文字正常。

## 已发现并修正的问题

1. 命令选择提示期间 `mousemove` 被 `!commandInProgress` 阻断，MOVE/STRETCH 等先命令后拖框不可达。
2. mouseup 依赖上一 RAF 的矩形，快速拖框或最终位置变化可能变成点选；外释放遗留 click 抑制会吞下一次基点。
3. WASM 的嵌套 Map 快照未规范化，Worker 得到空实体；AABB Crossing 粗筛结果可能错误高亮。现在规范化边界，交付预览由 CADCraft 精判，并拒绝过期 generation。
4. REGEN 仅触发核心 touch、宿主未重建投影。现在按核心注册表识别 REGEN/REGENALL/REDRAW，强制一次完整投影，并复用完整线型、空间索引、缓存与 GPU 缓冲重建。普通相机移动不做全量重建。
5. Text 的 `T` 是 CADCraft 的 MTEXT 别名。单行 Text 按钮改为 `TEXT`，保留核心 T/MT 的原有含义。
6. 图层编辑后工具栏 Undo/Redo 未刷新；合法零线宽被当默认值；冻结层的显示开关无法真正显示；设为当前图层后未同步解冻后的投影。以上已修正并保留可撤销历史。
7. 顶部 Redo 未退出活动绘图命令，可能留下伪造的历史描述；现与顶部 Undo 一样先取消待定输入。
8. 默认 Realtime Zoom 只有核心状态、缺少宿主拖动桥接。现由结构化 `realtime_zoom` 状态驱动，backing-store dy 直接交给 CADCraft，复用一次视图历史，处理释放/失焦/取消。
9. 长状态文本与性能栏可盖住底部 ESC/命令输入；图层面板从固定 top=48px 开始覆盖右侧 Ribbon/List。状态栏现固定高度并截断长文本保留 title；图层面板和其开关位于绘图区内。
10. 成功/错误通知条及未清理的旧计时器会在操作途中改变画布尺寸，造成鼠标坐标和 Realtime 缩放偏移。通知改为不参与布局、不拦截指针的覆盖层，更新通知时取消旧计时器；另验证通知过期前后画布 bounds 完全一致。

## 绘图、修改、标注、测量：38 个实际操作配方

表内每个 `/` 分隔项独立按 Enter 提交，`⏎` 为空 Enter；修改、半径/角度标注等前置图形见测试 fixture 的 `setup`，同样通过实际命令输入创建。

| 按钮 | 实际核心命令 | 输入 | 断言依据 |
|---|---|---|---|
| Line | `L` → `line` | 0,0 / 100,0 / ⏎ | Line；逻辑实体 1 个 |
| Polyline | `PL` → `pline` | 0,0 / 100,0 / 100,100 / Close | Polyline；逻辑实体 1 个 |
| Circle | `C` → `circle` | 0,0 / 50 | Circle；逻辑实体 1 个 |
| Arc | `A` → `arc` | 0,0 / 50,50 / 100,0 | Arc；逻辑实体 1 个 |
| Rectangle | `REC` → `rectang` | 0,0 / 100,100 | Polyline；逻辑实体 1 个 |
| Polygon | `POL` → `polygon` | 4 / 0,0 / Inscribed / 50 | Polyline；逻辑实体 1 个 |
| Ellipse | `EL` → `ellipse` | -50,0 / 50,0 / 20 | Ellipse；逻辑实体 1 个 |
| Spline | `SPL` → `spline` | 0,0 / 50,50 / 100,0 / ⏎ | Spline；逻辑实体 1 个 |
| Hatch | `H` → `hatch` | 50,50 / ⏎ | Hatch；逻辑实体 2 个 |
| Point | `PO` → `point` | 20,30 | Point；逻辑实体 1 个 |
| Move | `M` → `move` | ALL / ⏎ / 0,0 / 20,30 | Line；逻辑实体 1 个；核对实际坐标 |
| Copy | `CO` → `copy` | ALL / ⏎ / 0,0 / 20,30 / ⏎ | Line；逻辑实体 2 个 |
| Rotate | `RO` → `rotate` | ALL / ⏎ / 0,0 / 90 | Line；逻辑实体 1 个；核对实际坐标 |
| Scale | `SC` → `scale` | ALL / ⏎ / 0,0 / 2 | Line；逻辑实体 1 个；核对实际坐标 |
| Mirror | `MI` → `mirror` | ALL / ⏎ / 0,-100 / 0,100 / No | Line；逻辑实体 2 个 |
| Trim | `TR` → `trim` | 50,0 / ⏎ | Line；逻辑实体 4 个 |
| Extend | `EX` → `extend` | 99,0 / ⏎ | Line；逻辑实体 2 个；核对实际坐标 |
| Offset | `O` → `offset` | 10 / 50,0 / 50,50 / ⏎ | Line；逻辑实体 2 个；核对实际坐标 |
| Fillet | `F` → `fillet` | Radius / 10 / 50,0 / 0,50 | Arc；逻辑实体 3 个 |
| Chamfer | `CHA` → `chamfer` | Distance / 10 / 20 / 50,0 / 0,50 | Line；逻辑实体 3 个 |
| Stretch | `S` → `stretch` | C / 90,-10 / 110,10 / ⏎ / 0,0 / 20,30 | Line；逻辑实体 1 个；核对实际坐标 |
| Break | `BR` → `break` | 50,0 / First / 30,0 / 70,0 | Line；逻辑实体 2 个 |
| Join | `J` → `join` | ALL / ⏎ | Polyline；逻辑实体 1 个 |
| Explode | `X` → `explode` | ALL / ⏎ | Line；逻辑实体 4 个 |
| Array | `ARRAY` → `array` | ALL / ⏎ / Rectangular / ASsociative / No / COUnt / 2 / 2 / ⏎ | Line；逻辑实体 4 个 |
| Erase | `E` → `erase` | ALL / ⏎ | 逻辑实体 0 个 |
| Linear dimension | `DLI` → `dimlinear` | 0,0 / 100,0 / 50,30 | Dimension；逻辑实体 1 个；测量值 100 |
| Aligned dimension | `DAL` → `dimaligned` | 0,0 / 30,40 / 0,50 | Dimension；逻辑实体 1 个；测量值 50 |
| Radius dimension | `DRA` → `dimradius` | 50,0 / 80,60 | Dimension；逻辑实体 2 个；测量值 50 |
| Diameter dimension | `DDI` → `dimdiameter` | 50,0 / 80,60 | Dimension；逻辑实体 2 个；测量值 100 |
| Angular dimension | `DAN` → `dimangular` | 50,0 / 0,50 / 40,40 | Dimension；逻辑实体 3 个；测量值 1.5707963 |
| Text button | `TEXT` → `text` | 0,0 / 10 / 0 / Single line text / ⏎ | Text；逻辑实体 1 个 |
| MText | `MT` → `mtext` | 0,0 / 100,50 / First line / Second line / ⏎ | MText；逻辑实体 1 个 |
| Leader | `LE` → `leader` | 0,0 / 100,100 / ⏎ / Leader note / ⏎ | Leader；逻辑实体 2 个 |
| Distance | `DI` → `dist` | 0,0 / 30,40 | 逻辑实体 0 个；核对实际测量输出 |
| Area | `AREA` → `area` | 0,0 / 100,0 / 100,100 / 0,100 / ⏎ | 逻辑实体 0 个；核对实际测量输出 |
| ID | `ID` → `id` | 30,40 | 逻辑实体 0 个；核对实际测量输出 |
| List | `LIST` → `list` | ALL / ⏎ | 逻辑实体 1 个；核对实际测量输出 |

## 其余 Ribbon 与视图按钮

| 按钮 | 核验行为 |
|---|---|
| Regen / RE | 真实完整投影与 renderer 重建；几何、选择和正常文档的 redo 保留；表格公式真实重算 |
| Zoom / Z | `2x` 缩放；Enter 默认 Realtime 后拖拽改变核心视图，ZP 恢复 |
| Pan / P | 两点平移后视图中心确实改变 |
| Extents / ZE | 按权威图纸范围适配视图 |
| Window / ZW | 两点改变可视窗口、缩放比例 |
| Previous / ZP | 恢复 CADCraft 视图历史 |
| 顶部 Fit / Reset | 两者均调用 Extents；当前 Reset 不额外清零旋转 |

## 宿主、文件与动态图层控件

| 控件 | 接线与核验 |
|---|---|
| Open | 标准文件选择/input，真实 DXF reader 替换同一个权威文档；打开及重复打开已有端到端覆盖 |
| Save / Export | 从 CADCraft 权威文档写 DXF；验收下载修改后文件再打开核对实际坐标 |
| Undo / Redo | 真正的 CADCraft 历史栈；按钮随文件/命令/图层编辑刷新；命令中的顶部 Redo 已修复 |
| 当前图层 | 核心 current layer 与自动解冻行为同步到显示投影 |
| 图层显隐/锁定 | 修改权威图层、更新实际显示和选择快照，可撤销 |
| 全部显隐/全部锁定 | 沿用各图层同一修改入口；每层操作分别进入历史 |
| 图层颜色 | 色盘选择后修改权威 RGB，再更新显示投影 |
| 图层线宽 | 写入真实 DXF lineweight；0.00 mm 不再被 UI 显示为 Default |
| 图层搜索 | 过滤当前列表；不修改文档或另建命令 |
| 折叠/展开图层面板 | 真实 DOM 布局改变；窄屏与长文件名下检查控件可点击 |
| SNAP | 同一个 CADCraft Session 的 OSMODE，非仅按钮换色 |
| LW / Scale | renderer 的线宽显示/比例；本来属于显示设置 |
| 主题 | 页面主题与 renderer 主题同步 |
| FPS/CPU/GPU/MEM/TEXT/GEO/HEALTH | HUD/指标显示状态开关；本来属于宿主显示层 |
| 底部 17 个快捷按钮 | L/C/A/REC/PL/M/CO/E/TR/O/Z/P/RE/U/REDO/DI/ESC；复用 Ribbon/历史入口，另验收实际点击和有效操作 |

## 仍需明确的行为边界

- 空闲选择沿用项目原有契约：默认 Replace、Shift Add、Ctrl/Cmd Toggle；不是直接采用 CADCraft 的 PICKADD 累加/Shift 移除策略。命令内的对象选择语法由 CADCraft 处理。
- 顶部 Undo 取消待定命令后撤销一个已提交事务；底部 U 在部分连续命令中使用核心的命令内撤销。这是两个入口目前不同的语义。
- Export 按钮目前导出 DXF，与 Save 共用文件操作；没有 SVG/PDF/PNG 格式选择界面。
- 有效样例通过不等于所有 CAD 边界语义或 AutoCAD 完整兼容。保留 TRIM/EXTEND/STRETCH、块与复杂标注的扩展手工验收清单。
- 本次修复已于 2026-11-17 发布至 [Cloudflare 正式地址](https://hycad.q276238590.workers.dev)，版本 `107d8436-c2b2-49a3-a6e9-81e8fce63fa7`。

发布前另对最终 Binaryen `-O3` 优化产物运行同一套浏览器测试，经本地 Cloudflare runtime 服务：**65 项通过、0 失败、0 跳过**（42.0 秒）。线上 HTML、框选模块和引擎 JS 的 SHA256 与该发布包一致；WASM 响应长度为 25,176,651 字节，缓存、跨源隔离和路由检查通过。线上 WASM 未全量下载做 SHA256 比对。

## 验收环境与复现

本轮使用已有锁定依赖、LLVM release WASM 和本机 headed Edge。初次功能验收的 WASM SHA-256 为 `7362f4736e6e2981a0c59306d24c9a9e2e53df3451b247f82e9feca0763597ef`；最终发布包再经固定 Binaryen 132.0.0 `-O3` 优化，WASM SHA-256 为 `028c8cc24cb8cfbe0ea7547c593d2c848b4d698b77346a3b8978892aed9f9463`。

```bash
bun run --cwd apps/hycad-web-ui build:wasm
PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH=/usr/bin/microsoft-edge bun run --cwd apps/hycad-web-ui test:e2e:prepared cadcraft-buttons.spec.ts --project=chromium --headed
CARGO_BUILD_JOBS=1 cargo test --offline --locked -p hycad-runtime --lib --test editing --test regeneration --test realtime_zoom
```

上面的浏览器路径对应本机；已安装 Playwright Chromium 的环境可不设该环境变量。

## 可复用证据

- `apps/hycad-web-ui/tests/e2e/cadcraft-buttons.spec.ts`：DOM 点击与核心结果验收。
- `apps/hycad-web-ui/tests/fixtures/cadcraft-buttons.json`：38 个按钮的独立输入与预期值。
- `hycad-app-cloud/web/modules/selection*.test.mjs`：Map、精确预览、过期响应、同帧释放及实时缩放输入。
- `hycad-runtime/tests/regeneration.rs`、`realtime_zoom.rs`：核心重生成和视图历史回归。
- `artifacts/local/button-interactive-audit.json`：修复前完整领域探针原始结果。
- `artifacts/local/button-dom-report.json`：65 项最终浏览器测试原始报告。
- `artifacts/local/button-dom-hidpi-report.json`：DPR=2、4 项坐标与拖拽回归原始报告。

- `artifacts/local/button-release-report.json`：最终优化发布包的 65 项浏览器测试。
- `artifacts/release/hycad-cloudflare.deployment.json`：Cloudflare 当前发布版本和验证回执。
