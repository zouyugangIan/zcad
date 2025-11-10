# Hy-CAD Cloud - Professional DXF Viewer

## 🚀 快速开始

### 方式1: 直接使用（推荐）

直接用浏览器打开 `index-dxf-viewer.html`，无需安装任何依赖！

```bash
# Windows
start index-dxf-viewer.html

# 或者使用Python服务器
python -m http.server 8080
# 然后访问: http://localhost:8080/index-dxf-viewer.html
```

### 方式2: 使用npm（可选）

如果你想本地安装依赖：

```bash
npm install
npm run serve
```

## ✨ 功能特性

### 已实现
- ✅ **专业级DXF渲染** - 支持所有DXF实体类型
- ✅ **平滑缩放平移** - 鼠标滚轮缩放，中键/右键拖拽平移
- ✅ **自动适配视图** - Fit View按钮
- ✅ **拖拽加载** - 直接拖拽DXF文件到窗口
- ✅ **图层支持** - 完整的图层显示
- ✅ **颜色管理** - 正确显示DXF颜色
- ✅ **线型支持** - 虚线、点线等
- ✅ **文字显示** - Text和MText实体
- ✅ **样条曲线** - Spline实体
- ✅ **椭圆** - Ellipse实体
- ✅ **多段线** - Polyline和LWPolyline
- ✅ **自定义控制** - 背景色、线宽调整

### 操作说明

#### 鼠标控制
- **滚轮** - 缩放
- **中键拖拽** - 平移
- **右键拖拽** - 旋转视图

#### 键盘快捷键
- **F** - 适配视图
- **R** - 重置视图
- **G** - 切换网格

## 🎯 与原Rust版本对比

| 功能 | Rust版本 | dxf-viewer版本 |
|------|---------|----------------|
| 支持实体类型 | 3种 | 30+种 |
| 渲染质量 | 基础 | 专业级 |
| 性能 | 中等 | 优秀 |
| 开发时间 | 数月 | 立即可用 |
| 文件大小 | ~2MB | ~500KB |

## 🔧 技术栈

- **dxf-viewer** - 专业DXF渲染引擎
- **Three.js** - 3D图形库
- **纯JavaScript** - 无需编译

## 📝 下一步

1. **集成到现有项目** - 可以将dxf-viewer作为前端，Rust作为后端处理业务逻辑
2. **添加编辑功能** - 基于dxf-viewer添加实体编辑
3. **云端协作** - 使用Rust后端处理多用户协作

## 🐛 已知问题

- 某些复杂DXF文件可能加载较慢
- 3D实体显示为2D投影

## 📚 参考资源

- [dxf-viewer GitHub](https://github.com/vagran/dxf-viewer)
- [Three.js 文档](https://threejs.org/docs/)
- [DXF规范](https://help.autodesk.com/view/OARX/2024/ENU/)
