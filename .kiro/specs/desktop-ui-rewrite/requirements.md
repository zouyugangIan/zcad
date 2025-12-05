# Requirements Document

## Introduction

本规范定义了Hy-CAD桌面客户端界面的重写需求，目标是参考云CAD的场景和布局，采用最佳实践重写桌面客户端界面，使其功能与云CAD一致，并达到不低于AutoCAD 2022桌面版本的用户体验。

重写将涵盖以下核心领域：
- Ribbon工具栏系统（AutoCAD风格）
- 命令行界面（支持命令输入和历史记录）
- 图层管理面板（表格式布局）
- 属性面板（实体属性编辑）
- 视口交互（平移、缩放、选择）
- 状态栏和坐标显示
- 响应式布局和主题支持

## Glossary

- **Desktop_App**: Hy-CAD桌面应用程序，基于winit和egui构建的原生应用
- **Ribbon_Toolbar**: AutoCAD风格的功能区工具栏，包含分组的命令按钮
- **Command_Line**: 命令行界面，支持AutoCAD风格的命令输入
- **Layer_Panel**: 图层管理面板，显示和控制图层属性
- **Property_Panel**: 属性面板，显示和编辑选中实体的属性
- **Viewport**: 视口区域，显示CAD图形并处理用户交互
- **Status_Bar**: 状态栏，显示坐标、模式和提示信息
- **egui**: Rust的即时模式GUI库，用于构建桌面UI
- **CAD_Renderer**: 基于WGPU的CAD渲染引擎

## Requirements

### Requirement 1: Ribbon工具栏系统

**User Story:** As a CAD用户, I want 一个AutoCAD风格的Ribbon工具栏, so that 我可以快速访问绑图、修改、标注等常用命令。

#### Acceptance Criteria

1. WHEN Desktop_App启动 THEN Desktop_App SHALL 显示包含Draw、Modify、Annotate、Tools、View面板的Ribbon工具栏
2. WHEN 用户点击Ribbon按钮 THEN Desktop_App SHALL 激活对应的命令并提供视觉反馈
3. WHEN 用户悬停在Ribbon按钮上 THEN Desktop_App SHALL 显示包含命令名称和快捷键的工具提示
4. WHILE Ribbon按钮处于激活状态 THEN Desktop_App SHALL 使用高亮样式区分当前选中的工具
5. WHEN 窗口宽度小于1200像素 THEN Desktop_App SHALL 自动调整Ribbon按钮尺寸以适应空间

### Requirement 2: 命令行界面

**User Story:** As a CAD用户, I want 一个AutoCAD风格的命令行界面, so that 我可以通过键盘快速输入命令并查看命令历史。

#### Acceptance Criteria

1. WHEN Desktop_App启动 THEN Desktop_App SHALL 在视口下方显示命令行区域，包含历史记录和输入框
2. WHEN 用户在命令行输入命令并按Enter THEN Desktop_App SHALL 解析并执行该命令
3. WHEN 命令执行完成 THEN Desktop_App SHALL 在命令历史中显示执行结果，成功显示蓝色，错误显示红色
4. WHEN 用户按上下箭头键 THEN Desktop_App SHALL 在命令历史中导航并填充之前的命令
5. WHEN 用户按Escape键 THEN Desktop_App SHALL 取消当前命令并清空输入框
6. WHEN 用户点击快捷命令按钮 THEN Desktop_App SHALL 将对应命令填入输入框并执行

### Requirement 3: 图层管理面板

**User Story:** As a CAD用户, I want 一个功能完整的图层管理面板, so that 我可以管理图层的可见性、锁定状态、颜色和线宽。

#### Acceptance Criteria

1. WHEN Desktop_App加载DXF文件 THEN Desktop_App SHALL 在图层面板中显示所有图层，采用表格式布局
2. WHEN 用户点击图层可见性图标 THEN Desktop_App SHALL 切换该图层的可见性并立即更新视口
3. WHEN 用户点击图层锁定图标 THEN Desktop_App SHALL 切换该图层的锁定状态
4. WHEN 用户点击图层颜色色块 THEN Desktop_App SHALL 显示颜色选择器允许修改图层颜色
5. WHEN 用户在图层面板搜索框输入文本 THEN Desktop_App SHALL 过滤显示名称匹配的图层
6. WHEN 用户点击图层名称 THEN Desktop_App SHALL 将该图层设为当前图层并高亮显示
7. WHEN 用户修改图层线宽下拉框 THEN Desktop_App SHALL 更新该图层的线宽设置

### Requirement 4: 属性面板

**User Story:** As a CAD用户, I want 一个实体属性面板, so that 我可以查看和编辑选中实体的几何属性和样式。

#### Acceptance Criteria

1. WHEN 用户选中单个实体 THEN Desktop_App SHALL 在属性面板显示该实体的类型、图层、几何参数和样式属性
2. WHEN 用户选中多个实体 THEN Desktop_App SHALL 在属性面板显示选中数量和按类型的统计信息
3. WHEN 用户修改属性面板中的数值 THEN Desktop_App SHALL 实时更新实体并刷新视口
4. WHEN 用户点击清除选择按钮 THEN Desktop_App SHALL 取消所有选择并清空属性面板
5. WHEN 没有选中任何实体 THEN Desktop_App SHALL 在属性面板显示"无选中实体"提示

### Requirement 5: 视口交互

**User Story:** As a CAD用户, I want 流畅的视口交互体验, so that 我可以高效地浏览和操作CAD图形。

#### Acceptance Criteria

1. WHEN 用户滚动鼠标滚轮 THEN Desktop_App SHALL 以鼠标位置为中心进行平滑缩放
2. WHEN 用户按住鼠标中键或右键拖动 THEN Desktop_App SHALL 平移视口
3. WHEN 用户按F键 THEN Desktop_App SHALL 自动缩放以显示所有图形内容
4. WHEN 用户按R键 THEN Desktop_App SHALL 重置视口到默认视图
5. WHEN 用户在视口中点击 THEN Desktop_App SHALL 根据当前工具执行选择或绘图操作
6. WHEN 用户拖动创建选择框 THEN Desktop_App SHALL 显示选择矩形并在释放时选中框内实体

### Requirement 6: 状态栏和坐标显示

**User Story:** As a CAD用户, I want 实时的状态信息显示, so that 我可以了解当前坐标、模式和操作提示。

#### Acceptance Criteria

1. WHEN 鼠标在视口中移动 THEN Desktop_App SHALL 在状态栏实时显示世界坐标
2. WHEN 文件加载完成 THEN Desktop_App SHALL 在状态栏显示文件名和实体数量
3. WHEN 命令处于活动状态 THEN Desktop_App SHALL 在状态栏显示当前命令名称和操作提示
4. WHEN 用户切换捕捉模式 THEN Desktop_App SHALL 在状态栏显示当前捕捉模式状态

### Requirement 7: 文件操作

**User Story:** As a CAD用户, I want 完整的文件操作功能, so that 我可以打开、保存和导出CAD文件。

#### Acceptance Criteria

1. WHEN 用户按Ctrl+O或点击打开按钮 THEN Desktop_App SHALL 显示文件选择对话框并加载选中的DXF文件
2. WHEN 用户按Ctrl+S THEN Desktop_App SHALL 保存当前文件，如果是新文件则显示另存为对话框
3. WHEN 用户按Ctrl+Shift+S THEN Desktop_App SHALL 显示另存为对话框
4. WHEN 文件加载成功 THEN Desktop_App SHALL 自动执行Fit View显示所有内容
5. WHEN 文件加载失败 THEN Desktop_App SHALL 显示错误消息说明失败原因

### Requirement 8: 键盘快捷键

**User Story:** As a CAD用户, I want 完整的键盘快捷键支持, so that 我可以高效地操作软件。

#### Acceptance Criteria

1. WHEN 用户按L键 THEN Desktop_App SHALL 激活直线绘制命令
2. WHEN 用户按C键 THEN Desktop_App SHALL 激活圆绘制命令
3. WHEN 用户按M键 THEN Desktop_App SHALL 激活移动命令
4. WHEN 用户按E键 THEN Desktop_App SHALL 激活删除命令
5. WHEN 用户按Escape键 THEN Desktop_App SHALL 取消当前命令并清除选择
6. WHEN 用户按Ctrl+Z THEN Desktop_App SHALL 执行撤销操作
7. WHEN 用户按Ctrl+Y THEN Desktop_App SHALL 执行重做操作

### Requirement 9: 主题和样式

**User Story:** As a CAD用户, I want 专业的深色主题界面, so that 长时间使用不会造成视觉疲劳。

#### Acceptance Criteria

1. WHEN Desktop_App启动 THEN Desktop_App SHALL 使用与云CAD一致的深色主题配色
2. WHEN 用户交互时 THEN Desktop_App SHALL 提供一致的悬停、按下、激活状态视觉反馈
3. WHILE 显示UI元素 THEN Desktop_App SHALL 使用清晰的字体和适当的间距确保可读性

### Requirement 10: 插件管理

**User Story:** As a CAD用户, I want 访问插件管理功能, so that 我可以扩展软件功能。

#### Acceptance Criteria

1. WHEN 用户按Ctrl+P或点击插件菜单 THEN Desktop_App SHALL 显示插件管理窗口
2. WHEN 插件管理窗口打开 THEN Desktop_App SHALL 列出所有已安装的插件及其状态
3. WHEN 没有安装插件 THEN Desktop_App SHALL 显示空状态提示和安装说明
