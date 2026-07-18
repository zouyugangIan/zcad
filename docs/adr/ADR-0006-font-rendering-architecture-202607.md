# ADR-0006：字体与 CAD 文字渲染架构（2026-07）

- 日期：2026-07-15
- 状态：Accepted / 已采纳
- 范围：`apps/hycad-web-ui`、`hycad-app-cloud`、`hycad-core`

## 决策

字体分成两个边界清晰的域，不再把浏览器 UI 字体、图纸字体和发布时手工拷贝混为一套流程。

1. UI 使用固定版本的 Fontsource variable-font 包。统一前端构建任务从包内 CSS 解析实际引用的 WOFF2 文件，自动生成同源字体目录；禁止运行时 CDN、`raw.githubusercontent.com` 和人工复制发布资产。
2. CAD 图纸文字继续由 Rust/WASM 的 glyphon + cosmic-text 负责。`CAD_Compat_2026.json` 是内置字体的唯一清单，构建期校验文件路径、许可证和 SHA-256，并生成只读字体注册表。
3. 内置最小兼容集为 Roboto、Noto Sans SC、Noto Sans Symbols2。系统字体和文档/用户字体是扩展层，不得成为基础可用性的前置条件。
4. 运行时字体注册先在隔离的 fontdb 中验证 OpenType face 与预期 family，成功后才提交到共享 FontSystem；按内容指纹去重，并使布局缓存和 atlas 失效。
5. 2026-07 基线固定为 glyphon 0.11、cosmic-text 0.18、wgpu 29。glyphon 0.12 需要 wgpu 30 的独立渲染迁移，不能把该风险耦合进字体改造；后续升级必须走单独的兼容窗口和回归基线。
6. CAD 文字只有一个运行时渲染权威：`CadRenderer` 的 WebGPU frame graph。旧 Canvas 2D 覆盖层及其独立坐标、字体和 resize 生命周期已删除；线、面、选择覆盖与文字可以使用不同 GPU pipeline，但必须在同一帧、同一命令提交中完成。
7. glyphon 0.11 的固定版本以仓库内最小适配层扩展 `TextArea` 屏幕空间旋转；适配仅增加逐文字 pivot/rotation 顶点数据与 shader 变换，不分叉 shaping、atlas 或 frame graph。补丁来源、许可证和差异记录在 `third-party/glyphon/README-HYCAD.md`。

## 锚点、对齐与旋转不变量

- 仅 DXF 插入点/对齐点经过相机变换；水平与垂直对齐偏移保持为文字局部屏幕像素，避免屏幕 Y 轴符号和视图旋转改变锚点语义。
- 文字绕插入点的屏幕投影旋转，屏幕角为 `-(entity_rotation + camera_rotation)`；DXF 的 +Y 向上，而屏幕 +Y 向下。
- TEXT 的 Middle、Aligned、Fit 以及 MTEXT 的 X 轴方向向量必须在 parser 层还原为明确锚点和弧度角；MTEXT group 50 已是弧度，仅作为旧角度形式的回退，renderer 不猜测 DXF group-code 语义。
- 旋转后可见性使用四角保守包围框；非零旋转不得先套用未旋转的局部裁剪框。

## CAD 缩放不变量

模型空间文字与几何使用同一个线性视图变换：

```text
screen_font_px = abs(drawing_text_height * view_scale)
```

- 不设置 3px 最小“广告牌”字号，也不设置 64px 最大字号。
- 小于 0.5 个物理像素时可以剔除，因为此时没有稳定的可见栅格足迹；一旦重新可见，仍恢复精确线性比例。
- shaping/layout 使用有限尺寸档位，避免滚轮每一帧重新分词与排版；`TextArea::scale` 保持最终物理字形尺寸精确。
- 字重、斜体/倾斜、CAD 宽度因子、字距和多行参考框都进入布局缓存键和 cosmic-text attrs。

## 性能边界

- FontSystem 每个 renderer 只初始化一次；原生端系统字体只扫描一次，WASM 使用确定性内置集。
- 实体级布局缓存按内容、样式、高度和布局档位复用；快速缩放期间允许有界延迟重排。
- 先做场景可见性过滤，再做保守屏幕框剔除；极小文字按屏幕网格降密，避免缩远时 overdraw 风暴。
- glyph atlas 有候选预算、关键文字优先级、失败退避、trim 与恢复状态机；不得以限制可见字号来换性能。
- atlas 退避必须降到单实体并隔离无法栅格化的异常文字；单个坏实体不得让整帧文字归零，也不得在视图变化后复用旧帧字形顶点。
- glyph 实例缓冲扩容使用普通 GPU buffer 加 `Queue::write_buffer`；不得依赖浏览器实现可能严格限额的 `mappedAtCreation` 大缓冲。
- 字体就绪、缺字样本、缓存命中和 atlas 压力继续通过现有 render stats 暴露。
- render stats 同时报告当前帧输入、亚像素剔除、屏外剔除、密集去重、atlas 拒绝和实际输出，禁止把“低于 0.5px”与“渲染失败”合并成无原因的空帧。

## 扩展流程

新增基础字体只修改清单并加入受许可的字体文件；构建会拒绝缺失、越界路径或哈希不符的资产。可选语言包、企业字体和图纸随附字体通过运行时注册 API 接入，不修改 renderer 分支。UI 字体升级只修改固定包版本，由同步任务重新生成发布资产。

## 验收

- 1x 到 100x 的图纸文字屏幕字号比例严格为 100，且不命中旧 64px 上限。
- 中英文、符号、粗细、倾斜、宽度因子和字距有单元/可视回归。
- 原生和 `wasm32-unknown-unknown` 均通过编译；前端 typecheck、字体单测、同源字体浏览器烟测和生产构建通过。
- 字体清单完整性、required family readiness、屏外剔除和布局缓存命中受自动测试保护。

本次 release 基线记录在 `docs/benchmarks/font_text_prep_baseline_202607.json`：2000 条 Latin/CJK/Symbol 混合文字、4 轮共 8000 次准备，串行平均 8.23ms，并行平均 6.60ms，缺字率为 0。
