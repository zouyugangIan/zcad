# Implementation Tasks: ACadSharp Integration Service

本文档定义了 ACadSharp 集成服务的实现任务列表。所有任务均为必须完成项。

## Phase 1: 项目基础设施 (Foundation)

### Task 1.1: 创建 .NET 10 项目结构
- [ ] 在 `zcad/acadsharp-service/` 创建解决方案
- [ ] 创建 `src/AcadSharpService/` 主项目 (Minimal APIs + Native AOT)
- [ ] 创建 `tests/AcadSharpService.UnitTests/` 单元测试项目
- [ ] 创建 `tests/AcadSharpService.IntegrationTests/` 集成测试项目
- [ ] 创建 `tests/AcadSharpService.PropertyTests/` 属性测试项目 (FsCheck)
- [ ] 配置 `Directory.Build.props` 和 `Directory.Packages.props` 中央包管理
- [ ] 配置 Native AOT 编译选项

**验收标准:**
- `dotnet build` 成功
- `dotnet publish -c Release -r linux-x64 --self-contained -p:PublishAot=true` 成功
- 项目结构符合 design.md 定义

### Task 1.2: 配置 NuGet 依赖
- [ ] 添加 ACadSharp NuGet 包引用
- [ ] 添加 Google.Protobuf 和 Grpc.Tools
- [ ] 添加 ASP.NET Core OpenAPI 支持
- [ ] 添加 OpenTelemetry 可观测性包
- [ ] 添加测试框架 (xUnit, FsCheck, FluentAssertions)
- [ ] 验证所有包与 Native AOT 兼容

**验收标准:**
- 所有依赖正确解析
- Native AOT 编译无警告

### Task 1.3: 配置 Protobuf 代码生成
- [ ] 在 `proto/hycad_cad.proto` 创建 CAD 文档 Protobuf 定义
- [ ] 配置 .csproj 引用 proto 文件
- [ ] 验证 Protobuf 代码生成正确
- [ ] 创建 Protobuf 与 C# 模型的映射扩展方法

**验收标准:**
- `dotnet build` 自动生成 Protobuf C# 代码
- 生成的代码可在项目中使用


## Phase 2: 数据模型 (Data Models)

### Task 2.1: 创建 HyCad 数据模型
- [ ] 创建 `Models/HyCadDocument.cs` 文档模型
- [ ] 创建 `Models/HyCadEntity.cs` 实体基类 (多态 JSON 支持)
- [ ] 创建所有实体类型: Line, Circle, Arc, Polyline, Ellipse, Text, MText, Point, Spline, Hatch, Dimension, Insert, Solid, Leader
- [ ] 创建 `Models/HyCadLayer.cs` 图层模型
- [ ] 创建 `Models/HyCadBlock.cs` 块定义模型
- [ ] 创建 `Models/HyCadDimensionStyle.cs` 标注样式模型
- [ ] 创建支持类型: HyCadPoint2D, HyCadLineStyle, HyCadColor, HyCadLineweight

**验收标准:**
- 所有模型支持 JSON 多态序列化 (`[JsonPolymorphic]`)
- 所有模型使用 `required` 和 `init` 确保不可变性
- 单元测试验证序列化/反序列化正确

### Task 2.2: 创建 JSON Source Generator Context
- [ ] 创建 `Json/HyCadJsonContext.cs` source generator 上下文
- [ ] 配置所有模型类型的 JSON 序列化
- [ ] 创建自定义 JsonConverter (如需要)
- [ ] 验证 Native AOT 兼容性

**验收标准:**
- JSON 序列化使用 source generator (无反射)
- Native AOT 编译成功
- 性能测试通过

### Task 2.3: 创建 API 请求/响应模型
- [ ] 创建 `Models/ConversionRequest.cs` 和 `ConversionResponse.cs`
- [ ] 创建 `Models/ExportRequest.cs` 和 `ExportResponse.cs`
- [ ] 创建 `Models/JobStatus.cs` 任务状态模型
- [ ] 创建 `Models/ProblemDetails.cs` 错误响应模型 (RFC 9457)

**验收标准:**
- 所有模型符合 design.md API 规范
- 支持 Protobuf 和 JSON 双格式

## Phase 3: 实体转换器 (Entity Converters)

### Task 3.1: 创建转换器基础设施
- [ ] 创建 `Converters/IEntityConverter.cs` 接口
- [ ] 创建 `Converters/EntityConverterFactory.cs` 工厂类
- [ ] 创建 `Converters/ConversionContext.cs` 转换上下文
- [ ] 实现转换器自动注册 (DI)

**验收标准:**
- 工厂可根据实体类型返回正确的转换器
- 支持双向转换 (ACadSharp ↔ HyCad)

### Task 3.2: 实现基础几何实体转换器
- [ ] `LineConverter.cs` - 直线转换
- [ ] `CircleConverter.cs` - 圆转换
- [ ] `ArcConverter.cs` - 圆弧转换
- [ ] `PointConverter.cs` - 点转换
- [ ] `EllipseConverter.cs` - 椭圆转换

**验收标准:**
- 双向转换正确
- 属性测试验证 round-trip 一致性
- 单元测试覆盖边界情况

### Task 3.3: 实现复杂几何实体转换器
- [ ] `PolylineConverter.cs` - 多段线转换 (含 bulge 处理)
- [ ] `SplineConverter.cs` - 样条曲线转换 (控制点、节点、权重)
- [ ] `SolidConverter.cs` - 实体填充转换

**验收标准:**
- Polyline bulge 值正确保留
- Spline 控制点、节点向量、权重正确保留
- 属性测试验证几何精度


### Task 3.4: 实现文本实体转换器
- [ ] `TextConverter.cs` - 单行文本转换
- [ ] `MTextConverter.cs` - 多行文本转换 (含格式代码)
- [ ] 实现字体映射逻辑 (CAD 字体 → 系统字体)
- [ ] 处理中文文本编码

**验收标准:**
- 文本内容正确保留
- 中文文本无乱码
- 字体映射合理

### Task 3.5: 实现填充实体转换器
- [ ] `HatchConverter.cs` - 填充转换
- [ ] 实现边界路径转换 (Polyline/Circle/Ellipse 边界)
- [ ] 实现图案属性转换 (名称、角度、比例)
- [ ] 处理实体填充 (Solid Fill)

**验收标准:**
- 边界路径完整保留
- 图案属性正确
- 属性测试验证 round-trip

### Task 3.6: 实现标注实体转换器
- [ ] `DimensionConverter.cs` - 标注转换 (所有类型)
- [ ] 支持 Linear, Aligned, Angular, Radial, Diameter, Ordinate 标注
- [ ] 实现定义点转换
- [ ] 实现标注样式引用

**验收标准:**
- 所有标注类型正确转换
- 测量值正确保留
- 标注样式引用正确

### Task 3.7: 实现块引用转换器
- [ ] `InsertConverter.cs` - 块引用转换
- [ ] 实现变换矩阵转换 (位置、旋转、缩放)
- [ ] 处理嵌套块引用
- [ ] `LeaderConverter.cs` - 引线转换

**验收标准:**
- 块引用位置、旋转、缩放正确
- 嵌套块正确处理
- 引线路径和箭头正确

### Task 3.8: 实现图层和块定义转换
- [ ] `LayerConverter.cs` - 图层转换
- [ ] `BlockConverter.cs` - 块定义转换
- [ ] `DimensionStyleConverter.cs` - 标注样式转换
- [ ] 实现颜色转换 (ACI/RGB/ByLayer/ByBlock)
- [ ] 实现线宽转换

**验收标准:**
- 图层属性完整保留
- 块定义内实体正确转换
- 标注样式参数正确

## Phase 4: 核心服务 (Core Services)

### Task 4.1: 实现 DWG 解析服务
- [ ] 创建 `Services/IDwgParserService.cs` 接口
- [ ] 创建 `Services/DwgParserService.cs` 实现
- [ ] 实现同步解析方法 `ParseAsync`
- [ ] 实现流式解析方法 `ParseStreamingAsync` (IAsyncEnumerable)
- [ ] 实现外部参照 (XREF) 检测和报告

**验收标准:**
- 成功解析 R13-R2018+ DWG 文件
- 流式解析减少内存占用
- 外部参照正确报告

### Task 4.2: 实现 DXF 解析服务
- [ ] 创建 `Services/IDxfParserService.cs` 接口
- [ ] 创建 `Services/DxfParserService.cs` 实现
- [ ] 支持 ASCII 和 Binary DXF
- [ ] 保留扩展数据 (XDATA)

**验收标准:**
- 成功解析各版本 DXF 文件
- XDATA 正确保留


### Task 4.3: 实现导出服务
- [ ] 创建 `Services/IExportService.cs` 接口
- [ ] 创建 `Services/ExportService.cs` 实现
- [ ] 实现 `ExportToDwgAsync` 方法
- [ ] 实现 `ExportToDxfAsync` 方法
- [ ] 支持目标版本选择 (AC1015-AC1032)
- [ ] 支持 DXF ASCII/Binary 格式选择

**验收标准:**
- 导出的文件可被 AutoCAD 打开
- 版本选择正确生效
- 不支持的实体生成警告

### Task 4.4: 实现任务队列服务
- [ ] 创建 `Services/IJobQueueService.cs` 接口
- [ ] 创建 `Services/JobQueueService.cs` 实现 (内存队列)
- [ ] 实现 `EnqueueAsync` 方法
- [ ] 实现 `GetStatusAsync` 方法
- [ ] 实现 `CancelAsync` 方法
- [ ] 创建 `BackgroundJobProcessor` 后台服务

**验收标准:**
- 大文件自动进入异步队列
- 任务状态可查询
- 任务可取消

### Task 4.5: 实现文件验证服务
- [ ] 创建 `Services/IFileValidationService.cs` 接口
- [ ] 创建 `Services/FileValidationService.cs` 实现
- [ ] 验证文件 MIME 类型
- [ ] 验证文件头 (magic bytes)
- [ ] 验证文件大小限制

**验收标准:**
- 拒绝无效文件格式
- 拒绝超大文件
- 返回明确错误信息

## Phase 5: API 端点 (API Endpoints)

### Task 5.1: 实现转换端点
- [ ] 创建 `Endpoints/ConvertEndpoints.cs`
- [ ] 实现 `POST /api/v1/convert/dwg` 端点
- [ ] 实现 `POST /api/v1/convert/dxf` 端点
- [ ] 支持 multipart/form-data 文件上传
- [ ] 支持 Protobuf 和 JSON 响应格式

**验收标准:**
- 文件上传成功
- 响应格式根据 Accept header 选择
- 错误返回 Problem Details 格式

### Task 5.2: 实现导出端点
- [ ] 创建 `Endpoints/ExportEndpoints.cs`
- [ ] 实现 `POST /api/v1/export/dwg` 端点
- [ ] 实现 `POST /api/v1/export/dxf` 端点
- [ ] 支持同步返回文件流
- [ ] 支持异步返回任务 ID (大文件)

**验收标准:**
- 小文件同步返回
- 大文件返回 202 + Job ID
- 文件下载正确

### Task 5.3: 实现任务端点
- [ ] 创建 `Endpoints/JobEndpoints.cs`
- [ ] 实现 `GET /api/v1/jobs/{jobId}` 端点
- [ ] 实现 `DELETE /api/v1/jobs/{jobId}` 端点
- [ ] 实现任务完成后的文件下载

**验收标准:**
- 任务状态正确返回
- 任务可取消
- 完成后可下载文件

### Task 5.4: 实现健康检查端点
- [ ] 创建 `Endpoints/HealthEndpoints.cs`
- [ ] 实现 `GET /health` 端点 (存活检查)
- [ ] 实现 `GET /ready` 端点 (就绪检查)
- [ ] 实现 `GET /metrics` 端点 (Prometheus 格式)

**验收标准:**
- 健康检查返回正确状态
- Prometheus 可抓取指标


## Phase 6: 中间件和基础设施 (Middleware & Infrastructure)

### Task 6.1: 实现异常处理中间件
- [ ] 创建 `Middleware/ExceptionHandlingMiddleware.cs`
- [ ] 实现 RFC 9457 Problem Details 响应
- [ ] 处理所有已知异常类型
- [ ] 记录异常日志

**验收标准:**
- 所有异常返回 Problem Details 格式
- 异常被正确记录
- 不泄露敏感信息

### Task 6.2: 实现请求日志中间件
- [ ] 创建 `Middleware/RequestLoggingMiddleware.cs`
- [ ] 记录请求开始/结束
- [ ] 记录请求耗时
- [ ] 集成 W3C Trace Context

**验收标准:**
- 所有请求被记录
- 日志包含 Trace ID
- 结构化 JSON 日志格式

### Task 6.3: 实现文件验证中间件
- [ ] 创建 `Middleware/FileValidationMiddleware.cs`
- [ ] 验证上传文件大小
- [ ] 验证文件类型
- [ ] 拒绝恶意文件

**验收标准:**
- 超大文件被拒绝
- 无效文件类型被拒绝
- 返回明确错误信息

### Task 6.4: 配置限流中间件
- [ ] 使用 .NET 10 内置 RateLimiter
- [ ] 配置固定窗口限流策略
- [ ] 配置滑动窗口限流策略
- [ ] 返回 429 Too Many Requests

**验收标准:**
- 超限请求被拒绝
- 返回 Retry-After header
- 限流策略可配置

### Task 6.5: 配置 CORS
- [ ] 配置允许的源
- [ ] 配置允许的方法和头
- [ ] 支持预检请求

**验收标准:**
- 浏览器可直接调用 API
- CORS 策略可配置

### Task 6.6: 配置 OpenTelemetry
- [ ] 配置分布式追踪
- [ ] 配置指标收集
- [ ] 配置 OTLP 导出器
- [ ] 配置 Prometheus 导出器

**验收标准:**
- 追踪数据正确导出
- 指标可被 Prometheus 抓取
- Aspire Dashboard 可查看

### Task 6.7: 配置 OpenAPI 文档
- [ ] 使用 .NET 10 内置 OpenAPI 支持
- [ ] 配置 Scalar UI
- [ ] 添加 API 描述和示例
- [ ] 配置 API 版本控制

**验收标准:**
- `/openapi/v1.json` 返回规范
- Scalar UI 可访问
- 文档完整准确

## Phase 7: 测试 (Testing)

### Task 7.1: 编写单元测试
- [ ] 为所有转换器编写单元测试
- [ ] 为所有服务编写单元测试
- [ ] 为所有模型编写序列化测试
- [ ] 测试覆盖率 > 80%

**验收标准:**
- 所有测试通过
- 覆盖率达标
- 边界情况被覆盖

### Task 7.2: 编写属性测试 (FsCheck)
- [ ] 实现 Round-Trip Consistency 属性测试
- [ ] 实现 Entity Data Preservation 属性测试
- [ ] 实现 Invalid Input Handling 属性测试
- [ ] 创建实体生成器 (Arbitrary)

**验收标准:**
- 所有属性测试通过 (100 次迭代)
- 生成器覆盖所有实体类型
- 发现的问题被修复


### Task 7.3: 编写集成测试
- [ ] 测试完整的文件转换流程
- [ ] 测试异步任务流程
- [ ] 测试错误处理流程
- [ ] 使用 WebApplicationFactory 测试 API

**验收标准:**
- 所有集成测试通过
- 覆盖主要使用场景
- 测试隔离良好

### Task 7.4: 准备测试文件集
- [ ] 收集各版本 DWG 测试文件 (R2000-R2018)
- [ ] 收集各类型实体测试文件
- [ ] 准备损坏/无效文件用于错误测试
- [ ] 准备大文件用于性能测试

**验收标准:**
- 测试文件覆盖所有支持版本
- 测试文件覆盖所有实体类型
- 文件组织清晰

## Phase 8: 部署配置 (Deployment)

### Task 8.1: 创建 Dockerfile
- [ ] 创建 `Dockerfile` (标准构建)
- [ ] 创建 `Dockerfile.aot` (Native AOT 构建)
- [ ] 使用 chiseled Ubuntu 基础镜像
- [ ] 配置健康检查
- [ ] 优化镜像大小 (<50MB)

**验收标准:**
- Docker 镜像构建成功
- Native AOT 镜像 <50MB
- 健康检查正常工作

### Task 8.2: 创建 Docker Compose 配置
- [ ] 创建 `docker-compose.yml`
- [ ] 配置服务端口映射
- [ ] 配置环境变量
- [ ] 可选配置 Redis 缓存

**验收标准:**
- `docker-compose up` 成功启动服务
- 服务可正常访问

### Task 8.3: 创建 Kubernetes 配置
- [ ] 创建 `k8s/deployment.yaml`
- [ ] 创建 `k8s/service.yaml`
- [ ] 创建 `k8s/configmap.yaml`
- [ ] 配置资源限制和探针
- [ ] 配置水平自动扩展 (HPA)

**验收标准:**
- Kubernetes 部署成功
- 探针正常工作
- 自动扩展正常

### Task 8.4: 创建 CI/CD 工作流
- [ ] 创建 `.github/workflows/ci.yml` (构建和测试)
- [ ] 创建 `.github/workflows/release.yml` (发布镜像)
- [ ] 配置代码质量检查
- [ ] 配置安全扫描

**验收标准:**
- CI 流水线正常运行
- 测试失败阻止合并
- 镜像自动发布

### Task 8.5: 创建 .NET Aspire 配置 (可选)
- [ ] 创建 `AppHost/` 项目
- [ ] 配置服务编排
- [ ] 配置 Redis 集成
- [ ] 配置 OpenTelemetry 导出

**验收标准:**
- Aspire Dashboard 可访问
- 服务编排正常
- 可观测性数据可见

## Phase 9: Hy-CAD Cloud 集成 (Rust Client)

### Task 9.1: 创建 Rust HTTP 客户端
- [ ] 在 `hycad-app-cloud` 添加 ACadSharp 客户端模块
- [ ] 实现 `AcadSharpClient` 结构体
- [ ] 实现 `convert_dwg` 方法
- [ ] 实现 `export_dwg` 方法
- [ ] 支持 Protobuf 和 JSON 格式

**验收标准:**
- 客户端可调用 ACadSharp 服务
- 支持异步操作
- 错误处理完善

### Task 9.2: 实现 Protobuf 解析 (Rust)
- [ ] 在 `hycad-core-types` 添加 Protobuf 依赖
- [ ] 配置 `proto/hycad_cad.proto` 代码生成
- [ ] 实现 Protobuf 与 Rust Entity 的转换
- [ ] 验证与 .NET 服务的互操作性

**验收标准:**
- Rust 可解析 .NET 生成的 Protobuf
- 实体转换正确
- 性能优于 JSON

### Task 9.3: 集成到 Web UI
- [ ] 添加 DWG 文件上传支持
- [ ] 实现加载进度显示
- [ ] 实现错误提示
- [ ] 实现 DWG 导出功能

**验收标准:**
- 用户可上传 DWG 文件
- 加载进度可见
- 错误信息友好

### Task 9.4: 实现离线降级
- [ ] DXF 文件继续使用本地 Rust 解析器
- [ ] ACadSharp 服务不可用时显示提示
- [ ] 实现服务健康检查

**验收标准:**
- DXF 文件不依赖 ACadSharp 服务
- 服务不可用时优雅降级
- 用户体验不受影响

## Phase 10: 文档和发布 (Documentation & Release)

### Task 10.1: 编写 README 文档
- [ ] 编写 `acadsharp-service/README.md`
- [ ] 包含快速开始指南
- [ ] 包含 API 使用示例
- [ ] 包含部署说明

**验收标准:**
- 文档清晰完整
- 示例可运行
- 部署步骤可复现

### Task 10.2: 编写 API 文档
- [ ] 完善 OpenAPI 描述
- [ ] 添加请求/响应示例
- [ ] 添加错误码说明
- [ ] 生成 API 参考文档

**验收标准:**
- OpenAPI 规范完整
- 示例准确
- 文档可访问

### Task 10.3: 性能基准测试
- [ ] 测试不同大小文件的解析时间
- [ ] 测试并发请求处理能力
- [ ] 测试内存使用情况
- [ ] 记录性能基准数据

**验收标准:**
- 10MB 文件 <5s 解析
- 并发处理能力达标
- 内存使用合理

### Task 10.4: 安全审计
- [ ] 代码安全扫描
- [ ] 依赖漏洞检查
- [ ] 文件上传安全测试
- [ ] 修复发现的问题

**验收标准:**
- 无高危漏洞
- 依赖版本安全
- 文件验证有效

---

## 任务依赖关系

```
Phase 1 (基础设施)
    ↓
Phase 2 (数据模型)
    ↓
Phase 3 (实体转换器)
    ↓
Phase 4 (核心服务)
    ↓
Phase 5 (API 端点)
    ↓
Phase 6 (中间件)
    ↓
Phase 7 (测试) ←──────────────────┐
    ↓                              │
Phase 8 (部署) ←── 可并行 ──→ Phase 9 (Rust 集成)
    ↓                              │
Phase 10 (文档和发布) ←───────────┘
```

## 预估工时

| Phase | 任务数 | 预估工时 |
|-------|--------|----------|
| Phase 1: 基础设施 | 3 | 2-3 天 |
| Phase 2: 数据模型 | 3 | 2-3 天 |
| Phase 3: 实体转换器 | 8 | 5-7 天 |
| Phase 4: 核心服务 | 5 | 3-4 天 |
| Phase 5: API 端点 | 4 | 2-3 天 |
| Phase 6: 中间件 | 7 | 3-4 天 |
| Phase 7: 测试 | 4 | 4-5 天 |
| Phase 8: 部署 | 5 | 2-3 天 |
| Phase 9: Rust 集成 | 4 | 3-4 天 |
| Phase 10: 文档发布 | 4 | 2-3 天 |
| **总计** | **47** | **28-39 天** |
