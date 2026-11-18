# Hy-CAD 许可证说明

## 开源部分 (Open Source)

本仓库中截至 **2025年12月6日** 的所有代码采用双许可证发布：

- **MIT License** - 见 [LICENSE-MIT](LICENSE-MIT)
- **Apache License 2.0** - 见 [LICENSE-APACHE](LICENSE-APACHE)

您可以根据自己的需要选择其中任一许可证使用。

### 这意味着什么？

✅ 您可以自由地：
- 商业使用
- 修改代码
- 分发代码
- 私有使用
- 将代码用于闭源项目

⚠️ 您需要：
- 保留版权声明和许可证文本
- （Apache-2.0）声明对原始代码的修改

### 开源模块

以下模块采用 MIT/Apache-2.0 双许可：

- `hycad-core-types` - 核心类型定义
- `hycad-core` - GPU 渲染引擎
- `hycad-parser` - DXF 文件解析器
- `hycad-runtime` - 共享文档与命令运行时
- `hycad-ui-egui` - egui 用户界面
- `hycad-plugin-api` - 插件 API
- `hycad-app-cloud` - 云端 Web 应用
- `hycad-app-desktop` - 桌面应用
- `dev-server` - 开发服务器

## 闭源/商业部分 (Proprietary)

**2025年12月6日之后** 新增的以下功能模块将采用商业许可证：

- 企业级协作功能
- 高级 AI 辅助设计功能
- 专业行业插件（桥梁设计、建筑参数化等）
- 云服务后端
- 其他标注为 "Pro" 或 "Enterprise" 的功能

如需商业授权，请联系：[+86-18117167721]

## 贡献者协议

向本项目提交代码即表示您同意：
1. 您的贡献将采用与项目相同的双许可证（MIT/Apache-2.0）发布
2. 您拥有提交代码的合法权利

## 商标

"Hy-CAD" 名称和相关标识是 [Hy-CAD .Ltd] 的商标。
开源许可证不授予使用这些商标的权利。

## 第三方字体

- `hycad-core/assets/fonts/` 中嵌入的 Roboto、Noto Sans SC 与 Noto Sans
  Symbols2 字体采用 SIL Open Font License 1.1；具体文件、用途与 SHA-256
  由 `CAD_Compat_2026.json` 清单记录，许可证全文见同目录 `OFL-1.1.txt`。
- Web UI 的 Inter Variable 与 Noto Sans SC Variable 来自固定版本的
  Fontsource 包。字体仍采用各包随附的 SIL Open Font License 1.1，
  构建脚本自动把许可证对应的字体产物自托管到发布目录。
- 字体许可证独立于本项目代码的 MIT/Apache-2.0 双许可证。

## CADCraft 核心代码

`third-party/cadcraft` 的几何、文档、命令和 DXF 核心代码采用
MIT OR Apache-2.0。固定来源、所含库及本地改动记录见该目录的
[README](third-party/cadcraft/README.md)，原始许可证和 NOTICE 随源码保留。
HyCAD 的 DWG 解码器独立使用 `acadrust` 0.6.8，依赖源码保持原样并采用 MPL-2.0。
解码器随发行包附带该依赖的[许可证](third-party/acadrust/LICENSE)和[源码入口](third-party/acadrust/NOTICE)。

---

如有许可证相关问题，请提交 Issue 或联系维护者。
