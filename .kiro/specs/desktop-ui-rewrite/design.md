# Design Document: Desktop UI Rewrite

## Overview

本设计文档描述Hy-CAD桌面客户端界面的重写方案，目标是实现与云CAD一致的功能和布局，同时达到AutoCAD 2022级别的专业用户体验。

重写将基于现有的`hycad-ui-egui`模块，采用egui即时模式GUI框架，实现以下核心组件：
- Ribbon工具栏系统
- 命令行界面
- 图层管理面板
- 属性面板
- 视口交互系统
- 状态栏

设计遵循以下原则：
1. **功能对等** - 与云CAD功能完全一致
2. **专业体验** - 达到AutoCAD级别的交互流畅度
3. **代码复用** - 最大化复用现有组件
4. **性能优先** - 保持60fps渲染性能

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        DesktopApp                                │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                     MainWindow                               ││
│  │  ┌─────────────────────────────────────────────────────────┐││
│  │  │                  RibbonToolbar                          │││
│  │  │  [Draw] [Modify] [Annotate] [Tools] [View]              │││
│  │  └─────────────────────────────────────────────────────────┘││
│  │  ┌───────────────────────────────┬─────────────────────────┐││
│  │  │                               │                         │││
│  │  │         Viewport              │     LayerPanel          │││
│  │  │    (CAD Renderer)             │     PropertyPanel       │││
│  │  │                               │                         │││
│  │  │                               │                         │││
│  │  └───────────────────────────────┴─────────────────────────┘││
│  │  ┌─────────────────────────────────────────────────────────┐││
│  │  │                  CommandLine                            │││
│  │  │  [History] [Input] [Shortcuts]                          │││
│  │  └─────────────────────────────────────────────────────────┘││
│  │  ┌─────────────────────────────────────────────────────────┐││
│  │  │                   StatusBar                             │││
│  │  └─────────────────────────────────────────────────────────┘││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
```

### 模块依赖关系

```
hycad-app-desktop
    ├── hycad-ui-egui (UI组件)
    │   ├── ribbon_toolbar.rs (新增)
    │   ├── command_line.rs (新增)
    │   ├── layer_panel.rs (增强)
    │   ├── property_panel.rs (增强)
    │   ├── status_bar.rs (新增)
    │   └── theme.rs (新增)
    ├── hycad-core (渲染引擎)
    ├── hycad-commands (命令系统)
    └── hycad-parser (文件解析)
```

## Components and Interfaces

### 1. RibbonToolbar 组件

```rust
/// Ribbon工具栏 - AutoCAD风格的功能区
pub struct RibbonToolbar {
    panels: Vec<RibbonPanel>,
    active_tool: Tool,
    button_size: ButtonSize,
}

pub struct RibbonPanel {
    title: String,
    buttons: Vec<RibbonButton>,
}

pub struct RibbonButton {
    command: String,      // 命令标识符 (如 "L", "C", "M")
    label: String,        // 显示标签
    icon: String,         // 图标字符
    tooltip: String,      // 工具提示
    shortcut: Option<String>, // 快捷键
}

pub enum ButtonSize {
    Large,   // 52x52 (默认)
    Medium,  // 44x44 (窗口 < 1200px)
    Small,   // 38x38 (窗口 < 768px)
}

impl RibbonToolbar {
    pub fn new() -> Self;
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>);
    pub fn set_active_tool(&mut self, tool: Tool);
    pub fn adjust_for_width(&mut self, width: f32);
}
```

### 2. CommandLine 组件

```rust
/// 命令行界面 - AutoCAD风格的命令输入
pub struct CommandLine {
    history: Vec<CommandHistoryItem>,
    input_text: String,
    history_index: Option<usize>,
    max_history: usize,
}

pub struct CommandHistoryItem {
    text: String,
    item_type: HistoryItemType,
    timestamp: std::time::Instant,
}

pub enum HistoryItemType {
    Command,   // 用户输入的命令
    Success,   // 成功执行结果
    Error,     // 错误信息
    Prompt,    // 系统提示
}

impl CommandLine {
    pub fn new() -> Self;
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>);
    pub fn execute_command(&mut self, cmd: &str) -> Result<String, String>;
    pub fn add_history(&mut self, item: CommandHistoryItem);
    pub fn navigate_history(&mut self, direction: i32);
    pub fn clear_input(&mut self);
}
```

### 3. LayerPanel 组件 (增强)

```rust
/// 图层面板 - 表格式布局
pub struct LayerPanel {
    layers: HashMap<String, LayerInfo>,
    current_layer: Option<String>,
    search_text: String,
    sort_column: SortColumn,
    sort_ascending: bool,
    collapsed: bool,
}

pub struct LayerInfo {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub color: Color32,
    pub lineweight: Lineweight,
    pub entity_count: usize,
    pub is_current: bool,
}

pub enum SortColumn {
    Name,
    Visible,
    Locked,
    Color,
    EntityCount,
}

impl LayerPanel {
    pub fn new() -> Self;
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>);
    pub fn set_current_layer(&mut self, name: &str);
    pub fn toggle_visibility(&mut self, name: &str) -> bool;
    pub fn toggle_lock(&mut self, name: &str) -> bool;
    pub fn filter_layers(&self, search: &str) -> Vec<&LayerInfo>;
    pub fn update_from_geometry(&mut self, geometry: &Geometry);
}
```

### 4. PropertyPanel 组件 (增强)

```rust
/// 属性面板 - 实体属性编辑
pub struct PropertyPanel {
    selected_entities: Vec<SelectionInfo>,
    selection_stats: SelectionStats,
}

pub struct SelectionStats {
    total_count: usize,
    by_type: HashMap<EntityType, usize>,
    by_layer: HashMap<String, usize>,
}

impl PropertyPanel {
    pub fn new() -> Self;
    pub fn show(&mut self, ctx: &Context, events: &mut Vec<UIEvent>);
    pub fn set_selection(&mut self, entities: Vec<SelectionInfo>);
    pub fn clear_selection(&mut self);
    pub fn get_selection_stats(&self) -> &SelectionStats;
}
```

### 5. StatusBar 组件

```rust
/// 状态栏 - 显示坐标和状态信息
pub struct StatusBar {
    mouse_world_pos: Option<Point2D>,
    current_file: Option<String>,
    entity_count: usize,
    active_command: Option<String>,
    snap_mode: SnapMode,
}

impl StatusBar {
    pub fn new() -> Self;
    pub fn show(&mut self, ctx: &Context);
    pub fn set_mouse_position(&mut self, pos: Point2D);
    pub fn set_file_info(&mut self, filename: &str, entity_count: usize);
    pub fn set_active_command(&mut self, cmd: Option<&str>);
    pub fn set_snap_mode(&mut self, mode: SnapMode);
}
```

### 6. Theme 模块

```rust
/// 主题配置 - 与云CAD一致的深色主题
pub struct Theme {
    pub background: Color32,
    pub panel_background: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub button_normal: Color32,
    pub button_hover: Color32,
    pub button_active: Color32,
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            background: Color32::from_rgb(0x1e, 0x1e, 0x1e),
            panel_background: Color32::from_rgb(0x2d, 0x2d, 0x2d),
            border: Color32::from_rgb(0x40, 0x40, 0x40),
            text_primary: Color32::from_rgb(0xff, 0xff, 0xff),
            text_secondary: Color32::from_rgb(0xcc, 0xcc, 0xcc),
            accent: Color32::from_rgb(0x00, 0xaa, 0xff),
            button_normal: Color32::from_rgb(0x40, 0x40, 0x40),
            button_hover: Color32::from_rgb(0x50, 0x50, 0x50),
            button_active: Color32::from_rgb(0x00, 0x78, 0xd4),
            success: Color32::from_rgb(0x4f, 0xc3, 0xf7),
            error: Color32::from_rgb(0xff, 0x6b, 0x6b),
            warning: Color32::from_rgb(0xff, 0xd5, 0x4f),
        }
    }
    
    pub fn apply(&self, ctx: &Context);
}
```

## Data Models

### UIEvent 扩展

```rust
pub enum UIEvent {
    // 现有事件
    ToolSelected(Tool),
    ViewportReset,
    ViewportZoom(f32),
    ViewportPan(f32, f32),
    LayerToggle(String),
    LayerColorChanged(String, [u8; 4]),
    LayerLineweightChanged(String, i16),
    EntitySelected(Vec<EntityId>),
    FileOpen(PathBuf),
    FileSave(PathBuf),
    ShowPluginManager,
    
    // 新增事件
    CommandExecute(String),           // 执行命令
    CommandCancel,                    // 取消命令
    LayerSetCurrent(String),          // 设置当前图层
    LayerLockToggle(String),          // 切换图层锁定
    PropertyChanged(EntityId, PropertyChange), // 属性修改
    SelectionClear,                   // 清除选择
    SnapModeToggle(SnapMode),         // 切换捕捉模式
    UndoRequested,                    // 撤销
    RedoRequested,                    // 重做
}

pub enum PropertyChange {
    Position(Point2D),
    Radius(f64),
    Color(Color),
    Layer(String),
    Lineweight(Lineweight),
}
```

### 命令映射

```rust
/// 命令快捷键映射 (AutoCAD兼容)
pub const COMMAND_SHORTCUTS: &[(&str, &str, &str)] = &[
    // 绘图命令
    ("L", "LINE", "绘制直线"),
    ("PL", "PLINE", "绘制多段线"),
    ("C", "CIRCLE", "绘制圆"),
    ("A", "ARC", "绘制圆弧"),
    ("REC", "RECTANGLE", "绘制矩形"),
    ("POL", "POLYGON", "绘制多边形"),
    ("EL", "ELLIPSE", "绘制椭圆"),
    ("SPL", "SPLINE", "绘制样条曲线"),
    ("H", "HATCH", "填充图案"),
    ("PO", "POINT", "绘制点"),
    
    // 修改命令
    ("M", "MOVE", "移动"),
    ("CO", "COPY", "复制"),
    ("RO", "ROTATE", "旋转"),
    ("SC", "SCALE", "缩放"),
    ("MI", "MIRROR", "镜像"),
    ("TR", "TRIM", "修剪"),
    ("EX", "EXTEND", "延伸"),
    ("O", "OFFSET", "偏移"),
    ("F", "FILLET", "圆角"),
    ("E", "ERASE", "删除"),
    
    // 标注命令
    ("DLI", "DIMLINEAR", "线性标注"),
    ("DAL", "DIMALIGNED", "对齐标注"),
    ("DRA", "DIMRADIUS", "半径标注"),
    ("DDI", "DIMDIAMETER", "直径标注"),
    ("DAN", "DIMANGULAR", "角度标注"),
    ("T", "TEXT", "单行文字"),
    ("MT", "MTEXT", "多行文字"),
    ("LE", "LEADER", "引线"),
    
    // 视图命令
    ("Z", "ZOOM", "缩放视图"),
    ("P", "PAN", "平移视图"),
    ("ZE", "ZOOM EXTENTS", "缩放全图"),
    ("RE", "REGEN", "重生成"),
    
    // 工具命令
    ("DI", "DIST", "测量距离"),
    ("AREA", "AREA", "测量面积"),
    ("ID", "ID", "点坐标"),
    ("LIST", "LIST", "列表属性"),
];
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Ribbon按钮命令激活一致性
*For any* Ribbon按钮点击事件, 点击后的活动命令状态应与按钮定义的命令标识符一致
**Validates: Requirements 1.2**

### Property 2: 命令解析执行一致性
*For any* 有效的命令字符串, 解析后执行的命令应与命令映射表中定义的行为一致
**Validates: Requirements 2.2**

### Property 3: 命令历史记录完整性
*For any* 命令执行序列, 命令历史应按时间顺序包含所有执行的命令及其结果
**Validates: Requirements 2.3**

### Property 4: 命令历史导航正确性
*For any* 命令历史和导航操作序列, 上下箭头导航应正确循环遍历历史记录
**Validates: Requirements 2.4**

### Property 5: 图层显示完整性
*For any* 包含图层的DXF文件, 加载后图层面板应显示所有图层且数量与文件一致
**Validates: Requirements 3.1**

### Property 6: 图层可见性切换幂等性
*For any* 图层, 连续两次切换可见性应恢复原始状态
**Validates: Requirements 3.2**

### Property 7: 图层锁定切换幂等性
*For any* 图层, 连续两次切换锁定状态应恢复原始状态
**Validates: Requirements 3.3**

### Property 8: 图层搜索过滤正确性
*For any* 搜索文本和图层集合, 过滤结果应仅包含名称匹配的图层
**Validates: Requirements 3.5**

### Property 9: 当前图层设置一致性
*For any* 图层, 设置为当前图层后, 当前图层状态应正确反映
**Validates: Requirements 3.6**

### Property 10: 单选实体属性显示完整性
*For any* 实体类型, 选中后属性面板应显示该类型的所有必要属性
**Validates: Requirements 4.1**

### Property 11: 多选统计准确性
*For any* 多实体选择, 属性面板显示的统计信息应与实际选择一致
**Validates: Requirements 4.2**

### Property 12: 属性修改往返一致性
*For any* 实体属性修改, 修改后读取的属性值应与设置的值一致
**Validates: Requirements 4.3**

### Property 13: 缩放中心点不变性
*For any* 缩放操作, 鼠标位置对应的世界坐标在缩放前后应保持不变
**Validates: Requirements 5.1**

### Property 14: 平移增量正确性
*For any* 平移操作, 视图平移量应等于鼠标拖动的屏幕距离
**Validates: Requirements 5.2**

### Property 15: 适应视图包含性
*For any* 包含实体的场景, 执行Fit View后所有实体应在视口可见范围内
**Validates: Requirements 5.3**

### Property 16: 选择框包含正确性
*For any* 选择矩形和实体集合, 选中的实体应为边界框与选择矩形相交的实体
**Validates: Requirements 5.6**

### Property 17: 坐标显示转换正确性
*For any* 鼠标屏幕位置, 状态栏显示的世界坐标应与视图变换计算结果一致
**Validates: Requirements 6.1**

### Property 18: 状态栏信息同步性
*For any* 应用状态变化, 状态栏应实时反映当前文件、命令和模式状态
**Validates: Requirements 6.2, 6.3, 6.4**

### Property 19: 文件加载后视图适应
*For any* 成功加载的DXF文件, 加载完成后视图应自动适应显示所有内容
**Validates: Requirements 7.4**

### Property 20: 撤销重做往返一致性
*For any* 操作序列, 执行撤销后再执行重做应恢复到撤销前的状态
**Validates: Requirements 8.6, 8.7**

### Property 21: 插件列表完整性
*For any* 已注册的插件集合, 插件管理窗口应列出所有插件
**Validates: Requirements 10.2**

## Error Handling

### 命令执行错误
- 无效命令: 在命令历史中显示红色错误消息
- 参数错误: 提示正确的参数格式
- 执行失败: 显示具体错误原因并保持当前状态

### 文件操作错误
- 文件不存在: 显示文件未找到错误
- 格式错误: 显示解析错误详情
- 权限错误: 提示检查文件权限

### 渲染错误
- GPU初始化失败: 回退到软件渲染或显示错误
- 内存不足: 提示关闭其他应用或减少实体数量

## Testing Strategy

### 单元测试
- 命令解析器测试: 验证所有命令快捷键正确映射
- 图层操作测试: 验证可见性、锁定、颜色修改
- 视图变换测试: 验证缩放、平移计算正确性
- 属性面板测试: 验证不同实体类型的属性显示

### 属性测试 (Property-Based Testing)
使用`proptest`库实现以下属性测试:

1. **命令历史导航属性**: 生成随机命令序列，验证历史导航正确性
2. **图层切换幂等性**: 生成随机图层操作，验证双重切换恢复原状态
3. **视图变换属性**: 生成随机缩放/平移操作，验证坐标变换正确性
4. **选择框属性**: 生成随机实体和选择框，验证选择结果正确性
5. **撤销重做属性**: 生成随机操作序列，验证撤销重做一致性

### 集成测试
- 完整UI流程测试: 打开文件 -> 操作 -> 保存
- 命令行交互测试: 输入命令 -> 执行 -> 验证结果
- 图层面板交互测试: 切换可见性 -> 验证渲染更新

### 测试框架配置
```rust
// proptest配置
proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    // 属性测试将在此定义
}
```
