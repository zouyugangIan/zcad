# Implementation Plan

## 1. 增强箭头生成器

- [ ] 1.1 创建 EnhancedArrowGenerator 结构和基础接口
  - 在 `hycad-core/src/` 创建 `enhanced_arrow_generator.rs`
  - 定义 `ArrowVertex`、`ArrowGeometryOutput` 结构
  - 实现箭头常量模块 `arrow_constants`
  - _Requirements: 1.1, 1.2, 1.3, 1.4_

- [ ] 1.2 编写箭头几何比例属性测试
  - **Property 1: Arrow Geometry Proportions**
  - **Validates: Requirements 1.1, 1.3, 1.4, 1.6**

- [ ] 1.3 实现 ClosedFilled 箭头生成
  - 生成 3:1 比例的实心三角形
  - 包含法线数据用于抗锯齿
  - _Requirements: 1.1, 1.6_

- [ ] 1.4 实现 Open 箭头生成
  - 生成 15 度角的两条线段
  - _Requirements: 1.2_

- [ ] 1.5 实现 Dot 箭头生成
  - 生成直径为 arrow_size × 0.5 的圆形
  - 使用 16 段细分
  - _Requirements: 1.3_

- [ ] 1.6 实现 ArchitecturalTick 和 Oblique 箭头生成
  - 生成 45 度斜线
  - _Requirements: 1.4_

- [ ] 1.7 编写箭头缩放不变性属性测试
  - **Property 2: Arrow Scaling Invariance**
  - **Validates: Requirements 1.6**

## 2. 增强标注渲染器

- [ ] 2.1 创建 EnhancedDimensionRenderer 结构
  - 在 `hycad-core/src/` 创建 `enhanced_dimension_renderer.rs`
  - 定义 `EnhancedDimensionGeometry`、`DimensionText`、`LineVertex` 结构
  - 集成 `EnhancedArrowGenerator`
  - _Requirements: 2.1, 2.2, 2.3, 3.1_

- [ ] 2.2 实现延伸线生成逻辑
  - 应用偏移量和延伸量
  - 确保与尺寸线垂直
  - _Requirements: 2.1, 2.3_

- [ ] 2.3 编写延伸线几何属性测试
  - **Property 3: Extension Line Geometry**
  - **Validates: Requirements 2.1, 2.3**

- [ ] 2.4 实现尺寸线文字间隙逻辑
  - 计算文字宽度
  - 在文字位置创建间隙
  - _Requirements: 2.2_

- [ ] 2.5 编写尺寸线文字间隙属性测试
  - **Property 4: Dimension Line Text Gap**
  - **Validates: Requirements 2.2**

- [ ] 2.6 实现文字定位逻辑
  - 居中定位或外部定位
  - 生成引线（当文字在外部时）
  - _Requirements: 3.1, 3.2, 2.5_

- [ ] 2.7 编写文字定位属性测试
  - **Property 5: Text Positioning**
  - **Validates: Requirements 3.1, 3.2**

- [ ] 2.8 实现文字可读性旋转
  - 调整旋转角度保持文字可读
  - _Requirements: 3.5_

- [ ] 2.9 编写文字可读性旋转属性测试
  - **Property 6: Text Readability Rotation**
  - **Validates: Requirements 3.5**

## 3. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 4. 径向和角度标注

- [ ] 4.1 实现径向标注渲染
  - 从圆心到弧点的线段
  - 弧点处的箭头
  - _Requirements: 4.1_

- [ ] 4.2 实现直径标注渲染
  - 穿过圆心的线段
  - 两端箭头
  - _Requirements: 4.2_

- [ ] 4.3 编写径向标注几何属性测试
  - **Property 7: Radial Dimension Geometry**
  - **Validates: Requirements 4.1, 4.2**

- [ ] 4.4 实现角度标注渲染
  - 弧形尺寸线
  - 切向箭头
  - _Requirements: 5.1, 5.2, 5.3_

- [ ] 4.5 编写角度标注弧线属性测试
  - **Property 8: Angular Dimension Arc**
  - **Validates: Requirements 5.1, 5.2**

## 5. 增强填充渲染器 - 实心填充

- [ ] 5.1 创建 EnhancedHatchRenderer 结构
  - 在 `hycad-core/src/` 创建 `enhanced_hatch_renderer.rs`
  - 定义输出结构 `SolidFillOutput`、`PatternHatchOutput`、`GradientFillOutput`
  - _Requirements: 6.1, 7.1_

- [ ] 5.2 实现增强的实心填充三角化
  - 使用 ear-clipping 算法
  - 支持孔洞处理
  - _Requirements: 6.1_

- [ ] 5.3 编写实心填充三角化属性测试
  - **Property 9: Solid Fill Triangulation**
  - **Validates: Requirements 6.1**

- [ ] 5.4 实现弧线细分增强
  - 根据弧度计算细分段数
  - 确保平滑外观
  - _Requirements: 6.3_

- [ ] 5.5 编写弧线细分分辨率属性测试
  - **Property 10: Arc Tessellation Resolution**
  - **Validates: Requirements 6.3**

## 6. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 7. 边界裁剪器

- [ ] 7.1 创建 BoundaryClipper 结构
  - 在 `hycad-core/src/` 创建 `boundary_clipper.rs`
  - 实现线段-多边形交点计算
  - _Requirements: 8.1_

- [ ] 7.2 实现线段裁剪到多边形
  - Sutherland-Hodgman 算法
  - 处理孔洞排除
  - _Requirements: 8.1, 8.2_

- [ ] 7.3 编写图案边界裁剪属性测试
  - **Property 11: Pattern Boundary Clipping**
  - **Validates: Requirements 7.9, 8.1, 8.2, 8.3**

## 8. 图案填充

- [ ] 8.1 创建 PatternLibrary 和 HatchPatternDef 结构
  - 定义图案线定义格式
  - _Requirements: 7.1_

- [ ] 8.2 实现 ANSI 标准图案定义
  - ANSI31 (45° 单线)
  - ANSI32 (45° 双线)
  - ANSI33-38 (其他变体)
  - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8_

- [ ] 8.3 实现图案线生成和裁剪
  - 生成覆盖边界的图案线
  - 使用 BoundaryClipper 裁剪
  - _Requirements: 7.9_

- [ ] 8.4 实现图案旋转
  - 应用旋转角度到图案
  - _Requirements: 7.10_

- [ ] 8.5 编写图案旋转属性测试
  - **Property 12: Pattern Rotation**
  - **Validates: Requirements 7.10**

## 9. 渐变填充

- [ ] 9.1 创建 GradientFill 结构和类型
  - 定义 `GradientType` 枚举
  - 定义 `GradientTriangle` 结构
  - _Requirements: 9.1, 9.2_

- [ ] 9.2 实现线性渐变填充
  - 颜色插值计算
  - 生成渐变三角形
  - _Requirements: 9.1_

- [ ] 9.3 实现径向渐变填充
  - 从中心到边缘的颜色插值
  - _Requirements: 9.2_

- [ ] 9.4 编写渐变颜色插值属性测试
  - **Property 13: Gradient Color Interpolation**
  - **Validates: Requirements 9.1, 9.2, 9.3**

- [ ] 9.5 实现渐变旋转
  - 应用旋转角度到渐变方向
  - _Requirements: 9.4_

- [ ]* 9.6 编写渐变旋转属性测试
  - **Property 14: Gradient Rotation**
  - **Validates: Requirements 9.4**

## 10. Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

## 11. 性能优化

- [ ] 11.1 实现 LOD 图案密度调整
  - 根据缩放级别调整图案密度
  - _Requirements: 10.2_

- [ ]* 11.2 编写 LOD 图案密度属性测试
  - **Property 15: LOD Pattern Density**
  - **Validates: Requirements 10.2**

- [ ] 11.3 实现几何批处理
  - 合并相似几何以减少 draw calls
  - _Requirements: 10.1_

- [ ] 11.4 实现图案缓存
  - 缓存生成的图案几何
  - _Requirements: 10.3_

## 12. 集成到现有渲染器

- [ ] 12.1 更新 CadRenderer 使用增强渲染器
  - 替换现有的 DimensionRenderer
  - 替换现有的 HatchRenderer
  - _Requirements: All_

- [ ] 12.2 更新 lib.rs 导出新模块
  - 导出增强渲染器
  - 保持向后兼容
  - _Requirements: All_

## 13. Final Checkpoint - 确保所有测试通过
- Ensure all tests pass, ask the user if questions arise.

