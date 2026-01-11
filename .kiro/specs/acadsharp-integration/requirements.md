# Requirements Document

## Introduction

本文档定义了 ACadSharp 文件服务集成的需求，该服务将为 Hy-CAD 云端应用提供 DWG 文件读写能力。ACadSharp 是一个 MIT 协议的 C# 开源库，支持 DWG (R13-R2018+) 和 DXF 文件的完整读写。通过独立微服务架构，将 ACadSharp 的能力暴露给 Hy-CAD 前端，实现云端 CAD 的 DWG 文件支持。

服务采用 .NET 10 (2025 年 11 月 LTS) 构建，充分利用其最新特性：Native AOT、Minimal APIs、内置 OpenAPI 支持、改进的性能和云原生能力。

## Glossary

- **ACadSharp_Service**: 基于 .NET 10 的独立微服务，封装 ACadSharp 库提供 RESTful API，采用 Minimal APIs + Native AOT 架构
- **Hy-CAD_Cloud**: 基于 Rust/WASM 的云端 CAD 应用前端
- **DWG**: AutoCAD 原生二进制图形文件格式
- **DXF**: AutoCAD 图形交换格式（文本/二进制）
- **HyCadJson**: Hy-CAD 内部使用的 JSON 数据格式，与 hycad-core-types 中的 Entity 结构对应
- **Conversion_Engine**: 负责 ACadSharp 对象与 HyCadJson 之间双向转换的模块，使用 System.Text.Json source generators
- **API_Gateway**: 统一的 API 入口，处理认证、限流、路由，基于 YARP 或 .NET Aspire
- **Streaming_Upload**: 支持大文件分块上传的机制，使用 IAsyncEnumerable 流式处理
- **Job_Queue**: 异步任务队列，处理耗时的文件转换任务，基于 .NET 10 内置 BackgroundService 或 Aspire 集成
- **Native_AOT**: .NET 10 原生 AOT 编译，实现毫秒级冷启动和更小的内存占用
- **Aspire**: .NET Aspire 云原生应用编排框架，简化分布式应用开发和部署

## Requirements

### Requirement 1: DWG 文件读取

**User Story:** As a Hy-CAD 用户, I want to 上传并打开 DWG 文件, so that 我可以在云端查看和编辑 AutoCAD 原生格式的图纸。

#### Acceptance Criteria

1. WHEN 用户上传一个有效的 DWG 文件 (R13-R2018+) THEN THE ACadSharp_Service SHALL 解析文件并返回 HyCadJson 格式的图形数据
2. WHEN 用户上传一个损坏或不支持版本的 DWG 文件 THEN THE ACadSharp_Service SHALL 返回包含错误代码和描述的错误响应
3. WHEN DWG 文件大小超过 100MB THEN THE ACadSharp_Service SHALL 支持 Streaming_Upload 分块上传
4. WHEN DWG 文件包含外部参照 (XREF) THEN THE ACadSharp_Service SHALL 在响应中标记未解析的外部参照列表
5. WHEN 解析 DWG 文件时 THEN THE ACadSharp_Service SHALL 提取所有图层信息并映射到 Hy-CAD Layer 结构
6. WHEN 解析 DWG 文件时 THEN THE ACadSharp_Service SHALL 提取所有块定义并映射到 Hy-CAD BlockDefinition 结构
7. WHEN 解析 DWG 文件时 THEN THE ACadSharp_Service SHALL 提取所有标注样式并映射到 Hy-CAD DimensionStyle 结构

### Requirement 2: DWG 文件写入

**User Story:** As a Hy-CAD 用户, I want to 将我的图纸保存为 DWG 格式, so that 我可以与使用 AutoCAD 的同事共享文件。

#### Acceptance Criteria

1. WHEN 用户请求导出 DWG 文件 THEN THE ACadSharp_Service SHALL 接收 HyCadJson 数据并生成有效的 DWG 文件
2. WHEN 导出 DWG 文件时 THEN THE ACadSharp_Service SHALL 支持指定目标 DWG 版本 (AC1015-AC1032)
3. WHEN HyCadJson 包含不支持的实体类型 THEN THE ACadSharp_Service SHALL 跳过该实体并在响应中返回警告列表
4. WHEN 导出完成 THEN THE ACadSharp_Service SHALL 返回可下载的文件 URL 或直接返回文件流
5. WHEN 导出的图纸包含中文文本 THEN THE ACadSharp_Service SHALL 正确处理字体映射以确保文本可读

### Requirement 3: DXF 文件读取

**User Story:** As a Hy-CAD 用户, I want to 通过 ACadSharp 服务读取 DXF 文件, so that 我可以获得比现有 Rust dxf crate 更完整的 DXF 支持。

#### Acceptance Criteria

1. WHEN 用户上传一个有效的 DXF 文件 THEN THE ACadSharp_Service SHALL 解析文件并返回 HyCadJson 格式的图形数据
2. WHEN DXF 文件包含 Hy-CAD 现有解析器不支持的实体 THEN THE ACadSharp_Service SHALL 尝试解析并转换这些实体
3. WHEN 解析 DXF 文件时 THEN THE ACadSharp_Service SHALL 保留所有扩展数据 (XDATA) 以便后续导出

### Requirement 4: DXF 文件写入

**User Story:** As a Hy-CAD 用户, I want to 将图纸导出为 DXF 格式, so that 我可以与其他 CAD 软件交换数据。

#### Acceptance Criteria

1. WHEN 用户请求导出 DXF 文件 THEN THE ACadSharp_Service SHALL 接收 HyCadJson 数据并生成有效的 DXF 文件
2. WHEN 导出 DXF 文件时 THEN THE ACadSharp_Service SHALL 支持指定 ASCII 或 Binary 格式
3. WHEN 导出 DXF 文件时 THEN THE ACadSharp_Service SHALL 支持指定目标 DXF 版本

### Requirement 5: 实体类型映射

**User Story:** As a 开发者, I want to 确保 ACadSharp 实体与 Hy-CAD 实体之间的准确映射, so that 文件转换不会丢失关键信息。

#### Acceptance Criteria

1. THE Conversion_Engine SHALL 支持以下实体类型的双向转换: Line, Circle, Arc, Polyline, Ellipse, Text, MText, Point, Spline, Hatch, Dimension, Insert, Solid, Leader
2. WHEN 转换 Polyline 实体时 THEN THE Conversion_Engine SHALL 正确处理 bulge 值以保留弧段信息
3. WHEN 转换 Spline 实体时 THEN THE Conversion_Engine SHALL 保留控制点、节点向量和权重信息
4. WHEN 转换 Hatch 实体时 THEN THE Conversion_Engine SHALL 保留边界路径、图案名称、角度和比例
5. WHEN 转换 Dimension 实体时 THEN THE Conversion_Engine SHALL 保留定义点、测量值和标注样式引用
6. FOR ALL 支持的实体类型, 从 HyCadJson 导出再导入 SHALL 产生等效的实体数据 (round-trip property)

### Requirement 6: API 设计 (.NET 10 + 2025 最佳实践)

**User Story:** As a 前端开发者, I want to 通过现代化的 RESTful API 与 ACadSharp 服务交互, so that 集成简单且符合行业标准。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 使用 .NET 10 Minimal APIs 构建，支持 Native AOT 编译
2. THE ACadSharp_Service SHALL 使用 .NET 10 内置 OpenAPI 支持 (Microsoft.AspNetCore.OpenApi) 自动生成 OpenAPI 3.1 文档
3. THE ACadSharp_Service SHALL 使用 Problem Details (RFC 9457) 格式返回错误响应，利用 .NET 10 内置 IProblemDetailsService
4. THE ACadSharp_Service SHALL 支持 API 版本控制 (URL path versioning: /api/v1/)，使用 Asp.Versioning.Http
5. THE ACadSharp_Service SHALL 实现请求追踪，集成 .NET 10 内置 Activity 和 W3C Trace Context
6. THE ACadSharp_Service SHALL 支持 CORS 以允许浏览器直接调用
7. WHEN 处理大文件时 THEN THE ACadSharp_Service SHALL 支持异步任务模式 (返回 202 Accepted + 任务状态轮询)
8. THE ACadSharp_Service SHALL 实现健康检查端点 (/health, /ready)，使用 .NET 10 内置 HealthChecks
9. THE ACadSharp_Service SHALL 使用 System.Text.Json source generators 实现高性能 JSON 序列化

### Requirement 7: 性能与可扩展性 (.NET 10 优化)

**User Story:** As a 系统管理员, I want to 服务能够处理高并发请求, so that 多用户同时使用时系统保持响应。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 在 5 秒内完成 10MB 以下 DWG 文件的解析
2. THE ACadSharp_Service SHALL 支持水平扩展 (无状态设计)
3. WHEN 文件转换任务超过 30 秒 THEN THE ACadSharp_Service SHALL 将任务放入 Job_Queue 异步处理
4. THE ACadSharp_Service SHALL 实现请求限流 (Rate Limiting)，使用 .NET 10 内置 RateLimiter 中间件
5. THE ACadSharp_Service SHALL 支持 gzip/brotli 压缩响应，使用 .NET 10 内置 ResponseCompression
6. THE ACadSharp_Service SHALL 使用 Native AOT 编译以实现 <100ms 冷启动时间
7. THE ACadSharp_Service SHALL 使用 IAsyncEnumerable 流式处理大文件以减少内存占用
8. THE ACadSharp_Service SHALL 利用 .NET 10 改进的 GC (DATAS) 优化高吞吐场景

### Requirement 8: 安全性

**User Story:** As a 安全工程师, I want to 确保服务安全可靠, so that 用户数据得到保护。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 支持 JWT Bearer Token 认证
2. THE ACadSharp_Service SHALL 验证上传文件的 MIME 类型和文件头
3. THE ACadSharp_Service SHALL 限制单个文件上传大小 (默认 200MB)
4. THE ACadSharp_Service SHALL 在处理完成后自动清理临时文件
5. WHEN 检测到恶意文件或异常请求 THEN THE ACadSharp_Service SHALL 记录安全日志并拒绝请求
6. THE ACadSharp_Service SHALL 支持 HTTPS (TLS 1.3)

### Requirement 9: 可观测性 (.NET 10 + OpenTelemetry)

**User Story:** As a 运维工程师, I want to 监控服务运行状态, so that 我可以及时发现和解决问题。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 使用 .NET 10 内置 ILogger 输出结构化日志 (JSON 格式)
2. THE ACadSharp_Service SHALL 使用 .NET 10 内置 Metrics API 暴露 Prometheus/OTLP 格式的指标
3. THE ACadSharp_Service SHALL 使用 .NET 10 内置 Activity API 支持 OpenTelemetry 分布式追踪
4. WHEN 文件转换失败 THEN THE ACadSharp_Service SHALL 记录详细的错误上下文
5. THE ACadSharp_Service SHALL 支持 .NET Aspire Dashboard 进行本地开发调试
6. THE ACadSharp_Service SHALL 暴露 /metrics 端点，兼容 Prometheus scrape

### Requirement 10: 部署与运维 (.NET 10 云原生)

**User Story:** As a DevOps 工程师, I want to 轻松部署和管理服务, so that 我可以快速迭代和扩展。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 提供基于 .NET 10 chiseled Ubuntu 镜像的 Docker 容器 (<50MB)
2. THE ACadSharp_Service SHALL 支持通过环境变量配置所有运行时参数
3. THE ACadSharp_Service SHALL 提供 .NET Aspire AppHost 项目用于本地开发编排
4. THE ACadSharp_Service SHALL 提供 Kubernetes Helm Chart 或 Kustomize 配置
5. THE ACadSharp_Service SHALL 支持优雅关闭 (graceful shutdown)，使用 IHostApplicationLifetime
6. THE ACadSharp_Service SHALL 支持 Native AOT 单文件发布，无需安装 .NET 运行时
7. THE ACadSharp_Service SHALL 提供 GitHub Actions CI/CD 工作流模板

### Requirement 11: .NET Aspire 集成 (可选)

**User Story:** As a 开发者, I want to 使用 .NET Aspire 简化分布式应用开发, so that 我可以更快地构建和调试云原生应用。

#### Acceptance Criteria

1. THE ACadSharp_Service SHALL 可选集成 .NET Aspire 进行服务编排
2. WHEN 使用 Aspire 时 THEN THE ACadSharp_Service SHALL 自动配置 Redis 缓存用于任务队列
3. WHEN 使用 Aspire 时 THEN THE ACadSharp_Service SHALL 自动配置 OpenTelemetry 导出
4. THE ACadSharp_Service SHALL 支持 Aspire Dashboard 进行本地可观测性调试
