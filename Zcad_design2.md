改进后的总体架构原则
模块独立工程化

每个核心模块（渲染核心、UI层、参数化设计模块、几何/文件解析层）都作为独立的 Cargo crate（Rust 项目）。

通过 workspace 管理，既能独立运行/测试，又能在主应用中高效组合。

公共数据结构（如 GeometryData、GeometryDelta）放在一个 cad-core-types crate 中，避免重复定义。

建筑设计模块插件化

建筑设计模块（参数化房屋生成器）单独作为 cad-arch-plugin crate。

对外暴露统一接口（trait + FFI 友好），例如：

rust
pub trait ParametricGenerator {
    fn generate(&self, params: HouseParams) -> GeometryData;
}
在主应用中通过 动态加载/特性注入 使用，未来可以独立安装到其他 CAD 系统。

当前阶段作为内置模块运行，后续可抽离为插件。

资源有限 → 聚焦云CAD

优先开发顺序：

云CAD核心（渲染核心 + DXF解析 + egui工具UI）

基础命令系统（直线、圆、偏移、镜像、旋转）

参数化模块（作为独立 crate，但延后开发）

先保证云CAD能流畅打开大图纸、支持常用命令，再逐步扩展。

🏗️ 改进后的模块划分
模块	类型	独立运行	当前优先级	未来扩展
cad-core-types	库	✅	高	公共数据结构
cad-renderer	库/可执行	✅	高	wgpu 渲染核心，支持 egui
cad-parser	库	✅	高	DXF/DWG 解析
cad-commands	库	✅	中	CAD 命令系统（偏移、镜像等）
cad-arch-plugin	库	✅	低	参数化房屋生成器，插件化接口
cad-app-desktop	可执行	✅	高	桌面端主应用
cad-app-web	可执行	✅	高	WebAssembly 云CAD
🔄 模块通信与插件接口
核心通信：仍采用 channel（异步消息），保证解耦。

插件接口：

插件只需实现 ParametricGenerator trait。

主应用通过 dyn ParametricGenerator 调用，未来可替换为动态库加载（cdylib）。

效率保证：

插件生成的几何数据直接是 GeometryData，无需额外转换。

渲染核心只消费 GeometryData，不关心来源。

🚀 开发路线图（优化版）
阶段 1：云CAD MVP（高优先级）
目标：能打开 DXF，流畅渲染，支持缩放/平移/选择。

模块：cad-core-types + cad-renderer + cad-parser + cad-app-desktop/web

时间：2–3 周

阶段 2：基础命令系统
目标：实现常用 CAD 命令（直线、圆、偏移、镜像、旋转）。

模块：cad-commands

时间：2–3 周

阶段 3：参数化建筑模块（低优先级）
目标：输入房屋参数 → 生成施工图。

模块：cad-arch-plugin

时间：云CAD稳定后再投入

✅ 改进总结
模块化工程：每个模块独立 crate，可单独运行/测试，不影响效率。

插件化潜力：建筑设计模块作为插件式 crate，未来可独立安装到其他 CAD。

资源聚焦：优先完成云CAD核心，其他模块延后，保证有限资源用在关键目标。