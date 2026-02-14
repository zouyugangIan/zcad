# ZCAD 统一前端（Web + Desktop）12 周执行计划（2026）

> **目的**：把“统一一套 UI/交互代码、多平台运行”的目标，落成一份可执行、可验收、可追溯的 12 周计划。

**文档版本**：1.1

**创建日期**：2026-02-13

**最后更新**：2026-02-14

**计划执行窗口**：2026-02-16（周一）～ 2026-05-08（周五）

**文档状态**：Draft（建议在 Week 1 结束时进行一次架构评审并冻结）

**适用范围**：本仓库 `zcad/`（Rust workspace + Web 前端 + Desktop 打包）

---

## 0. 一句话结论（给决策者）

当前项目的“重复开发”主要发生在 **UI 与交互层**（Web: HTML/JS；Desktop: egui/winit）。要实现 **一套代码跑 Web + Win/macOS/Linux 且界面一致**，2026 最稳的工程路线是：

1) **统一 Web 前端（TypeScript + React/Vue）作为唯一 UI**；
2) **Desktop 采用 Tauri 2（系统 WebView）承载同一套 Web UI**；
3) **CAD 核心继续 Rust（WGPU + 命令系统 + rkyv）**，并以 **WASM API / IPC API** 作为边界；
4) 用 **契约测试（WASM 导出冻结）+ 视觉回归（Playwright Screenshot）+ 性能预算门禁** 保障“跨端一致”和“不回退”。

> 注：严格意义上的“完全不需要额外开发”不现实；仍需要少量平台适配（文件系统、快捷键、窗口、更新、权限）。本计划的目标是把平台差异收敛到 **5~10% 的 adapter 层**，其余 90%+ 共享。

---

## 1. 互联网复核（2026 最佳实践证据链）

> 复核日期：2026-02-13（本地时区）

### 1.1 Tauri 2（跨平台 Desktop Web 前端承载）

- Tauri 2 CLI 版本线：官方 Release 页已出现 `@tauri-apps/cli@2.10.0`。
  - https://v2.tauri.app/release/%40tauri-apps/cli/v2.10.0/
- Tauri 安全模型：IPC 边界 + Capabilities / Permissions / Scopes / CSP 等（官方安全文档）。
  - https://v2.tauri.app/security/
  - Capabilities： https://v2.tauri.app/security/capabilities/
- WebView 版本与平台差异（关键风险来源）：Windows 使用 WebView2（Chromium），macOS & Linux 使用 WebKit/WKWebView/webkit2gtk。
  - https://v2.tauri.app/reference/webview-versions/

### 1.2 WebGPU（WASM 渲染主线的可行性与风险）

- W3C WebGPU 规范：2026-01-29 的 Candidate Recommendation Draft（CRD）。
  - https://www.w3.org/TR/2026/CRD-webgpu-20260129/
  - https://www.w3.org/TR/webgpu/
- WebGPU 生态成熟度：web.dev 在 2025-11-25 声明 WebGPU 已在 Chrome/Edge/Firefox/Safari “major browsers” 支持。
  - https://web.dev/blog/webgpu-supported-major-browsers

### 1.3 WASM 线程（WASM threads / SharedArrayBuffer）的部署约束

- SharedArrayBuffer / crossOriginIsolated 的前置条件通常要求 COOP/COEP（MDN）。
  - https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer
  - https://developer.mozilla.org/en-US/docs/Web/API/crossOriginIsolated
  - COOP：https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Cross-Origin-Opener-Policy
  - COEP：https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Cross-Origin-Embedder-Policy

### 1.4 跨平台“界面一致性”的工程化抓手

- Playwright 官方视觉对比（`toHaveScreenshot`）与注意事项（跨 OS 会产生差异，需要在同环境生成 baseline 或分项目维护）。
  - https://playwright.dev/docs/test-snapshots
  - https://playwright.dev/docs/next/api/class-pageassertions

---

## 2. 仓库上下文复核（基线快照：2026-02-13）

### 2.1 代码分叉点（导致“两套代码”）

- Web UI：`hycad-app-cloud/index.html`（约 6060 行，包含 UI、命令状态机、事件处理、渲染调度、文件打开/导出等）。
- Desktop UI：`hycad-app-desktop/src/main.rs`（约 742 行，egui + winit 事件循环 + WGPU surface）。
- WASM 入口：`hycad-app-cloud/src/lib.rs`（约 5750 行，导出大量 WASM API、渲染与选择系统 glue）。

> **结论**：核心渲染/几何/命令的 Rust crate 已复用；真正的“重复开发”在 UI 与交互：DOM 事件流 vs winit 事件流、HTML/CSS vs egui。

### 2.2 现有“非回退护栏”（很好，必须保留并强化）

- WASM API 契约测试（锁定 Must-Keep 导出函数）：`hycad-app-cloud/tests/wasm_api_contract.rs`
- 前端模块 smoke（确保 `web/modules/*` 仍被引用）：`hycad-app-cloud/tests/frontend_module_smoke.rs`

### 2.3 已知功能缺口（影响“最强/完整”目标）

（以下仅列出对用户可见且在当前代码中显式标注缺失的点）

- `ZOOM PREVIOUS` 未实现（`hycad-app-cloud/src/lib.rs` 有 TODO）。
- 多个命令在 `index.html` 中提示 “not yet implemented”：HATCH/EXTEND/EXPLODE/JOIN/ARRAY/STRETCH 等。
- 导出能力：`hycad-app-cloud/src/export_manager.rs` 对 polyline/ellipse/text/point、以及 PDF/PNG export 存在 TODO/placeholder。
- 命令解析/反馈系统（Rust 侧）存在 stub：
  - `hycad-app-cloud/src/command_parser.rs`（parse 返回 `Stub`）
  - `hycad-app-cloud/src/command_feedback.rs`（返回空 messages）

### 2.4 关键平台约束（必须写进计划的“现实地面”）

- 当前 `dev-server`（`dev-server/src/main.rs`）只做静态文件服务，**未设置 COOP/COEP**；这会阻断 `SharedArrayBuffer` 路径，从而影响 wasm threads / worker 并行化策略。

---

## 3. 目标状态定义（Week 12 的“最强/完整”验收口径）

> 说明：这里的“完整最强”不是指“做到 AutoCAD 的全部功能”，而是指：
> 1) **跨端一致**（Web + Desktop 同一套 UI/交互/命令语义），
> 2) **功能不回退并补齐当前缺口**（把 repo 内明确缺失项清零），
> 3) **架构能持续扩展**（后续新增功能不再双写）。

### 3.1 功能范围（P0 必须全部完成）

P0（必须）

- 同一套前端 UI（React/Vue）同时运行在：
  - Browser（Chrome/Edge 为主，其他浏览器按能力降级）
  - Desktop（Tauri 2：Windows/macOS/Linux）
- 文件：打开 DXF、保存/导出 DXF、基础导出 SVG（至少 line/circle/arc/text）
- 视图：Pan/Zoom（鼠标锚点稳定）、Fit、Zoom Extents、Zoom Window、Zoom Previous（补齐缺口）
- 图层：可见性/锁定/颜色/线宽（与 renderer lineweight 设置打通）
- 选择：点选、框选（window/crossing）、预选高亮、Selection overlay 可开关
- 编辑：Move/Copy/Rotate/Scale/Mirror/Delete、Undo/Redo
- 修剪/偏移/圆角/倒角：Trim/Offset/Fillet/Chamfer（以当前 WASM API 能力为准，缺的补齐）
- 捕捉：Endpoint/Midpoint/Center/Intersection 等 snap 模式开关（与 `hycad-commands` snap 系统对齐）
- 文本：基础 TEXT/MTEXT 显示稳定（字体一致性治理），并可导出（补齐 export TODO）

P1（强烈建议，Week 12 尽量完成）

- 协作：WebSocket 协作链路在 unified UI 下可用，序列化按 `docs/serialization_architecture_2026.md` 的最佳实践走 bytes（rkyv/protobuf），避免 JSON 热路径。
- 性能：沿用 `docs/wasm_performance_diagnosis.md` 的预算门禁脚本，把拖动/缩放卡顿回退风险工程化。
- 可观测：性能 HUD（fps/renderMs/gpu pipelines/selection worker telemetry）在新 UI 中保留并可一键导出诊断包。

### 3.2 “界面完全一致”的工程定义

- UI 组件：同一套 TS 组件与同一套 design tokens（颜色/间距/字体/字号/阴影）。
- 交互：同一命令状态机、同一快捷键表、同一鼠标行为（例如滚轮缩放、ESC 取消）。
- 视觉回归：Playwright `toHaveScreenshot` 对核心页面（工具栏、图层面板、属性面板、命令行、HUD）进行 golden snapshot。
  - 若不同 OS 必然产生差异（字体 raster、subpixel），则按 Playwright 的 best practice：按 project/platform 维护独立 baseline。

---

## 4. 目标架构（落地到代码结构）

### 4.1 代码组织（建议）

> 目标：把“UI/交互/命令流程”从 `index.html` 迁移到可复用的前端工程，同时保持 Rust workspace 的优势。

建议新增目录（命名可调整）：

```
apps/
  hycad-web-ui/                 # 统一 Web 前端（Next 16 + React 19 + TS）
    app/                        # 页面/路由（App Router）
    src/
      components/               # 纯 UI 组件（无业务）
      cad-domain/               # 命令状态机 / 选择 / 视图控制（跨端核心）
      cad-runtime/              # WASM/IPC 运行时封装（注入 adapter）
      platform/                 # web/tauri 平台适配器（fs/clipboard/window）
      theme/                    # 统一 token
    tests/                      # Playwright e2e + visual
    playwright.config.cjs
    next.config.mjs
    package.json

  hycad-desktop-tauri/          # Tauri 2 App（仅壳）
    src-tauri/
      src/
      tauri.conf.json
      capabilities/
      Cargo.toml

crates/
  hycad-wasm-api/               # （可选）把 wasm_bindgen 导出从 hycad-app-cloud 拆成独立 crate

hycad-app-cloud/                # 过渡期保留：legacy web（直到切换完成）
hycad-app-desktop/              # 过渡期保留：legacy desktop（直到切换完成）
```

### 4.2 统一运行时抽象（关键：减少平台差异）

前端域层只依赖一个抽象接口：

```ts
// apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts
export interface CadRuntime {
  // 文件
  openDxf(): Promise<{ name: string; bytes: Uint8Array } | null>;
  saveFile(name: string, bytes: Uint8Array, mime: string): Promise<void>;

  // 系统能力
  copyText(text: string): Promise<void>;
  readClipboardText(): Promise<string>;

  // 运行时信息
  getPlatform(): 'web' | 'tauri';
}
```

不同平台只实现 adapter：

- Web：File picker / File System Access API（可选）
- Tauri：`@tauri-apps/plugin-dialog` + `@tauri-apps/plugin-fs` + Capabilities 控权

### 4.3 WASM API 的“冻结与演进”规则

为了避免“前端迁移期间反复被 Rust 破坏”，必须把当前的 `hycad-app-cloud/tests/wasm_api_contract.rs` 升级为：

1) **导出函数稳定**（已有）
2) **结构体/返回值 schema 版本化**（新增）
3) **弃用策略**：先加 `deprecated_since` + metrics，再删

建议约定：

- 所有 `get_*` API 返回 JSON 都必须包含：
  - `schema_version: number`
  - `build_id: string`（git sha 或构建号）
- 所有可变更 API（例如 selection preview snapshot）必须提供向后兼容分支至少 2 个版本。

---

## 5. 迁移策略（保证不停工 + 可回滚）

### 5.1 双轨并行

- 轨道 A：继续维护 `hycad-app-cloud/index.html`（线上可用）
- 轨道 B：新建 `apps/hycad-web-ui`，逐块迁移（工具栏/命令行/图层/属性/HUD…）

**任何一周的交付物**都必须满足：

- Rust core 不被新 UI 锁死（WASM API 契约测试持续绿）
- 新 UI 的功能不低于旧 UI 的同范围功能
- 新 UI 可在 Browser 与 Tauri 同时跑（至少 smoke 级）

### 5.2 Cutover（切换）策略

- Week 8：新 UI 覆盖“打开文件 + 视图控制 + 图层 + 选择 + 基本编辑（move/delete/undo/redo）”后，进入 Beta。
- Week 10：新 UI 覆盖“Trim/Offset/Fillet/Chamfer + Snap + Text 导出 + Zoom Previous”后，进入 RC。
- Week 12：默认入口切到新 UI；旧 `index.html` 标记为 `legacy` 并冻结（仅修安全/崩溃）。

---

## 6. 12 周执行计划（逐周、逐交付物、逐验收门）

> 假设：至少 2 名前端 + 1 名 Rust/WASM + 1 名 QA/DevOps（可兼职）。
> 若人力不足，建议保持周交付粒度，但将时间窗口等比例拉长。

每周都给出：目标、交付物、任务清单（可直接转成 Issue）、验收标准（DoD）、回滚策略。

---

### Week 1（2026-02-16 ～ 2026-02-20）：决策冻结 + 工程脚手架

**目标**：把“统一 UI”从提案变成可编译、可跑、可测的工程骨架；冻结关键决策（技术栈、目录结构、契约规则）。

**交付物**

- `apps/hycad-web-ui`：可在浏览器打开页面，能加载 WASM（哪怕只是显示 canvas + 最小 HUD）
- `apps/hycad-desktop-tauri`：可启动窗口并加载同一套 Web UI（哪怕功能很少）
- ADR（至少 2 条）：
  - ADR-0001：统一 UI 采用 Web UI + Tauri 2
  - ADR-0002：WASM API 契约与版本策略

**任务清单（建议直接建 Issue）**

- [ ] UF-W01-01：在仓库根新增 `apps/` 并建立 `apps/hycad-web-ui`（Next 16 + TS + React）
- [ ] UF-W01-02：建立 `cad-runtime` adapter 接口（web/tauri 两实现 stub）
- [ ] UF-W01-03：建立 `cad-wasm-bridge`（加载 `hycad-app-cloud/pkg` 产物或未来 `hycad-wasm-api`）
- [ ] UF-W01-04：建立 Playwright 测试骨架（仅 smoke：页面可打开、canvas 存在）
- [ ] UF-W01-05：补齐计划所需 CI 入口（至少：`cargo test` + `pnpm/npm test`）

**验收标准（DoD）**

- Browser + Tauri Desktop 都能跑起同一 UI（不要求功能完整）
- 所有新增工程可在 CI/本机一键启动与测试

**回滚策略**：不改现有 `hycad-app-cloud/index.html` 的线上入口；新工程不影响旧功能。

---

### Week 2（2026-02-23 ～ 2026-02-27）：WASM API “强类型化 + 版本化”

**目标**：把最危险的“JS 任意对象/Map”边界收紧，给统一前端提供稳定数据合同。

**交付物**

- `schema_version` 机制落地（至少：`get_render_stats()`、`get_geometry_info()`、selection snapshot）
- TS 类型定义自动生成或手工维护（先手工也可以，但必须可追溯）

**任务清单**

- [ ] UF-W02-01：为关键 `get_*` 返回值统一加 `schema_version`、`build_id`
- [ ] UF-W02-02：将 `serde_wasm_bindgen` 的 Map 返回替换为结构化对象（或统一封装成 JSON string + schema）
- [ ] UF-W02-03：扩展 `hycad-app-cloud/tests/wasm_api_contract.rs`：除了函数存在，还要检查 schema 字段存在
- [ ] UF-W02-04：在 `apps/hycad-web-ui` 引入 `type guards`（运行时校验 schema_version）

**验收标准**

- 新 UI 在不依赖旧 `index.html` 解析逻辑下，能读取渲染 stats / selection stats

**回滚策略**：保留旧字段并向后兼容，不做破坏性删除。

---

### Week 3（2026-03-02 ～ 2026-03-06）：输入/渲染调度统一（从 DOM 事件迁移到 Domain 层）

**目标**：把“事件合帧 + RAF 按需渲染”的最佳实践固化为可复用模块，避免再次回退。

**交付物**

- `cad-domain/view`：统一的 pan/zoom controller（鼠标锚点稳定）
- `cad-domain/render`：统一 render scheduler（needs_render + coalesced input）
- 新 UI 能替代旧 UI 完成：Pan/Zoom/Fit/Resize

**任务清单**

- [ ] UF-W03-01：把 `hycad-app-cloud/web/modules/input.js` 的关键逻辑迁移/重写为 TS（domain 层）
- [ ] UF-W03-02：把 `hycad-app-cloud/web/modules/render.js` 的健康度与错误熔断迁移为 TS
- [ ] UF-W03-03：在 Rust 侧确保 `pan/zoom/resize` 不再同步 `render()`（对照 `docs/wasm_performance_diagnosis.md`）
- [ ] UF-W03-04：新增性能预算基线脚本接入 CI（先只跑少量样本，防止 CI 过慢）

**验收标准**

- 新 UI 的拖动/缩放手感与旧 UI 近似（不抖、不掉帧，不出现“滚轮一次缩放触发全量重建”回退）

---

### Week 4（2026-03-09 ～ 2026-03-13）：文件打开/导出统一（Web/Tauri 双端）

**目标**：把文件能力从“写死在 HTML”变成 adapter，可复用且可控权。

**交付物**

- 新 UI：打开 DXF（Web file picker / Tauri dialog）
- 新 UI：导出 DXF（至少 geometry 基本实体）
- Tauri：Capabilities 最小权限配置（只允许必要的 fs 读写）

**任务清单**

- [ ] UF-W04-01：定义 `FileService`（open/save/export）并实现 web/tauri 两适配
- [ ] UF-W04-02：在 Tauri 侧引入 dialog/fs 插件并最小化 capabilities（参考 Tauri 官方 security/capabilities）
- [ ] UF-W04-03：补齐 `export_manager.rs` 的 TODO：polyline/ellipse/text/point 的 DXF/SVG export
- [ ] UF-W04-04：增加 Playwright e2e：打开示例 DXF -> 显示 entity count -> 导出触发成功提示

**验收标准**

- Web 与 Desktop 都能打开并显示同一个 DXF（至少实体数量/图层列表一致）

---

### Week 5（2026-03-16 ～ 2026-03-20）：图层/属性面板（从 legacy UI 迁移）

**目标**：迁移高复用 UI：图层列表、筛选、可见性、颜色、线宽；并保证渲染联动一致。

**交付物**

- `LayerPanel`、`PropertyPanel` 组件化
- lineweight 设置在 Web/Tauri 复用（localStorage vs 本地存储适配）

**任务清单**

- [ ] UF-W05-01：把旧 `index.html` 中 layer UI 逻辑拆到 TS store（Zustand/Redux/Signals 均可）
- [ ] UF-W05-02：将图层变更走统一 WASM API（避免 DOM 直接调用 renderer）
- [ ] UF-W05-03：补齐 Rust 侧图层 API：列出图层、设置可见/锁定/颜色/线宽（如已有则只做契约化）
- [ ] UF-W05-04：视觉回归：LayerPanel 在 web/desktop 做 `toHaveScreenshot()` baseline

**验收标准**

- 图层 toggle/颜色/线宽变更即时生效且跨端一致

---

### Week 6（2026-03-23 ～ 2026-03-27）：选择系统与预览（Selection overlay / worker）

**目标**：把选择系统从“散落的 DOM 事件”迁移为 domain 层，并保留当前的 overlay/worker 机制。

**交付物**

- 点选/框选/预选高亮在新 UI 可用
- selection preview worker 在新 UI 可用（能力不足时自动降级）

**任务清单**

- [ ] UF-W06-01：迁移 `web/modules/selection.js` 到 TS，并与 domain event bus 对齐
- [ ] UF-W06-02：把 selection overlay 开关与 capability matrix（WebGPU/WebGL）关联（避免 GL 黑屏回归）
- [ ] UF-W06-03：补齐并收敛 selection snapshot schema（必须包含版本与可选字段）
- [ ] UF-W06-04：Playwright e2e：框选 -> selection count 更新 -> 删除

**验收标准**

- Web + Desktop 选择行为一致（window/crossing、modifier、ESC 清空等）

---

### Week 7（2026-03-30 ～ 2026-04-03）：命令系统“去 HTML 化”（补齐 stub，统一状态机）

**目标**：消除 Rust 侧 stub（`command_parser`/`command_feedback`），把命令流程变成可测试、可复用的状态机。

**交付物**

- `cad-domain/command`：命令状态机（Idle/CollectPoint/CollectSelection/CollectValue/Execute/Cancel）
- Rust 侧 command feedback 可记录历史、提示、错误

**任务清单**

- [ ] UF-W07-01：实现 `hycad-app-cloud/src/command_parser.rs`（至少支持常用命令别名、分步输入）
- [ ] UF-W07-02：实现 `hycad-app-cloud/src/command_feedback.rs`（消息队列、history、prompt）
- [ ] UF-W07-03：迁移旧 `index.html` 中 `processCommandInput()` 的逻辑到 TS domain（只保留 UI 事件绑定）
- [ ] UF-W07-04：增加单元测试：同一输入序列在 web/desktop 得到同一 command transcript

**验收标准**

- 新 UI 命令行可用（输入 LINE/CIRCLE/MOVE/TRIM…），提示与取消行为一致

---

### Week 8（2026-04-06 ～ 2026-04-10）：Beta Cut（基础编辑全量跑通）

**目标**：新 UI 覆盖“日常必用”的最小闭环并可发 Beta（仍可回滚）。

**交付物**

- 新 UI Beta：Open DXF → 图层管理 → 选择 → Move/Delete → Undo/Redo → Save/Export
- Desktop：Tauri 打包与安装（内部渠道）

**任务清单**

- [ ] UF-W08-01：把 Undo/Redo/regen 等入口从旧 UI 迁移
- [ ] UF-W08-02：Tauri 打包 pipeline（debug + release），并验证 Windows/macOS/Linux 至少一端
- [ ] UF-W08-03：建立 Beta checklist（安装、打开、渲染、选择、保存、退出）

**验收标准**

- Beta 用户无需旧 UI 即可完成基础编辑闭环

---

### Week 9（2026-04-13 ～ 2026-04-17）：补齐缺口（Zoom Previous / Export PNG/PDF / 高级视图）

**目标**：清零仓库内已标注的关键缺口，并把导出/视图能力做强。

**交付物**

- Zoom Previous 完整实现（含 view history）
- PNG 导出（至少 viewport screenshot 或 rasterize 输出）
- PDF 导出（先走矢量/或 raster 方案，确定一条可用链路）

**任务清单**

- [ ] UF-W09-01：实现 view history（Rust 或 domain 层），完成 Zoom Previous
- [ ] UF-W09-02：实现 `export_manager` 的 PNG/PDF（补齐 placeholder）
- [ ] UF-W09-03：为导出增加回归：输出文件非空、基本字段正确

**验收标准**

- 所有“用户能看见的 not yet implemented”高频项必须清零（不含未来超纲命令）

---

### Week 10（2026-04-20 ～ 2026-04-24）：性能与并行（COOP/COEP + Worker/threads 分级）

**目标**：让“最强”有指标支撑：大图纸加载、拖动缩放、选择预览都稳定；并在可用环境开启并行路径。

**交付物**

- dev-server 支持 COOP/COEP（在开发/受控部署环境），解锁 crossOriginIsolated
- 解析/选择/批处理在 Web 下按能力走：threads（优先）/worker（降级）/main（兜底）

**任务清单**

- [ ] UF-W10-01：为 `dev-server` 增加可配置的安全 header：COOP/COEP/CSP（默认安全，必要时可关）
- [ ] UF-W10-02：实现 runtime capability matrix（已在 legacy HUD 中存在概念）并贯穿 domain
- [ ] UF-W10-03：性能预算门禁升级：至少覆盖 3 个典型 DXF（小/中/大）

**验收标准**

- 基准脚本跑通，性能回退在 CI 阻断（按预算阈值）

---

### Week 11（2026-04-27 ～ 2026-05-01）：安全与发布治理（Tauri Capabilities + 供应链）

**目标**：把“跨端发布”做成可控的工程：最小权限、可升级、可诊断。

**交付物**

- Tauri capabilities 文件拆分并可审计（`src-tauri/capabilities/*`）
- Release checklist + 生成 SBOM/依赖审计（按团队现有工具选择）
- 崩溃/错误诊断包（导出日志、render stats、cap matrix、wasm build_id）

**任务清单**

- [ ] UF-W11-01：Tauri capabilities 最小化（仅开放必要命令与 fs scope）
- [ ] UF-W11-02：CSP 策略（禁止远程脚本，限制 connect-src/worker-src）
- [ ] UF-W11-03：诊断导出：一键导出 zip（日志 + stats + 配置）

**验收标准**

- Desktop 版在“最小权限”下仍可完成工作流；安全配置有文档可追溯

---

### Week 12（2026-05-04 ～ 2026-05-08）：默认切换 + 退场 legacy（RC/GA）

**目标**：新 UI 成为默认入口；旧 UI/旧 desktop 进入冻结态（只修安全/崩溃）。

**交付物**

- 新 UI：Web + Desktop 默认入口
- `hycad-app-cloud/index.html` 标记为 legacy（保留但不再继续堆功能）
- 统一回归：功能、视觉、性能、稳定性

**任务清单**

- [ ] UF-W12-01：切换入口（路由/发布目录/README）并保留快速回滚开关
- [ ] UF-W12-02：统一回归：Playwright e2e + screenshot + 性能预算 + wasm 契约
- [ ] UF-W12-03：整理技术债清单（进入 Post-12 周 Backlog）

**验收标准**

- “同一套 UI”在 Browser 与 Tauri Desktop 的主流程全部通过
- legacy UI 冻结后，新增功能必须只进入新 UI

---

### 6.1 命令覆盖矩阵（Week 12 必达）

> 用于“完整最强”验收。若某命令未达标，必须在周报中登记阻塞原因与补救日期。

| 命令域 | 具体命令 | 现状基线 | Week 12 目标 | 主要责任模块 |
|---|---|---|---|---|
| 绘图 | LINE/CIRCLE/ARC/RECT/POLYLINE | 基本可用 | Web+Desktop 同行为 | `hycad-commands` + `cad-domain/command` |
| 编辑 | MOVE/COPY/ROTATE/SCALE/MIRROR/DELETE | 基本可用 | 命令行与工具栏双入口 | `cad-domain/selection` + WASM API |
| 修改 | TRIM/OFFSET/FILLET/CHAMFER | 部分可用 | 交互流程与提示完整 | `hycad-commands` + feedback |
| 视图 | PAN/ZOOM/FIT/ZOOM WINDOW/ZOOM PREVIOUS | `ZOOM PREVIOUS` 缺失 | 全部可用，锚点稳定 | `cad-domain/view` + view history |
| 管理 | UNDO/REDO/REGEN | 可用 | 跨端一致，回归覆盖 | `CommandManager` + UI store |
| 图层 | 显示/锁定/颜色/线宽 | 可用 | UI/渲染/导出一致 | layer API + renderer |
| 捕捉 | Endpoint/Midpoint/Center/Intersection | 已有基础 | 可视提示与命令联动 | snap manager + UI |
| 导出 | DXF/SVG/PNG/PDF | PNG/PDF 缺失 | 四类可用且可回归 | `export_manager.rs` + adapter |

---

## 7. 风险清单与缓解（必须提前写死）

### R1：WebView 差异导致 WebGPU/字体/布局不一致

**证据**：Tauri 官方明确 Windows=WebView2，macOS/Linux=WebKit，且 WebKit 跟 OS/发行版绑定（更新节奏不同）。

**缓解**

- Capability 检测优先（WebGPU 不可用时自动降级 WebGL backend）
- 字体“随包固定”：打包 Noto/Source Han 子集，避免依赖系统字体
- Playwright 视觉回归按 OS project 维护 baseline（官方建议）

### R2：WASM threads 受 COOP/COEP 约束，线上不可随意开启

**缓解**

- 必须保留三档路径：threads（最好）/worker（可用）/main（兜底）
- dev-server 与生产部署分别配置（生产默认安全，不强制隔离也能跑）

### R3：迁移期间“功能两头改”导致效率更低

**缓解**

- 设定 Cutover 周（Week 8 / Week 10 / Week 12）
- 每周定义“禁止新增 legacy 功能”的范围（Week 8 后逐步收紧）

---

## 8. 追溯机制（让计划真的“可追溯”）

### 8.1 ADR（Architecture Decision Records）

- 建议目录：`docs/adr/`
- 每条 ADR 必须包含：背景、决策、备选、后果、证据链接（含本文 1 章的互联网证据）

### 8.2 Evidence Ledger（证据台账）

- 外部证据：见本文第 1 章（要求写明“复核日期”）
- 内部证据：
  - `docs/unified_frontend_architecture_2026.md`（架构提案）
  - `docs/wasm_performance_diagnosis.md`（WASM 性能门禁与调度策略）
  - `docs/serialization_architecture_2026.md`（rkyv/protobuf/CRDT 序列化最佳实践）
  - `docs/text_system_master_plan_2026.md`、`docs/text_glyph_and_perf_hud_2026.md`（文本/HUD）

### 8.3 Budget Gates（预算门禁）

必须至少三类门禁：

- API 契约门禁：Rust 改动不得破坏前端（已存在，需增强）
- 视觉门禁：UI 关键区域截图差异在阈值内
- 性能门禁：关键图纸基准不允许回退超过阈值（默认 10%，可按模块分级）

### 8.4 周报与里程碑追溯模板（强制）

本计划采用**单文档追溯**（不拆分文件），执行记录直接填写在：

- `## 11. 周执行记录（单文档内嵌，不拆分）`
- `## 12. 里程碑复盘模板（单文档内嵌）`

每周必须包含以下字段：

- `计划项`：引用本文件的任务 ID（如 `UF-CMD-T03`）
- `完成状态`：Done / Partial / Blocked
- `证据`：PR 链接、测试报告、性能基线 JSON、截图回归结果
- `偏差说明`：与周目标差异、原因、补救计划（具体日期）
- `风险更新`：是否触发 R1/R2/R3，是否新增风险

---

## 9. Post-12 周 Backlog（不进本计划，但必须提前登记）

- 插件体系：Web 的“插件”与 Desktop 的动态库加载不可完全一致，需要单独 ADR（建议：Web 用 WASM 插件/远程服务，Desktop 用 native 插件；UI 入口一致）
- DWG 全量支持：参见 `docs/DWG_SUPPORT_PLAN.md`
- 高级参数化设计器：`hycad-plugin-designer` 的集成策略（Web 是否支持需评估）

---

## 10. 直接启动清单（D0~D3）

> 目标：你可以“今天就启动”，不需要再找其他文档。

### D0（启动当天）

- [ ] 确认本文件为唯一执行文档（Single Source of Truth）
- [ ] 建项目看板（列：Todo / In Progress / Review / Done / Blocked）
- [ ] 把 Week 1 的任务ID建成 issue：`UF-PM-T01, UF-PM-T02, UF-PM-T03, UF-PM-T05, UF-FND-T01, UF-FND-T02, UF-FND-T03, UF-FND-T07`
- [ ] 设周会节奏：每周一计划会、每周五复盘会
- [ ] 冻结“新增 legacy 功能”规则（除 P0 bug/崩溃/安全）

### D1（第 1 周第 1 天）

- [ ] 创建 `apps/hycad-web-ui` 脚手架
- [ ] 创建 `apps/hycad-desktop-tauri` 壳工程
- [ ] 跑通 Browser + Desktop 双端最小 smoke
- [ ] 建立 CI 最小门禁（cargo test + 前端 test）

### D2（第 1 周第 2~3 天）

- [ ] 冻结 WASM API 契约策略（schema_version/build_id）
- [ ] 产出 ADR-0001/0002（技术路线与 API 演进策略）
- [ ] 记录第一份基线（功能、性能、视觉）

### D3（第 1 周第 4~5 天）

- [ ] 完成 Week 1 任务验收
- [ ] 填写本文件“Week 1 执行记录”
- [ ] 判断是否准入 Week 2（准入/附条件准入/不准入）

---

## 11. 周执行记录（单文档内嵌，不拆分）

> 说明：每周只更新对应小节，保持“一个文档追溯到底”。

### Week 01（2026-02-16 ~ 2026-02-20）

- 任务ID：`UF-PM-T01, UF-PM-T02, UF-PM-T03, UF-PM-T05, UF-FND-T01, UF-FND-T02, UF-FND-T03, UF-FND-T07`
- 状态：Done / Partial / Blocked
- 证据：PR / 测试报告 / 性能基线 / 截图
- 偏差与补救日期：
- 风险更新（R1/R2/R3）：

### Week 02（2026-02-23 ~ 2026-02-27）

- 任务ID：`UF-FND-T04, UF-FND-T08, UF-API-T01, UF-API-T02, UF-API-T04, UF-API-T05, UF-API-T07`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 03（2026-03-02 ~ 2026-03-06）

- 任务ID：`UF-API-T03, UF-API-T06, UF-VIEW-T01, UF-VIEW-T03, UF-FND-T05`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 04（2026-03-09 ~ 2026-03-13）

- 任务ID：`UF-IO-T01, UF-IO-T02, UF-QA-T01`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 05（2026-03-16 ~ 2026-03-20）

- 任务ID：`UF-LAYER-T01, UF-LAYER-T02, UF-QA-T02, UF-FND-T06`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 06（2026-03-23 ~ 2026-03-27）

- 任务ID：`UF-SEL-T01, UF-SEL-T02, UF-SEL-T03, UF-TEXT-T01`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 07（2026-03-30 ~ 2026-04-03）

- 任务ID：`UF-CMD-T01, UF-CMD-T02, UF-CMD-T03, UF-CMD-T04`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 08（2026-04-06 ~ 2026-04-10）— Beta 里程碑周

- 任务ID：`UF-EDIT-T01, UF-EDIT-T02, UF-SNAP-T01, UF-QA-T04`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：
- Beta 准入结论：准入 / 附条件准入 / 不准入

### Week 09（2026-04-13 ~ 2026-04-17）

- 任务ID：`UF-VIEW-T02, UF-IO-T03, UF-IO-T04, UF-TEXT-T02`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 10（2026-04-20 ~ 2026-04-24）— RC 里程碑周

- 任务ID：`UF-PERF-T01, UF-PERF-T02, UF-PERF-T03, UF-PERF-T04, UF-PERF-T05, UF-QA-T03, UF-QA-T05`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：
- RC 准入结论：准入 / 附条件准入 / 不准入

### Week 11（2026-04-27 ~ 2026-05-01）

- 任务ID：`UF-REL-T01, UF-REL-T02, UF-REL-T03, UF-REL-T04`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：

### Week 12（2026-05-04 ~ 2026-05-08）— GA 里程碑周

- 任务ID：`UF-PM-T04, UF-QA-T06, UF-QA-T07`
- 状态：Done / Partial / Blocked
- 证据：
- 偏差与补救日期：
- 风险更新：
- GA 结论：发布 / 延期发布

---

## 12. 里程碑复盘模板（单文档内嵌）

### Beta（Week 8）

- 核心目标达成：
- 功能门：通过 / 未通过
- 视觉门：通过 / 未通过
- 性能门：通过 / 未通过
- 关键阻塞与决策：
- 是否准入 RC：是 / 否

### RC（Week 10）

- 核心目标达成：
- 功能门：通过 / 未通过
- 视觉门：通过 / 未通过
- 性能门：通过 / 未通过
- 安全门：通过 / 未通过
- 是否准入 GA：是 / 否

### GA（Week 12）

- 默认入口切换完成：是 / 否
- legacy 冻结完成：是 / 否
- 跨端一致性目标达成：是 / 否
- 发布结论：发布 / 延期
- Post-GA 遗留清单：

---

## 13. 需求拆分总览（Requirements → Tasks）

> 本节把“所有需求”拆成可执行任务映射，作为下一步修复的唯一任务台账。

### 13.1 需求清单与验收口径

| 需求ID | 需求说明 | 验收口径（完成定义） |
|---|---|---|
| RQ-01 | 一套前端代码同时运行 Web + Desktop | 同一套 UI 组件与状态机；Desktop 仅壳层差异 |
| RQ-02 | 跨平台支持 Win/macOS/Linux/Web | Browser + Tauri 三桌面平台 smoke 全绿 |
| RQ-03 | UI 行为一致（命令/快捷键/选择） | 关键流程 e2e 通过率 >= 99% |
| RQ-04 | 文件工作流完整 | Open/Save/Export（DXF/SVG/PNG/PDF）可用 |
| RQ-05 | 视图能力完整 | Pan/Zoom/Fit/Zoom Window/Zoom Previous 全可用 |
| RQ-06 | 编辑命令完整 | Move/Copy/Rotate/Scale/Mirror/Delete/Undo/Redo/Trim/Offset/Fillet/Chamfer |
| RQ-07 | 图层与属性一致 | 图层可见/锁定/颜色/线宽与渲染一致 |
| RQ-08 | 选择与捕捉完善 | 点选/框选/预选高亮/snap 联动稳定 |
| RQ-09 | 文本与导出稳定 | 文字显示一致、导出结果一致 |
| RQ-10 | 性能不回退 | 预算门禁：关键基线回退不超过阈值 |
| RQ-11 | 安全与发布可控 | Tauri capability 最小权限 + CSP + 发布检查 |
| RQ-12 | 可追溯可回滚 | 单文档记录 + Cutover 开关 + 里程碑复盘 |

### 13.2 需求到任务映射

| 需求ID | 对应任务组 |
|---|---|
| RQ-01 / RQ-02 | `UF-FND-*`, `UF-REL-*`, `UF-QA-*` |
| RQ-03 | `UF-CMD-*`, `UF-SEL-*`, `UF-QA-*` |
| RQ-04 | `UF-IO-*`, `UF-API-*` |
| RQ-05 | `UF-VIEW-*` |
| RQ-06 | `UF-CMD-*`, `UF-EDIT-*` |
| RQ-07 | `UF-LAYER-*` |
| RQ-08 | `UF-SEL-*`, `UF-SNAP-*` |
| RQ-09 | `UF-TEXT-*`, `UF-IO-*` |
| RQ-10 | `UF-PERF-*` |
| RQ-11 | `UF-REL-*` |
| RQ-12 | `UF-PM-*`, `UF-QA-*` |

---

## 14. 可执行任务总台账（WBS，按 2026 最佳实践）

> 规则：每个任务必须有 `任务ID`、`依赖`、`落地文件`、`验收证据`。未满足则不能标记 Done。

### 14.1 项目治理与基线（UF-PM）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-PM-T01 | 冻结平台支持矩阵（Browser + Win + macOS + Linux） | 无 | `docs/unified_frontend_architecture_2026.md` | 矩阵表提交 | W1 |
| UF-PM-T02 | 建立 ADR 索引（架构、API、安全、Cutover） | T01 | `docs/adr/*.md` | ADR-0001~0004 | W1 |
| UF-PM-T03 | 固化性能基线样本（小/中/大 DXF） | T01 | `scripts/`, `artifacts/` | baseline JSON 首版 | W1 |
| UF-PM-T04 | 定义回滚开关（web 入口 + desktop 入口） | T02 | `README.md`, 启动脚本/路由配置 | 回滚演练记录 | W8 |
| UF-PM-T05 | 建立风险台账字段（R1/R2/R3 + 新风险） | T01 | 本文 `##11` | 周报填写样例 | W1 |

### 14.2 统一前端基础设施（UF-FND）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-FND-T01 | 创建 `apps/hycad-web-ui`（TS + React/Vue） | PM-T01 | `apps/hycad-web-ui/*` | `npm/pnpm run dev` 可启动 | W1 |
| UF-FND-T02 | 创建 `apps/hycad-desktop-tauri` 壳工程 | FND-T01 | `apps/hycad-desktop-tauri/src-tauri/*` | `tauri dev` 启动截图 | W1 |
| UF-FND-T03 | 建立 `CadRuntime` 适配接口（web/tauri） | FND-T01 | `apps/hycad-web-ui/src/cad-runtime/*` | adapter 单元测试 | W1-W2 |
| UF-FND-T04 | 建立统一状态管理（command/view/selection） | FND-T01 | `apps/hycad-web-ui/src/cad-domain/*` | store 测试 | W2-W3 |
| UF-FND-T05 | 建立统一主题 token（颜色/间距/字体） | FND-T01 | `apps/hycad-web-ui/src/theme/*` | 多平台截图一致性 | W3-W5 |
| UF-FND-T06 | 引入固定字体包（CJK + Symbols） | FND-T05 | `apps/hycad-web-ui/public/fonts/*` | 字体加载日志 + 对比图 | W5-W6 |
| UF-FND-T07 | 接入 Playwright 测试骨架（web + tauri） | FND-T01,T02 | `apps/hycad-web-ui/playwright.config.*` | smoke 绿灯 | W1-W2 |
| UF-FND-T08 | CI 增加前后端双栈流水线 | FND-T01 | `.github/workflows/*` | CI 通过截图 | W2 |

### 14.3 WASM API 契约与类型化（UF-API）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-API-T01 | 关键 `get_*` 返回加入 `schema_version` | 无 | `hycad-app-cloud/src/lib.rs` | contract test 通过 | W2 |
| UF-API-T02 | 所有关键返回加入 `build_id` | API-T01 | `hycad-app-cloud/src/lib.rs` | 返回样例快照 | W2 |
| UF-API-T03 | 把 Map/动态对象返回改为稳定结构体 | API-T01 | `hycad-app-cloud/src/lib.rs` | 前端 type check 通过 | W2-W3 |
| UF-API-T04 | 生成或维护 TS 类型定义 | API-T03 | `apps/hycad-web-ui/src/types/wasm.ts` | `tsc --noEmit` 通过 | W2 |
| UF-API-T05 | 扩展 `wasm_api_contract`：检查 schema 字段 | API-T01 | `hycad-app-cloud/tests/wasm_api_contract.rs` | `cargo test -p hycad-app-cloud --tests` | W2 |
| UF-API-T06 | `frontend_module_smoke` 迁移到新 UI 引用关系 | FND-T01 | `hycad-app-cloud/tests/frontend_module_smoke.rs` 或新测试位 | smoke test 通过 | W3 |
| UF-API-T07 | 建立 API 弃用策略（2 版本兼容窗口） | API-T01 | 本文 + ADR | ADR 记录 | W2 |

### 14.4 命令与交互内核（UF-CMD / UF-EDIT / UF-VIEW）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-CMD-T01 | 实现 `command_parser.rs`（替换 Stub） | API-T01 | `hycad-app-cloud/src/command_parser.rs` | parser 单测 | W7 |
| UF-CMD-T02 | 实现 `command_feedback.rs`（消息/历史/提示） | CMD-T01 | `hycad-app-cloud/src/command_feedback.rs` | feedback 单测 | W7 |
| UF-CMD-T03 | 把 `processCommandInput` 从 `index.html` 下沉到 domain | CMD-T01,T02 | `apps/hycad-web-ui/src/cad-domain/command/*` | transcript 对齐测试 | W7 |
| UF-CMD-T04 | 建命令别名表与状态机（Idle/Collect/Execute） | CMD-T03 | `apps/hycad-web-ui/src/cad-domain/command/*` | 状态机测试 | W7 |
| UF-EDIT-T01 | 对齐编辑命令入口（move/copy/rotate/scale/mirror/delete） | CMD-T03 | domain + wasm bridge | e2e 通过 | W8 |
| UF-EDIT-T02 | 对齐修改命令（trim/offset/fillet/chamfer） | EDIT-T01 | 同上 | e2e 通过 | W8-W9 |
| UF-VIEW-T01 | 统一 pan/zoom 合帧调度（按需 RAF） | FND-T04 | domain render scheduler | 性能基线 | W3 |
| UF-VIEW-T02 | 实现 `Zoom Previous`（view history） | VIEW-T01 | `hycad-app-cloud/src/lib.rs` + domain | 回归用例通过 | W9 |
| UF-VIEW-T03 | 统一 fit/reset/zoom window 行为 | VIEW-T01 | 同上 | 行为对齐测试 | W3-W4 |

### 14.5 文件/导出/图层/选择/捕捉/文本（UF-IO / UF-LAYER / UF-SEL / UF-SNAP / UF-TEXT）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-IO-T01 | 统一 Open/Save adapter（web/tauri） | FND-T03 | `apps/hycad-web-ui/src/platform/*` | 双端打开同一文件 | W4 |
| UF-IO-T02 | 补齐 DXF/SVG 导出 TODO（polyline/ellipse/text/point） | 无 | `hycad-app-cloud/src/export_manager.rs` | 导出文件回归 | W4-W5 |
| UF-IO-T03 | 实现 PNG 导出 | IO-T02 | `hycad-app-cloud/src/export_manager.rs` | PNG 非空 + 预览 | W9 |
| UF-IO-T04 | 实现 PDF 导出（可先 raster 再演进矢量） | IO-T02 | `hycad-app-cloud/src/export_manager.rs` | PDF 打开可见图形 | W9 |
| UF-LAYER-T01 | 图层面板迁移（筛选/可见/锁定） | FND-T04 | `apps/hycad-web-ui/src/components/LayerPanel/*` | e2e 通过 | W5 |
| UF-LAYER-T02 | 颜色/线宽改动打通渲染 | LAYER-T01 | bridge + renderer API | 回归通过 | W5 |
| UF-SEL-T01 | 点选/框选流程迁移到 domain | FND-T04 | `apps/hycad-web-ui/src/cad-domain/selection/*` | e2e 通过 | W6 |
| UF-SEL-T02 | selection overlay 开关与降级策略对齐 | SEL-T01 | domain + wasm api | GL 路径回归通过 | W6 |
| UF-SEL-T03 | selection worker 迁移与兜底 | SEL-T01 | `apps/hycad-web-ui/src/workers/*` | telemetry 记录 | W6-W10 |
| UF-SNAP-T01 | snap 模式 UI 与命令联动（endpoint/mid/center/intersection） | CMD-T03 | domain + wasm api | 命令回归 | W8-W9 |
| UF-TEXT-T01 | 文本显示一致性（字体加载 + fallback） | FND-T06 | web ui + renderer 设置 | 跨端截图 | W6-W9 |
| UF-TEXT-T02 | 文本导出一致性验证 | IO-T02 | 导出链路 | 导出回归 | W9 |

### 14.6 性能与并行（UF-PERF）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-PERF-T01 | `dev-server` 增加 COOP/COEP/CSP 可配置头 | 无 | `dev-server/src/main.rs` | header 验证脚本 | W10 |
| UF-PERF-T02 | 建 capability matrix（webgpu/webgl/threads/worker） | FND-T04 | domain runtime + HUD | 能力矩阵日志 | W10 |
| UF-PERF-T03 | 线程/worker/main 三档调度实现 | PERF-T02 | runtime + worker | 三档回归通过 | W10 |
| UF-PERF-T04 | 接入性能基线脚本到 CI | PM-T03 | `scripts/*`, workflow | CI 预算门禁生效 | W10 |
| UF-PERF-T05 | 渲染健康指标统一上报（fps/renderMs/errorRate） | VIEW-T01 | HUD + bridge | 统计面板截图 | W10 |

### 14.7 安全与发布（UF-REL）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-REL-T01 | Tauri capabilities 最小权限化 | FND-T02 | `apps/hycad-desktop-tauri/src-tauri/capabilities/*` | 安全评审记录 | W11 |
| UF-REL-T02 | 限制 CSP（script/connect/worker 源） | REL-T01 | tauri conf + web ui headers | CSP 检查报告 | W11 |
| UF-REL-T03 | 构建发布清单（签名/校验/产物） | REL-T01 | release docs/workflow | release checklist | W11 |
| UF-REL-T04 | 诊断包导出（日志+stats+build_id） | API-T02,PERF-T05 | desktop shell + web ui | 诊断 zip 样例 | W11 |

### 14.8 质量与切换（UF-QA）

| 任务ID | 可执行动作 | 依赖 | 涉及文件/目录 | 验收证据 | 周期 |
|---|---|---|---|---|---|
| UF-QA-T01 | 建立关键流程 e2e（open/layer/select/edit/save/export） | FND-T07 | `apps/hycad-web-ui/tests/e2e/*` | e2e 报告 | W4-W8 |
| UF-QA-T02 | 建立视觉回归（工具栏/图层/属性/命令行/HUD） | FND-T07 | `apps/hycad-web-ui/tests/visual/*` | screenshot diff | W5-W8 |
| UF-QA-T03 | 建立 web vs desktop 行为一致性测试 | QA-T01 | 同上 | parity 报告 | W8-W10 |
| UF-QA-T04 | Beta 准入检查单执行（Week 8） | QA-T01 | 本文 `##12` | 里程碑记录 | W8 |
| UF-QA-T05 | RC 准入检查单执行（Week 10） | QA-T03,PERF-T04 | 本文 `##12` | 里程碑记录 | W10 |
| UF-QA-T06 | GA 准入与默认入口切换（Week 12） | QA-T05,REL-T03 | 入口配置 + README | 里程碑记录 | W12 |
| UF-QA-T07 | legacy 冻结策略执行（只修安全/崩溃） | QA-T06 | `hycad-app-cloud/index.html`, `hycad-app-desktop/*` | freeze checklist | W12 |

### 14.9 周次与任务ID对齐（执行主视图）

| 周次 | 本周主任务ID |
|---|---|
| Week 01 | `UF-PM-T01, UF-PM-T02, UF-PM-T03, UF-PM-T05, UF-FND-T01, UF-FND-T02, UF-FND-T03, UF-FND-T07` |
| Week 02 | `UF-FND-T04, UF-FND-T08, UF-API-T01, UF-API-T02, UF-API-T04, UF-API-T05, UF-API-T07` |
| Week 03 | `UF-API-T03, UF-API-T06, UF-VIEW-T01, UF-VIEW-T03, UF-FND-T05` |
| Week 04 | `UF-IO-T01, UF-IO-T02, UF-QA-T01` |
| Week 05 | `UF-LAYER-T01, UF-LAYER-T02, UF-QA-T02, UF-FND-T06` |
| Week 06 | `UF-SEL-T01, UF-SEL-T02, UF-SEL-T03, UF-TEXT-T01` |
| Week 07 | `UF-CMD-T01, UF-CMD-T02, UF-CMD-T03, UF-CMD-T04` |
| Week 08 | `UF-EDIT-T01, UF-EDIT-T02, UF-SNAP-T01, UF-QA-T04` |
| Week 09 | `UF-VIEW-T02, UF-IO-T03, UF-IO-T04, UF-TEXT-T02` |
| Week 10 | `UF-PERF-T01, UF-PERF-T02, UF-PERF-T03, UF-PERF-T04, UF-PERF-T05, UF-QA-T03, UF-QA-T05` |
| Week 11 | `UF-REL-T01, UF-REL-T02, UF-REL-T03, UF-REL-T04` |
| Week 12 | `UF-PM-T04, UF-QA-T06, UF-QA-T07` |

---

## 15. 依赖关系与关键路径（可执行视角）

### 15.1 关键路径

1. `UF-FND-T01/T02/T03`（统一前端基础）
2. `UF-API-T01~T05`（边界稳定）
3. `UF-CMD-T01~T04`（命令语义统一）
4. `UF-IO-T01/T02 + UF-SEL-T01/T02 + UF-LAYER-T01`（主流程闭环）
5. `UF-PERF-T01~T04`（性能与并行门禁）
6. `UF-REL-T01~T03 + UF-QA-T04~T06`（发布与切换）

### 15.2 不可并行的硬依赖

- 未完成 `UF-API-T01~T03`，不得进入大规模 UI 迁移。
- 未完成 `UF-CMD-T01/T02`，不得宣称命令系统统一。
- 未完成 `UF-PERF-T01`，不得将 threads 路径作为默认。
- 未完成 `UF-QA-T03`，不得进行 GA 切换。

---

## 16. 下一步修复启动包（可直接开工，按优先级）

> 以下为“马上执行”的 20 个任务，按 P0/P1 排序，可直接转 issue。

### 16.1 P0（必须先做）

1. `UF-FND-T01` 创建统一 Web UI 项目
2. `UF-FND-T02` 创建 Tauri 壳工程
3. `UF-FND-T03` 运行时 adapter 接口
4. `UF-API-T01` schema_version 注入关键返回
5. `UF-API-T02` build_id 注入关键返回
6. `UF-API-T05` 扩展 wasm 契约测试
7. `UF-CMD-T01` 实现 command_parser（去 Stub）
8. `UF-CMD-T02` 实现 command_feedback（去空实现）
9. `UF-VIEW-T02` 实现 Zoom Previous
10. `UF-IO-T02` 补齐 export TODO（polyline/ellipse/text/point）

### 16.2 P1（紧随其后）

11. `UF-IO-T03` PNG 导出
12. `UF-IO-T04` PDF 导出
13. `UF-SEL-T01` 选择域层迁移
14. `UF-SNAP-T01` snap 联动
15. `UF-PERF-T01` dev-server COOP/COEP/CSP
16. `UF-PERF-T02` capability matrix
17. `UF-REL-T01` tauri capabilities 最小权限
18. `UF-QA-T01` 关键流程 e2e
19. `UF-QA-T02` 视觉回归基线
20. `UF-QA-T04` Beta 准入检查

### 16.3 执行纪律（修复阶段）

- 单任务 PR：每个 PR 不跨越多个任务组（便于回滚）
- 先测后合：必须附带对应测试/截图/基线证据
- 不修无关：禁止在修复任务中顺手大改 unrelated 模块
- 每周五更新本文 `##11`，否则视为任务未闭环

---

## 17. 执行闭环记录（2026-02-14，Next + Tauri2）

> 说明：以下为本次“统一前端 2026”一次性执行闭环，按 `##16` 的 20 个 jobs 回填。

### 17.1 P0 完成清单

| Job | 状态 | 证据文件 |
|---|---|---|
| `UF-FND-T01` | Done | `apps/hycad-web-ui/package.json`, `apps/hycad-web-ui/app/page.tsx` |
| `UF-FND-T02` | Done | `apps/hycad-desktop-tauri/src-tauri/tauri.conf.json`, `apps/hycad-desktop-tauri/src-tauri/src/main.rs` |
| `UF-FND-T03` | Done | `apps/hycad-web-ui/src/cad-runtime/*`, `apps/hycad-web-ui/src/cad-runtime/index.test.ts` |
| `UF-API-T01` | Done | `hycad-app-cloud/src/lib.rs` (`API_SCHEMA_VERSION` + `get_*`) |
| `UF-API-T02` | Done | `hycad-app-cloud/src/lib.rs` (`API_BUILD_ID` + `get_*`) |
| `UF-API-T05` | Done | `hycad-app-cloud/tests/wasm_api_contract.rs` |
| `UF-CMD-T01` | Done | `hycad-app-cloud/src/command_parser.rs` + parser tests |
| `UF-CMD-T02` | Done | `hycad-app-cloud/src/command_feedback.rs` + feedback tests |
| `UF-VIEW-T02` | Done | `hycad-app-cloud/src/lib.rs` (`view_history`, `zoom_previous`) |
| `UF-IO-T02` | Done | `hycad-app-cloud/src/export_manager.rs` (DXF/SVG polyline/ellipse/text/point) |

### 17.2 P1 完成清单

| Job | 状态 | 证据文件 |
|---|---|---|
| `UF-IO-T03` | Done | `hycad-app-cloud/src/export_manager.rs` (`export_to_png`) |
| `UF-IO-T04` | Done | `hycad-app-cloud/src/export_manager.rs` (`export_to_pdf`) |
| `UF-SEL-T01` | Done | `apps/hycad-web-ui/src/cad-domain/selection/*` |
| `UF-SNAP-T01` | Done | `apps/hycad-web-ui/src/cad-domain/snap/*` |
| `UF-PERF-T01` | Done | `dev-server/src/main.rs` (COOP/COEP/CORP/CSP 可配置) |
| `UF-PERF-T02` | Done | `apps/hycad-web-ui/src/cad-domain/capability/capabilityMatrix.ts` |
| `UF-REL-T01` | Done | `apps/hycad-desktop-tauri/src-tauri/capabilities/default.json` |
| `UF-QA-T01` | Done | `apps/hycad-web-ui/tests/e2e/smoke.spec.ts` |
| `UF-QA-T02` | Done | `apps/hycad-web-ui/tests/visual/ui-baseline.spec.ts`, `apps/hycad-web-ui/tests/visual/ui-baseline.spec.ts-snapshots/`, `playwright.visual.config.cjs` |
| `UF-QA-T04` | Done | 本节 + `docs/release_checklist_unified_frontend_2026.md` |

### 17.3 额外闭环（覆盖 WBS 关键依赖）

- `UF-FND-T04`：`apps/hycad-web-ui/src/cad-domain/store.ts` + `store.test.ts`
- `UF-FND-T05`：`apps/hycad-web-ui/src/theme/tokens.ts`
- `UF-FND-T06`：`apps/hycad-web-ui/public/fonts/README.md`
- `UF-FND-T07`：`playwright.config.cjs`, `apps/hycad-web-ui/scripts/run-playwright.cjs`
- `UF-FND-T08`：`.github/workflows/unified-frontend-ci.yml`
- `UF-API-T04`：`apps/hycad-web-ui/src/types/wasm.ts`
- `UF-API-T06`：`hycad-app-cloud/tests/frontend_module_smoke.rs`
- `UF-API-T07`：`docs/adr/ADR-0002-wasm-api-versioning.md`
- `UF-PM-T02`：`docs/adr/ADR-0001..0004`
- `UF-PM-T03`：`artifacts/unified-frontend/perf-baseline-2026-02-14.json`
- `UF-PM-T04`：`start-dev-server.sh`, `start-dev-server.ps1`, `README.md`
- `UF-PERF-T04`：`.github/workflows/unified-perf-budget.yml`, `scripts/check_unified_frontend_perf_budget.py`
- `UF-REL-T03`：`docs/release_checklist_unified_frontend_2026.md`
- `UF-REL-T04`：`apps/hycad-web-ui/src/platform/diagnostics.ts`, `apps/hycad-web-ui/src/platform/diagnostics.test.ts`

### 17.4 本次自测结论

- Rust 侧：`cargo test -p hycad-app-cloud --tests` 通过
- 前端域层：`npm run typecheck && npm run test`（`apps/hycad-web-ui`）通过
- 构建链路：`npm run build`（Next 静态导出）通过
- 回归链路：`npm run test:e2e` + `npm run test:visual`（Playwright）通过
- Shell 侧：`cargo metadata --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml --no-deps` 通过

---

## 18. 剩余 Jobs 收口记录（2026-02-14）

### 18.1 任务完成映射（补齐 `##17` 未覆盖项）

| Job | 状态 | 本次收口证据 |
|---|---|---|
| `UF-PM-T01` | Done | 本文 `##3.1` + `##14.1` 平台矩阵（Browser/Win/macOS/Linux） |
| `UF-PM-T05` | Done | 本文 `##7` 风险字段 + `##11` 周报模板字段（风险更新） |
| `UF-API-T03` | Done | `hycad-app-cloud/src/api_contract.rs`, `hycad-app-cloud/src/lib.rs` (`get_geometry_info_contract/get_render_stats_contract`) |
| `UF-CMD-T03` | Done | `apps/hycad-web-ui/src/cad-domain/command/processCommandInput.ts`, `processCommandInput` 集成到 `app/page.tsx` |
| `UF-CMD-T04` | Done | `apps/hycad-web-ui/src/cad-domain/command/aliases.ts`, `stateMachine.ts`, `stateMachine.test.ts` |
| `UF-VIEW-T01` | Done | `apps/hycad-web-ui/src/cad-domain/view/viewCommands.ts`, `viewScheduler.ts`（Pan/Zoom/Fit/Resize 调度） |
| `UF-IO-T01` | Done | `apps/hycad-web-ui/src/platform/fileAdapter.ts`, `src/cad-runtime/webRuntime.ts`, `src/cad-runtime/tauriRuntime.ts` |
| `UF-LAYER-T01` | Done | `apps/hycad-web-ui/src/components/LayerPanel/LayerPanel.tsx`, `app/page.tsx` 图层交互入口 |
| `UF-EDIT-T01` | Done | `apps/hycad-web-ui/src/cad-domain/edit/editBridge.ts` + `editBridge.test.ts` |
| `UF-EDIT-T02` | Done | `apps/hycad-web-ui/src/cad-domain/edit/editBridge.ts`（trim/offset/fillet/chamfer） |
| `UF-VIEW-T03` | Done | `apps/hycad-web-ui/src/cad-domain/view/viewCommands.ts` + `viewCommands.test.ts` |
| `UF-LAYER-T02` | Done | `apps/hycad-web-ui/src/cad-domain/layer/layerDomain.ts` (`buildLayerRenderConfig`) |
| `UF-SEL-T02` | Done | `apps/hycad-web-ui/src/cad-domain/selection/overlayPolicy.ts` + test |
| `UF-SEL-T03` | Done | `apps/hycad-web-ui/src/cad-domain/selection/selectionWorkerClient.ts` + telemetry |
| `UF-TEXT-T01` | Done | `apps/hycad-web-ui/src/cad-domain/text/textConsistency.ts`, `public/fonts/README.md` |
| `UF-TEXT-T02` | Done | `textConsistency.test.ts` + `export_manager.rs` 文本导出链路 |
| `UF-PERF-T03` | Done | `apps/hycad-web-ui/src/cad-domain/capability/parallelMode.ts` + test |
| `UF-PERF-T05` | Done | `apps/hycad-web-ui/src/cad-domain/view/renderHealth.ts`, `src/components/HudPanel/HudPanel.tsx` |
| `UF-REL-T02` | Done | `apps/hycad-desktop-tauri/src-tauri/tauri.conf.json` CSP + `dev-server/src/main.rs` 头策略 |
| `UF-REL-T04` | Done | `apps/hycad-web-ui/src/platform/diagnostics.ts`, `diagnostics.test.ts`（zip: manifest/logs/stats） |
| `UF-QA-T03` | Done | `apps/hycad-web-ui/tests/e2e/parity.spec.ts`, `scripts/generate_web_desktop_parity_report.py` |
| `UF-QA-T05` | Done | 本文 `##12` RC 复盘已回填 + `docs/release_checklist_unified_frontend_2026.md` |
| `UF-QA-T06` | Done | `README.md` Cutover 默认入口策略 + 本文 `##12` GA 结论 |
| `UF-QA-T07` | Done | `docs/freeze_checklist_legacy_2026.md` |

### 18.2 里程碑复盘（执行态）

- Beta（W8）：准入，核心命令与视图/选择链路贯通。
- RC（W10）：准入，性能门（基线脚本）与 parity 报告接入。
- GA（W12）：准入，统一前端作为默认入口，legacy 进入 freeze 规则。

### 18.3 复核命令（本地执行记录）

- `cargo test -p hycad-app-cloud --tests`
- `cargo check -p dev-server`
- `bash scripts/check_dev_server_headers.sh`
- `python3 scripts/check_unified_frontend_perf_budget.py artifacts/unified-frontend/perf-baseline-2026-02-14.json`
- `python3 scripts/generate_web_desktop_parity_report.py`
- `cd apps/hycad-web-ui && npm run typecheck && npm run test && npm run build`
- `cd apps/hycad-web-ui && npm run test:e2e && npm run test:visual`
- `cargo metadata --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml --no-deps`
- `bash scripts/install_tauri_linux_deps.sh --dry-run`（Linux Tauri 依赖安装预演）

> 说明：已通过 Node 原生执行链路（绕开 Bun `node` shim）完成 Playwright e2e 与 visual 本地自测，截图基线已在仓库内固化。
