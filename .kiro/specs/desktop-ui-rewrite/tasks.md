# Implementation Plan

## 1. 创建主题和基础样式模块

- [x] 1.1 创建Theme模块定义深色主题配色
  - 在`hycad-ui-egui/src/theme.rs`创建Theme结构体
  - 定义与云CAD一致的颜色常量
  - 实现`apply()`方法应用主题到egui Context
  - _Requirements: 9.1, 9.2, 9.3_

- [x] 1.2 更新lib.rs导出Theme模块
  - 在`hycad-ui-egui/src/lib.rs`添加theme模块声明和导出
  - _Requirements: 9.1_

## 2. 实现Ribbon工具栏系统

- [x] 2.1 创建RibbonToolbar组件
  - 在`hycad-ui-egui/src/ribbon_toolbar.rs`创建RibbonToolbar结构体
  - 实现RibbonPanel和RibbonButton数据结构
  - 定义Draw、Modify、Annotate、Tools、View五个面板
  - _Requirements: 1.1, 1.2_

- [x] 2.2 编写属性测试：Ribbon按钮命令激活一致性
  - **Property 1: Ribbon按钮命令激活一致性**
  - **Validates: Requirements 1.2**

- [x] 2.3 实现Ribbon按钮交互和视觉反馈
  - 实现按钮点击事件处理
  - 实现悬停工具提示显示
  - 实现激活状态高亮样式
  - _Requirements: 1.2, 1.3, 1.4_

- [x] 2.4 实现响应式布局调整
  - 根据窗口宽度调整按钮尺寸
  - 实现Large/Medium/Small三种尺寸切换
  - _Requirements: 1.5_

- [x] 2.5 编写单元测试：Ribbon工具栏
  - 测试面板初始化
  - 测试按钮点击事件生成
  - 测试尺寸调整逻辑

## 3. 实现命令行界面

- [x] 3.1 创建CommandLine组件
  - 在`hycad-ui-egui/src/command_line.rs`创建CommandLine结构体
  - 实现命令历史记录数据结构
  - 实现基本UI布局（历史区域、输入框、快捷按钮）
  - _Requirements: 2.1_

- [x] 3.2 实现命令解析和执行
  - 创建命令快捷键映射表
  - 实现命令字符串解析
  - 连接到CommandManager执行命令
  - _Requirements: 2.2_

- [x] 3.3 编写属性测试：命令解析执行一致性
  - **Property 2: 命令解析执行一致性**
  - **Validates: Requirements 2.2**

- [x] 3.4 实现命令历史记录功能
  - 实现历史记录添加和显示
  - 实现成功/错误/提示不同样式
  - _Requirements: 2.3_

- [x] 3.5 编写属性测试：命令历史记录完整性
  - **Property 3: 命令历史记录完整性**
  - **Validates: Requirements 2.3**

- [x] 3.6 实现历史导航功能
  - 实现上下箭头键导航
  - 实现历史命令填充到输入框
  - _Requirements: 2.4_

- [x] 3.7 编写属性测试：命令历史导航正确性
  - **Property 4: 命令历史导航正确性**
  - **Validates: Requirements 2.4**

- [x] 3.8 实现Escape取消和快捷按钮
  - 实现Escape键取消当前命令
  - 实现快捷命令按钮点击执行
  - _Requirements: 2.5, 2.6_

## 4. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 5. 增强图层管理面板

- [x] 5.1 重构LayerPanel为表格式布局
  - 修改`hycad-ui-egui/src/layer_panel.rs`
  - 实现表格式列布局（可见性、锁定、颜色、名称、线宽、实体数）
  - 添加表头控制按钮
  - _Requirements: 3.1_

- [x] 5.2 编写属性测试：图层显示完整性
  - **Property 5: 图层显示完整性**
  - **Validates: Requirements 3.1**

- [x] 5.3 实现图层可见性切换
  - 实现可见性图标按钮
  - 连接到渲染器更新视口
  - _Requirements: 3.2_

- [x] 5.4 编写属性测试：图层可见性切换幂等性
  - **Property 6: 图层可见性切换幂等性**
  - **Validates: Requirements 3.2**

- [x] 5.5 实现图层锁定切换
  - 实现锁定图标按钮
  - 更新图层锁定状态
  - _Requirements: 3.3_

- [x] 5.6 编写属性测试：图层锁定切换幂等性
  - **Property 7: 图层锁定切换幂等性**
  - **Validates: Requirements 3.3**

- [x] 5.7 实现图层搜索过滤
  - 实现搜索输入框
  - 实现实时过滤显示
  - _Requirements: 3.5_

- [x] 5.8 编写属性测试：图层搜索过滤正确性
  - **Property 8: 图层搜索过滤正确性**
  - **Validates: Requirements 3.5**

- [x] 5.9 实现当前图层设置
  - 实现图层名称点击设置当前图层
  - 实现当前图层高亮显示
  - _Requirements: 3.6_

- [x] 5.10 编写属性测试：当前图层设置一致性
  - **Property 9: 当前图层设置一致性**
  - **Validates: Requirements 3.6**

- [x] 5.11 实现图层线宽下拉框
  - 实现线宽选择下拉框
  - 连接到图层线宽更新
  - _Requirements: 3.7_

## 6. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 7. 增强属性面板

- [x] 7.1 增强单选实体属性显示
  - 修改`hycad-ui-egui/src/property_panel.rs`
  - 为每种实体类型实现完整属性显示
  - 实现属性编辑控件
  - _Requirements: 4.1_

- [ ] 7.2 编写属性测试：单选实体属性显示完整性
  - **Property 10: 单选实体属性显示完整性**
  - **Validates: Requirements 4.1**

- [x] 7.3 实现多选统计显示
  - 实现选中数量显示
  - 实现按类型和图层的统计
  - _Requirements: 4.2_

- [ ] 7.4 编写属性测试：多选统计准确性
  - **Property 11: 多选统计准确性**
  - **Validates: Requirements 4.2**

- [x] 7.5 实现属性实时修改
  - 实现属性值修改事件
  - 连接到实体更新和视口刷新
  - _Requirements: 4.3_

- [ ] 7.6 编写属性测试：属性修改往返一致性
  - **Property 12: 属性修改往返一致性**
  - **Validates: Requirements 4.3**

- [x] 7.7 实现清除选择功能
  - 实现清除选择按钮
  - 实现空选择状态显示
  - _Requirements: 4.4, 4.5_

## 8. 实现状态栏

- [x] 8.1 创建StatusBar组件
  - 在`hycad-ui-egui/src/status_bar.rs`创建StatusBar结构体
  - 实现基本布局（坐标、文件信息、命令状态、捕捉模式）
  - _Requirements: 6.1, 6.2, 6.3, 6.4_

- [x] 8.2 编写属性测试：坐标显示转换正确性
  - **Property 17: 坐标显示转换正确性**
  - **Validates: Requirements 6.1**

- [x] 8.3 编写属性测试：状态栏信息同步性
  - **Property 18: 状态栏信息同步性**
  - **Validates: Requirements 6.2, 6.3, 6.4**

## 9. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 10. 增强视口交互

- [ ] 10.1 优化鼠标滚轮缩放
  - 实现以鼠标位置为中心的缩放
  - 确保缩放平滑流畅
  - _Requirements: 5.1_

- [ ] 10.2 编写属性测试：缩放中心点不变性
  - **Property 13: 缩放中心点不变性**
  - **Validates: Requirements 5.1**

- [ ] 10.3 优化平移操作
  - 实现中键/右键拖动平移
  - 确保平移响应即时
  - _Requirements: 5.2_

- [ ] 10.4 编写属性测试：平移增量正确性
  - **Property 14: 平移增量正确性**
  - **Validates: Requirements 5.2**

- [ ] 10.5 实现Fit View和Reset View
  - 实现F键适应视图
  - 实现R键重置视图
  - _Requirements: 5.3, 5.4_

- [ ] 10.6 编写属性测试：适应视图包含性
  - **Property 15: 适应视图包含性**
  - **Validates: Requirements 5.3**

- [ ] 10.7 实现选择框功能
  - 实现拖动创建选择矩形
  - 实现框选实体逻辑
  - _Requirements: 5.6_

- [ ] 10.8 编写属性测试：选择框包含正确性
  - **Property 16: 选择框包含正确性**
  - **Validates: Requirements 5.6**

## 11. 实现键盘快捷键系统

- [ ] 11.1 实现绘图命令快捷键
  - 实现L键激活直线命令
  - 实现C键激活圆命令
  - _Requirements: 8.1, 8.2_

- [ ] 11.2 实现编辑命令快捷键
  - 实现M键激活移动命令
  - 实现E键激活删除命令
  - 实现Escape取消命令
  - _Requirements: 8.3, 8.4, 8.5_

- [ ] 11.3 实现撤销重做快捷键
  - 实现Ctrl+Z撤销
  - 实现Ctrl+Y重做
  - _Requirements: 8.6, 8.7_

- [ ] 11.4 编写属性测试：撤销重做往返一致性
  - **Property 20: 撤销重做往返一致性**
  - **Validates: Requirements 8.6, 8.7**

## 12. 实现文件操作

- [ ] 12.1 实现文件打开功能
  - 实现Ctrl+O快捷键
  - 实现文件选择对话框
  - 实现DXF文件加载
  - _Requirements: 7.1_

- [ ] 12.2 实现文件保存功能
  - 实现Ctrl+S保存
  - 实现Ctrl+Shift+S另存为
  - _Requirements: 7.2, 7.3_

- [ ] 12.3 实现加载后自动适应视图
  - 文件加载成功后自动执行Fit View
  - _Requirements: 7.4_

- [ ] 12.4 编写属性测试：文件加载后视图适应
  - **Property 19: 文件加载后视图适应**
  - **Validates: Requirements 7.4**

- [ ] 12.5 实现加载错误处理
  - 显示错误消息
  - 保持应用稳定状态
  - _Requirements: 7.5_

## 13. 增强插件管理

- [ ] 13.1 实现插件管理窗口
  - 实现Ctrl+P快捷键打开
  - 实现插件列表显示
  - 实现空状态提示
  - _Requirements: 10.1, 10.2, 10.3_

- [ ] 13.2 编写属性测试：插件列表完整性
  - **Property 21: 插件列表完整性**
  - **Validates: Requirements 10.2**

## 14. 集成到桌面应用

- [ ] 14.1 更新DesktopApp主循环
  - 修改`hycad-app-desktop/src/main.rs`
  - 集成所有新UI组件
  - 应用深色主题
  - _Requirements: 1.1, 2.1, 9.1_

- [ ] 14.2 实现组件间事件传递
  - 连接Ribbon工具栏事件
  - 连接命令行事件
  - 连接图层面板事件
  - 连接属性面板事件
  - _Requirements: 1.2, 2.2, 3.2, 4.3_

- [ ] 14.3 实现状态同步
  - 同步选择状态到属性面板
  - 同步图层状态到图层面板
  - 同步命令状态到状态栏
  - _Requirements: 4.1, 6.2, 6.3_

## 15. Final Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.
