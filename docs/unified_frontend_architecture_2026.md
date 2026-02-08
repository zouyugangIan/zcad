# 统一前端架构升级方案 2026

> **目标**：最大化代码复用，使用 WebAssembly 构建统一的桌面和 Web 前端，超越所有现有 CAD 软件的功能和性能

**创建日期**: 2026-02-08  
**状态**: 提案  
**优先级**: P0（关键架构升级）

---

## 📋 目录

1. [问题陈述](#问题陈述)
2. [现状分析](#现状分析)
3. [2026 最佳实践方案](#2026-最佳实践方案)
4. [技术实现路线图](#技术实现路线图)
5. [功能需求规范](#功能需求规范)
6. [按钮功能完整设计](#按钮功能完整设计)
7. [性能目标](#性能目标)

---

## 问题陈述

### 当前架构的核心问题

#### 问题 1：前端代码无法复用

| 维度 | 云端应用 (hycad-app-cloud) | 桌面应用 (hycad-app-desktop) |
|------|---------------------------|------------------------------|
| UI 框架 | 纯 JavaScript/HTML（5000+ 行） | egui (Rust native) |
| 渲染 | WASM + WebGPU | Native WGPU |
| 交互逻辑 | JavaScript 事件处理 | Rust winit 事件处理 |
| 维护成本 | 高（需要精通 JS + Rust） | 高（完全独立实现） |

**根本原因**：选择了两种完全不同的 UI 技术栈，导致：
- ❌ 新功能需要实现两遍
- ❌ Bug 可能只在一个平台修复
- ❌ UI 行为不一致
- ❌ 开发效率低下

#### 问题 2：按钮功能不完善

云端 `index.html` 存在以下问题：
- 所有代码集中在单一 HTML 文件（190KB+）
- 缺乏模块化和类型安全
- 命令系统不完整，缺少专业 CAD 功能
- 没有完善的状态机管理命令流程

---

## 现状分析

### 当前代码复用情况

```
┌──────────────────────────────────────────────────────────┐
│                    共享核心层 (Rust)                      │
│  ┌─────────────────┐  ┌─────────────────┐                │
│  │  hycad-core     │  │  hycad-parser   │                │
│  │  (渲染引擎)      │  │  (DXF解析)      │                │
│  └─────────────────┘  └─────────────────┘                │
│  ┌─────────────────┐  ┌─────────────────┐                │
│  │  hycad-commands │  │  hycad-core-types│               │
│  │  (命令系统)      │  │  (类型定义)      │               │
│  └─────────────────┘  └─────────────────┘                │
└──────────────────────────────────────────────────────────┘
                           │
        ┌──────────────────┼──────────────────┐
        ▼                  ▼                  ▼
┌───────────────┐  ┌───────────────┐  ┌───────────────┐
│ hycad-ui-egui │  │ hycad-app-    │  │ hycad-app-    │
│ (共享但未     │  │ cloud         │  │ desktop       │
│  充分利用)    │  │ (JS/HTML UI)  │  │ (egui UI)     │
└───────────────┘  └───────────────┘  └───────────────┘
      ⚠️                  ❌                  ✓
   部分复用            完全独立            原生 egui
```

### 为什么使用 egui 导致了代码分离？

**egui 的限制**：
1. egui 是即时模式 UI（Immediate Mode UI），不支持 HTML/CSS 样式
2. 在 Web 上，egui 通过 Canvas 渲染，无法利用 Web 原生组件
3. 云端选择了 HTML/JS 来实现更现代的 Web UI，但放弃了与桌面版的代码共享

**实际可行的复用方案**：

| 方案 | 云端 | 桌面 | 复用率 | 2026 推荐度 |
|------|------|------|--------|-------------|
| ① 纯 egui | egui-WASM | egui-Native | 95% | ⭐⭐ |
| ② 纯 Web | Tauri + Web UI | Tauri + Web UI | 100% | ⭐⭐⭐⭐⭐ |
| ③ 混合模式 | WASM Core + Web UI | WASM + egui | 40% | ⭐ |
| ④ Flutter | Flutter Web | Flutter Desktop | 95% | ⭐⭐⭐ |
| ⑤ Leptos/Dioxus | Rust WASM | Rust Native | 90% | ⭐⭐⭐⭐ |

---

## 2026 最佳实践方案

### 推荐方案：Tauri 2.0 + 统一 Web 前端

```
┌──────────────────────────────────────────────────────────────┐
│                    统一前端 (TypeScript + React/Vue)          │
│  ┌─────────────────────────────────────────────────────────┐ │
│  │  现代 UI 组件库（Radix UI / Shadcn）                     │ │
│  │  • 工具栏  • 图层面板  • 属性面板  • 命令行              │ │
│  └─────────────────────────────────────────────────────────┘ │
│                              │                               │
│  ┌─────────────────────────────────────────────────────────┐ │
│  │  统一 CAD 前端逻辑层 (TypeScript)                        │ │
│  │  • 命令状态机  • 视图控制器  • 选择管理器                │ │
│  └─────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────────┐
│                    WASM 核心层 (Rust → WASM)                  │
│  ┌─────────────────┐  ┌─────────────────┐  ┌──────────────┐  │
│  │  hycad-core     │  │  hycad-commands │  │  hycad-parser│  │
│  │  (渲染引擎)      │  │  (命令执行)     │  │  (文件解析)  │  │
│  └─────────────────┘  └─────────────────┘  └──────────────┘  │
└──────────────────────────────────────────────────────────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        ▼                     ▼                     ▼
┌───────────────┐     ┌───────────────┐     ┌───────────────┐
│   浏览器       │     │ Tauri Desktop │     │ Tauri Mobile  │
│   (Chrome)    │     │ (Windows/Mac/ │     │ (iOS/Android) │
│               │     │  Linux)       │     │               │
└───────────────┘     └───────────────┘     └───────────────┘
     WebGPU              Vulkan/DX12            Metal/Vulkan
```

### 方案优势

| 特性 | 描述 |
|------|------|
| **100% 前端代码复用** | 同一套 React/Vue 代码运行在所有平台 |
| **原生性能** | Rust WASM 核心，WebGPU/Vulkan 渲染 |
| **现代 UI** | 支持动画、主题、响应式设计 |
| **易于维护** | TypeScript 类型安全，组件化开发 |
| **生态丰富** | 可使用任何 npm 库 |
| **Tauri 2.0** | 2026 最成熟的跨平台方案 |

### 备选方案：Dioxus（纯 Rust）

如果团队偏好纯 Rust 开发：

```rust
// Dioxus 组件示例 - 一套代码多端运行
#[component]
fn CadToolbar(cx: Scope) -> Element {
    let draw_mode = use_state(cx, || DrawMode::Line);
    
    render! {
        div { class: "toolbar",
            button { 
                onclick: move |_| draw_mode.set(DrawMode::Line),
                "📏 Line"
            }
            button { 
                onclick: move |_| draw_mode.set(DrawMode::Circle),
                "⭕ Circle"
            }
        }
    }
}
```

**Dioxus 优势**：
- 纯 Rust，无需 TypeScript
- 类 React 语法，易于上手
- 支持 Web、Desktop、Mobile

---

## 技术实现路线图

### Phase 1：前端统一化（4 周）

```mermaid
gantt
    title Phase 1: 前端统一化
    dateFormat  YYYY-MM-DD
    section 基础设施
    创建 hycad-web-ui 项目      :a1, 2026-02-10, 3d
    配置 Vite + React + TypeScript :a2, after a1, 2d
    集成 Tauri 2.0              :a3, after a2, 3d
    section WASM 绑定
    标准化 WASM API 接口        :b1, 2026-02-10, 5d
    创建 TypeScript 类型定义    :b2, after b1, 3d
    section UI 迁移
    提取 index.html 为 React 组件 :c1, after a3, 7d
    统一主题系统                :c2, after c1, 3d
```

**关键任务**：

1. **创建统一前端项目**
   ```bash
   npx create-vite hycad-web-ui --template react-ts
   cd hycad-web-ui
   npm install @radix-ui/react-* @tauri-apps/api
   ```

2. **标准化 WASM API**
   ```typescript
   // hycad-wasm-bridge/src/types.ts
   export interface CadApp {
     // 核心操作
     loadFile(data: Uint8Array): Promise<void>;
     executeCommand(cmd: string, params?: CommandParams): CommandResult;
     
     // 视图控制
     zoom(factor: number, centerX: number, centerY: number): void;
     pan(dx: number, dy: number): void;
     fitView(): void;
     
     // 选择
     selectAtPoint(x: number, y: number, modifier: SelectionModifier): SelectionResult;
     boxSelect(rect: BoundingRect, mode: 'window' | 'crossing'): SelectionResult;
     
     // 图层
     getLayerList(): Layer[];
     setLayerVisible(name: string, visible: boolean): void;
     setLayerLocked(name: string, locked: boolean): void;
   }
   ```

3. **迁移 UI 组件**
   - 将 `index.html` 中的 5000+ 行代码重构为 React 组件
   - 创建可复用的 CAD UI 库

### Phase 2：命令系统重构（3 周）

**目标**：创建类型安全、功能完善的命令系统

```typescript
// 命令状态机
enum CommandState {
  Idle,
  WaitingForPoint,
  WaitingForSelection,
  WaitingForValue,
  Executing,
}

interface CommandContext {
  state: CommandState;
  collectedPoints: Point[];
  selectedEntities: EntityId[];
  prompt: string;
  options: string[];
}

class CommandStateMachine {
  private state: CommandState = CommandState.Idle;
  private currentCommand: CadCommand | null = null;
  
  async execute(cmdName: string): Promise<void> {
    const cmd = this.registry.get(cmdName);
    if (!cmd) throw new Error(`Unknown command: ${cmdName}`);
    
    this.currentCommand = cmd;
    this.state = CommandState.WaitingForPoint;
    
    // 命令流程由命令定义驱动
    await cmd.run(this.context);
  }
}
```

### Phase 3：功能增强（6 周）

详见下方 [按钮功能完整设计](#按钮功能完整设计)

---

## 功能需求规范

### 核心原则

1. **超越 AutoCAD**：不仅仅是复制功能，要创新
2. **AI 优先**：每个功能考虑 AI 增强可能
3. **协作原生**：从设计开始就考虑多人协作
4. **性能至上**：60 FPS 是最低要求

### 功能分类

| 类别 | 功能数量 | 优先级 |
|------|----------|--------|
| 绘图命令 | 25+ | P0 |
| 修改命令 | 20+ | P0 |
| 标注命令 | 15+ | P1 |
| 视图命令 | 10+ | P0 |
| 选择命令 | 8+ | P0 |
| 文件命令 | 10+ | P0 |
| 图层命令 | 8+ | P1 |
| 块命令 | 10+ | P1 |
| AI 增强 | 15+ | P2 |

---

## 按钮功能完整设计

### 1. 绘图命令 (Draw)

#### 1.1 基础绘图

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| LINE | L | 绘制直线（支持连续绘制） | ✅ 已实现 |
| XLINE | XL | 构造线（无限长线） | 🔴 待实现 |
| MLINE | ML | 多线（并行线组） | 🔴 待实现 |
| PLINE | PL | 多段线（支持弧段） | ⚠️ 部分实现 |
| SPLINE | SPL | 样条曲线（NURBS） | 🔴 待实现 |
| CIRCLE | C | 圆（多种定义方式） | ✅ 已实现 |
| ARC | A | 圆弧（多种定义方式） | ⚠️ 部分实现 |
| ELLIPSE | EL | 椭圆和椭圆弧 | 🔴 待实现 |
| RECTANG | REC | 矩形（支持圆角/倒角） | ⚠️ 部分实现 |
| POLYGON | POL | 正多边形 | 🔴 待实现 |
| POINT | PO | 点 | ✅ 已实现 |
| HATCH | H | 图案填充（支持渐变） | 🔴 待实现 |
| BOUNDARY | BO | 边界创建 | 🔴 待实现 |
| REGION | REG | 面域创建 | 🔴 待实现 |
| DONUT | DO | 圆环 | 🔴 待实现 |
| REVCLOUD | REVCLOUD | 修订云线 | 🔴 待实现 |

**LINE 命令规范**：

```typescript
interface LineCommand extends CadCommand {
  name: 'LINE';
  alias: ['L'];
  
  // 工作流程
  workflow: [
    { 
      type: 'prompt',
      message: 'Specify first point:',
      input: 'point',
      options: ['Undo']
    },
    {
      type: 'loop',
      message: 'Specify next point or [Undo]:',
      input: 'point',
      options: ['Undo', 'Close'],
      minIterations: 1,
      exitCondition: 'Enter | Escape | Close'
    }
  ];
  
  // 实现
  execute(context: CommandContext): void {
    const points = context.collectedPoints;
    for (let i = 1; i < points.length; i++) {
      this.createLine(points[i-1], points[i], context.currentLayer);
    }
  }
}
```

#### 1.2 高级绘图（超越 AutoCAD）

| 命令 | 描述 | 创新点 |
|------|------|--------|
| SMARTLINE | 智能线段 | AI 识别并捕捉相邻几何 |
| AUTOSHAPE | 自动形状 | 手绘识别转换为精确几何 |
| PARAMETRIC | 参数化绘图 | 约束驱动设计 |
| PATTERN | 图案阵列 | 智能重复模式 |
| FLOWLINE | 流程线 | 自动布线避障 |

### 2. 修改命令 (Modify)

#### 2.1 基础修改

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| ERASE | E | 删除对象 | ✅ 已实现 |
| COPY | CO | 复制对象 | ⚠️ 部分实现 |
| MOVE | M | 移动对象 | ⚠️ 部分实现 |
| MIRROR | MI | 镜像对象 | 🔴 待实现 |
| ROTATE | RO | 旋转对象 | 🔴 待实现 |
| SCALE | SC | 缩放对象 | 🔴 待实现 |
| STRETCH | S | 拉伸对象 | 🔴 待实现 |
| OFFSET | O | 偏移对象 | 🔴 待实现 |
| ARRAY | AR | 阵列（矩形/极坐标/路径） | 🔴 待实现 |
| TRIM | TR | 修剪 | ⚠️ 部分实现 |
| EXTEND | EX | 延伸 | 🔴 待实现 |
| FILLET | F | 圆角 | 🔴 待实现 |
| CHAMFER | CHA | 倒角 | 🔴 待实现 |
| BREAK | BR | 打断 | 🔴 待实现 |
| JOIN | J | 合并 | 🔴 待实现 |
| EXPLODE | X | 分解 | 🔴 待实现 |
| ALIGN | AL | 对齐 | 🔴 待实现 |
| LENGTHEN | LEN | 拉长 | 🔴 待实现 |

**TRIM 命令规范（完善版）**：

```typescript
interface TrimCommand extends CadCommand {
  name: 'TRIM';
  alias: ['TR'];
  
  workflow: [
    {
      type: 'prompt',
      message: 'Select cutting edges [Fence/Crossing/Project/Edge/Undo]:',
      input: 'selection',
      options: ['Fence', 'Crossing', 'Project', 'Edge', 'Undo', 'All'],
      default: 'All' // 2026版本：默认选择所有对象作为边界
    },
    {
      type: 'loop',
      message: 'Select object to trim or shift-select to extend [Fence/Crossing/Project/Edge/eRase/Undo]:',
      input: 'pick',
      options: ['Fence', 'Crossing', 'Project', 'Edge', 'eRase', 'Undo'],
      inputModes: {
        normal: 'trim',
        shift: 'extend' // 按住 Shift 切换为延伸
      }
    }
  ];
  
  // 高级特性
  features: {
    shiftExtend: true,      // Shift 切换延伸
    fenceSelection: true,   // 栏选模式
    crossingSelection: true, // 交叉选择
    projectMode: ['None', 'UCS', 'View'],
    edgeMode: ['NoExtend', 'Extend'],
    instantPreview: true,   // 实时预览修剪结果
    multiUndo: true         // 支持多步撤销
  };
}
```

#### 2.2 高级修改（超越 AutoCAD）

| 命令 | 描述 | 创新点 |
|------|------|--------|
| SMARTTRIM | 智能修剪 | 自动识别最佳修剪点 |
| AUTOCLEAN | 自动清理 | AI 清理重复线/小碎片 |
| PARAMETRIC_EDIT | 参数化编辑 | 约束保持下编辑 |
| BLEND | 平滑连接 | 任意曲线间平滑过渡 |
| HEALGEOMETRY | 几何修复 | 自动修复断开/重叠 |

### 3. 选择命令 (Selection)

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| 点选 | Click | 单击选择 | ✅ 已实现 |
| 窗口选择 | W | 左→右矩形（完全包含） | ✅ 已实现 |
| 交叉选择 | C | 右→左矩形（相交即选） | ✅ 已实现 |
| 套索选择 | L | 自由画区域选择 | 🔴 待实现 |
| 栏选 | F | 画线穿过选择 | 🔴 待实现 |
| 全选 | Ctrl+A | 选择所有 | ⚠️ 部分实现 |
| 反选 | | 反向选择 | 🔴 待实现 |
| 上次选择 | P | 上次选择集 | 🔴 待实现 |
| 按类型选择 | | 按类型筛选 | 🔴 待实现 |
| 按图层选择 | | 按图层筛选 | 🔴 待实现 |
| 快速选择 | QSELECT | 高级筛选对话框 | 🔴 待实现 |

**选择增强**：

```typescript
interface SelectionModifiers {
  add: 'Shift';       // 添加到选择
  remove: 'Ctrl';     // 从选择中移除
  cycle: 'Space';     // 循环重叠对象
}

interface SmartSelection {
  // AI 增强选择
  similar: (entity: Entity) => Entity[];  // 选择相似对象
  connected: (entity: Entity) => Entity[]; // 选择连接对象
  parallel: (entity: Entity) => Entity[];  // 选择平行线
  concentric: (entity: Entity) => Entity[]; // 选择同心圆
}
```

### 4. 视图命令 (View)

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| ZOOM | Z | 缩放视图 | ✅ 已实现 |
| PAN | P | 平移视图 | ✅ 已实现 |
| ZOOMEXTENTS | Z+E | 缩放至范围 | ✅ 已实现 |
| ZOOMWINDOW | Z+W | 窗口缩放 | 🔴 待实现 |
| ZOOMPREVIOUS | Z+P | 上一视图 | 🔴 待实现 |
| ZOOMALL | Z+A | 缩放全部 | 🔴 待实现 |
| ZOOMOBJECT | Z+O | 缩放到选择 | 🔴 待实现 |
| REGEN | RE | 重生成视图 | ✅ 已实现 |
| REDRAW | R | 重绘视图 | ✅ 已实现 |
| VIEWPORTS | | 视口管理 | 🔴 待实现 |
| NAMEDVIEWS | | 命名视图 | 🔴 待实现 |

**视图增强**：

```typescript
interface ViewportFeatures {
  // 多视口支持
  splitHorizontal(): void;
  splitVertical(): void;
  splitQuad(): void;
  
  // 视图历史
  viewHistory: View[];
  goBack(): void;
  goForward(): void;
  
  // 书签
  saveView(name: string): void;
  loadView(name: string): void;
  
  // 实时协作
  followUser(userId: string): void;
  shareViewport(): string; // 返回可分享的视图链接
}
```

### 5. 标注命令 (Annotation)

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| DIMLINEAR | DLI | 线性标注 | 🔴 待实现 |
| DIMALIGNED | DAL | 对齐标注 | 🔴 待实现 |
| DIMANGULAR | DAN | 角度标注 | 🔴 待实现 |
| DIMRADIUS | DRA | 半径标注 | 🔴 待实现 |
| DIMDIAMETER | DDI | 直径标注 | 🔴 待实现 |
| DIMARC | DAR | 弧长标注 | 🔴 待实现 |
| DIMORDINATE | DOR | 坐标标注 | 🔴 待实现 |
| DIMCONTINUE | DCO | 连续标注 | 🔴 待实现 |
| DIMBASELINE | DBA | 基线标注 | 🔴 待实现 |
| QDIM | QDIM | 快速标注 | 🔴 待实现 |
| LEADER | LE | 引线 | 🔴 待实现 |
| MLEADER | MLE | 多重引线 | 🔴 待实现 |
| TEXT | T | 单行文字 | 🔴 待实现 |
| MTEXT | MT | 多行文字 | 🔴 待实现 |
| TABLE | TB | 表格 | 🔴 待实现 |

**智能标注增强**：

```typescript
interface SmartDimension {
  // AI 自动标注
  autoDimension(entities: Entity[]): Dimension[];
  
  // 智能放置
  autoPlace(dim: Dimension): Position;
  
  // 关联更新
  associative: true; // 几何变化时自动更新
  
  // 公差与注释
  addTolerance(dim: Dimension, tolerance: Tolerance): void;
  addNote(dim: Dimension, note: string): void;
}
```

### 6. 图层命令 (Layer)

| 命令 | 描述 | 状态 |
|------|------|------|
| 新建图层 | 创建新图层 | ✅ 已实现 |
| 删除图层 | 删除图层 | ✅ 已实现 |
| 重命名图层 | 重命名 | ✅ 已实现 |
| 设置当前层 | 设为当前 | ✅ 已实现 |
| 显示/隐藏 | 切换可见性 | ✅ 已实现 |
| 锁定/解锁 | 切换锁定 | ✅ 已实现 |
| 冻结/解冻 | 切换冻结 | 🔴 待实现 |
| 打印控制 | 控制打印 | 🔴 待实现 |
| 图层状态 | 保存/恢复 | 🔴 待实现 |
| 图层过滤 | 按名称/颜色过滤 | 🔴 待实现 |
| 图层匹配 | 匹配对象图层 | 🔴 待实现 |
| 图层隔离 | 只显示选中图层 | 🔴 待实现 |

### 7. 块命令 (Block)

| 命令 | 描述 | 状态 |
|------|------|------|
| BLOCK | 创建块定义 | 🔴 待实现 |
| INSERT | 插入块 | 🔴 待实现 |
| BEDIT | 块编辑器 | 🔴 待实现 |
| REFEDIT | 参照编辑 | 🔴 待实现 |
| EXPLODE | 分解块 | 🔴 待实现 |
| WBLOCK | 写块到文件 | 🔴 待实现 |
| XREF | 外部参照 | 🔴 待实现 |
| XATTACH | 附着外部参照 | 🔴 待实现 |
| XBIND | 绑定外部参照 | 🔴 待实现 |
| ATTEDIT | 编辑属性 | 🔴 待实现 |

### 8. 捕捉命令 (Snap)

| 捕捉类型 | 快捷重写 | 描述 | 状态 |
|----------|----------|------|------|
| Endpoint | END | 端点 | ✅ 已实现 |
| Midpoint | MID | 中点 | ✅ 已实现 |
| Center | CEN | 圆心 | ✅ 已实现 |
| Node | NOD | 节点 | 🔴 待实现 |
| Quadrant | QUA | 象限点 | 🔴 待实现 |
| Intersection | INT | 交点 | ✅ 已实现 |
| Extension | EXT | 延伸点 | 🔴 待实现 |
| Insertion | INS | 插入点 | 🔴 待实现 |
| Perpendicular | PER | 垂足 | ✅ 已实现 |
| Tangent | TAN | 切点 | 🔴 待实现 |
| Nearest | NEA | 最近点 | ✅ 已实现 |
| Parallel | PAR | 平行点 | 🔴 待实现 |

### 9. 文件命令 (File)

| 命令 | 快捷键 | 描述 | 状态 |
|------|--------|------|------|
| NEW | Ctrl+N | 新建文件 | ✅ 已实现 |
| OPEN | Ctrl+O | 打开文件 | ✅ 已实现 |
| SAVE | Ctrl+S | 保存 | ✅ 已实现 |
| SAVEAS | Ctrl+Shift+S | 另存为 | ✅ 已实现 |
| EXPORT | | 导出多种格式 | ✅ 已实现 |
| IMPORT | | 导入多种格式 | ⚠️ 部分实现 |
| PRINT | Ctrl+P | 打印/绘图 | 🔴 待实现 |
| PUBLISH | | 发布 PDF/DWF | 🔴 待实现 |
| RECOVER | | 恢复损坏文件 | 🔴 待实现 |
| PURGE | PU | 清理未使用资源 | 🔴 待实现 |
| AUDIT | | 审核文件 | 🔴 待实现 |

### 10. AI 增强命令（2026 创新）

| 命令 | 描述 | 优先级 |
|------|------|--------|
| AI.RECOGNIZE | 识别手绘转精确几何 | P1 |
| AI.COMPLETE | 智能补全图形 | P1 |
| AI.CLEANUP | 自动清理脏图 | P0 |
| AI.DIMENSION | 智能标注 | P1 |
| AI.MATCH | 匹配相似图块 | P2 |
| AI.SUGGEST | 设计建议 | P2 |
| AI.CONVERT | 格式智能转换 | P2 |
| AI.SEARCH | 语义搜索实体 | P2 |
| AI.GENERATE | 生成式设计 | P3 |
| AI.COMPLIANCE | 规范检查 | P3 |

**AI 命令示例**：

```typescript
// AI 智能清理
interface AICleanupCommand {
  name: 'AI.CLEANUP';
  
  workflow: [
    {
      type: 'analyze',
      message: 'Analyzing geometry for issues...',
      detectIssues: [
        'duplicate_lines',      // 重复线段
        'overlapping_lines',    // 重叠线段
        'tiny_fragments',       // 微小碎片
        'near_miss_joints',     // 接近但未连接的端点
        'redundant_points',     // 多余的点
      ]
    },
    {
      type: 'confirm',
      message: 'Found {count} issues. Fix all? [Yes/No/Review]:',
      options: ['Yes', 'No', 'Review']
    },
    {
      type: 'execute',
      action: 'cleanup'
    }
  ];
}
```

---

## 性能目标

| 指标 | 目标值 | 当前值 | 差距 |
|------|--------|--------|------|
| 首次加载 | < 1s | ~3s | 需优化 |
| 10 万实体渲染 | 60 FPS | 30 FPS | 需优化 |
| 100 万实体渲染 | 30 FPS | N/A | 需实现 |
| 命令响应 | < 16ms | ~50ms | 需优化 |
| 文件加载（50MB DXF） | < 3s | ~5s | 需优化 |
| 内存占用 | < 512MB | ~800MB | 需优化 |

### 性能优化策略

1. **GPU 批处理优化**
   - 几何实例化渲染
   - 视锥剔除 + 遮挡剔除
   - LOD（细节层次）
   
2. **WASM 优化**
   - 共享内存减少数据拷贝
   - Web Worker 离线解析
   - 增量更新而非全量刷新

3. **UI 优化**
   - 虚拟滚动列表
   - 延迟加载组件
   - 防抖/节流交互

---

## 迁移计划

### 立即可执行的任务

1. **清理无用文档**
   - 删除 `hycad-app-cloud` 中过时的测试 HTML
   - 删除不再需要的功能设计文档

2. **创建新项目结构**
   ```
   hycad-web-ui/           # 统一 Web 前端（React + TypeScript）
   ├── src/
   │   ├── components/     # UI 组件
   │   │   ├── Toolbar/
   │   │   ├── LayerPanel/
   │   │   ├── PropertyPanel/
   │   │   ├── CommandLine/
   │   │   └── Canvas/
   │   ├── hooks/          # React Hooks
   │   ├── services/       # WASM 桥接
   │   ├── stores/         # 状态管理
   │   └── types/          # TypeScript 类型
   ├── tauri/              # Tauri 配置
   └── wasm-bindings/      # WASM 类型绑定
   ```

3. **标准化 WASM API**
   - 定义清晰的 TypeScript 接口
   - 移除 `serde-wasm-bindgen` 中的动态类型

### 时间表

| 周 | 任务 |
|----|------|
| 1 | 创建 hycad-web-ui 项目，配置 Tauri |
| 2 | 标准化 WASM API，生成 TypeScript 类型 |
| 3-4 | 迁移 UI 组件（工具栏、命令行、图层面板） |
| 5 | 实现命令状态机 |
| 6-7 | 实现缺失的基础命令 |
| 8-10 | 实现高级命令和 AI 功能 |
| 11-12 | 测试、优化、发布 |

---

## 附录：待删除文件清单

以下是 `hycad-app-cloud` 中可以删除的测试/调试文件：

```
hycad-app-cloud/
├── browser-check.html        # 可删除
├── debug-entities.html       # 可删除
├── debug-layers-fixed.html   # 可删除
├── debug-layers.html         # 可删除
├── debug-render.html         # 可删除
├── demo.html                 # 保留作为备份
├── index-dxf-viewer-fixed.html  # 可删除
├── index-dxf-viewer.html     # 可删除
├── index-optimized.html      # 可删除
├── test-chinese-font-fix.html   # 可删除
├── test-chinese-fonts.html   # 可删除
├── test-fix.html             # 可删除
├── test-font-loading.html    # 可删除
├── test-simple.html          # 可删除
├── test-webgpu.html          # 可删除
├── webgpu-test.html          # 可删除
└── test_chinese_text.dxf     # 可删除
```

---

## 结论

当前架构的核心问题是 **UI 层没有统一**，而非 Rust 核心层的问题。推荐采用 **Tauri 2.0 + 统一 Web 前端** 方案，可以实现：

1. ✅ 100% 前端代码复用
2. ✅ 现代化 UI/UX
3. ✅ 跨平台（Web、Windows、macOS、Linux、移动端）
4. ✅ 保留 Rust 高性能核心
5. ✅ 易于维护和扩展

**下一步行动**：
1. 确认采用哪种方案（Tauri + Web 或 Dioxus 纯 Rust）
2. 创建新的前端项目
3. 逐步迁移现有功能
4. 实现缺失的命令
