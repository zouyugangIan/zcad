# Design Document: ACadSharp Integration Service

## Overview

ACadSharp Integration Service 是一个基于 .NET 10 的高性能微服务，为 Hy-CAD 云端应用提供 DWG/DXF 文件读写能力。服务采用 Native AOT 编译、Minimal APIs 架构，并可选集成 .NET Aspire 进行云原生编排。

### 核心设计原则

1. **高性能优先** - Native AOT 编译，<100ms 冷启动，流式处理大文件
2. **云原生** - 无状态设计，容器化部署，水平扩展
3. **类型安全** - System.Text.Json source generators，编译时验证
4. **可观测性** - 内置 OpenTelemetry，结构化日志，Prometheus 指标

## Architecture

### 系统架构图

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           用户浏览器                                      │
│  ┌───────────────────────────────────────────────────────────────────┐  │
│  │                    Hy-CAD Cloud (Rust/WASM)                        │  │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐   │  │
│  │  │ DXF Parser  │  │  Renderer   │  │  ACadSharp Client       │   │  │
│  │  │ (Rust)      │  │  (WebGPU)   │  │  (fetch API)            │   │  │
│  │  └─────────────┘  └─────────────┘  └───────────┬─────────────┘   │  │
│  └────────────────────────────────────────────────┼─────────────────┘  │
└───────────────────────────────────────────────────┼─────────────────────┘
                                                    │ HTTPS
                                                    ▼
┌─────────────────────────────────────────────────────────────────────────┐
│                        API Gateway / Load Balancer                       │
│                    (Nginx / AWS ALB / Azure Front Door)                  │
└───────────────────────────────────────────────────┬─────────────────────┘
                                                    │
                    ┌───────────────────────────────┼───────────────────┐
                    │                               │                   │
                    ▼                               ▼                   ▼
┌───────────────────────────┐  ┌───────────────────────────┐  ┌─────────────┐
│  ACadSharp Service        │  │  ACadSharp Service        │  │    ...      │
│  Instance 1               │  │  Instance 2               │  │  (Scale)    │
│  (.NET 10 Native AOT)     │  │  (.NET 10 Native AOT)     │  │             │
└───────────────────────────┘  └───────────────────────────┘  └─────────────┘
            │                              │
            └──────────────┬───────────────┘
                           ▼
              ┌─────────────────────────┐
              │     Redis (可选)         │
              │  - 任务队列              │
              │  - 转换结果缓存          │
              └─────────────────────────┘
```

### 项目目录结构

```
zcad/
├── acadsharp-service/                     # ACadSharp .NET 10 服务 (已存在)
│   ├── src/
│   │   └── AcadSharpService/              # 主项目
│   │       ├── Program.cs                 # 入口点 + Minimal APIs
│   │       ├── AcadSharpService.csproj
│   │       ├── appsettings.json
│   │       ├── appsettings.Development.json
│   │       │
│   │       ├── Endpoints/                 # API 端点定义
│   │       │   ├── ConvertEndpoints.cs
│   │       │   ├── ExportEndpoints.cs
│   │       │   ├── HealthEndpoints.cs
│   │       │   └── JobEndpoints.cs
│   │       │
│   │       ├── Services/                  # 业务逻辑
│   │       │   ├── IDwgParserService.cs
│   │       │   ├── DwgParserService.cs
│   │       │   ├── IDxfParserService.cs
│   │       │   ├── DxfParserService.cs
│   │       │   ├── IExportService.cs
│   │       │   ├── ExportService.cs
│   │       │   ├── IJobQueueService.cs
│   │       │   └── JobQueueService.cs
│   │       │
│   │       ├── Converters/                # 实体转换器
│   │       │   ├── IEntityConverter.cs
│   │       │   ├── EntityConverterFactory.cs
│   │       │   ├── LineConverter.cs
│   │       │   ├── CircleConverter.cs
│   │       │   ├── ArcConverter.cs
│   │       │   ├── PolylineConverter.cs
│   │       │   ├── SplineConverter.cs
│   │       │   ├── HatchConverter.cs
│   │       │   ├── DimensionConverter.cs
│   │       │   ├── TextConverter.cs
│   │       │   ├── InsertConverter.cs
│   │       │   └── ...
│   │       │
│   │       ├── Models/                    # 数据模型
│   │       │   ├── HyCadDocument.cs
│   │       │   ├── HyCadEntity.cs
│   │       │   ├── HyCadLayer.cs
│   │       │   ├── HyCadBlock.cs
│   │       │   ├── ConversionRequest.cs
│   │       │   ├── ConversionResponse.cs
│   │       │   ├── ExportRequest.cs
│   │       │   ├── JobStatus.cs
│   │       │   └── ProblemDetails.cs
│   │       │
│   │       ├── Json/                      # JSON 序列化
│   │       │   ├── HyCadJsonContext.cs    # Source generator context
│   │       │   └── JsonConverters.cs
│   │       │
│   │       ├── Middleware/                # 中间件
│   │       │   ├── RequestLoggingMiddleware.cs
│   │       │   ├── ExceptionHandlingMiddleware.cs
│   │       │   └── FileValidationMiddleware.cs
│   │       │
│   │       └── Infrastructure/            # 基础设施
│   │           ├── ServiceCollectionExtensions.cs
│   │           ├── OpenTelemetryExtensions.cs
│   │           └── RateLimitingExtensions.cs
│   │
│   ├── tests/
│   │   ├── AcadSharpService.UnitTests/
│   │   │   ├── Converters/
│   │   │   └── Services/
│   │   ├── AcadSharpService.IntegrationTests/
│   │   └── AcadSharpService.PropertyTests/    # 属性测试 (FsCheck)
│   │
│   ├── AcadSharpService.sln
│   ├── Directory.Build.props
│   ├── Directory.Packages.props           # 中央包管理
│   ├── Dockerfile
│   ├── Dockerfile.aot                     # Native AOT 构建
│   ├── docker-compose.yml
│   ├── .dockerignore
│   └── README.md
│
├── hycad-core-types/                      # 现有 Rust 项目
├── hycad-app-cloud/
├── hycad-core/
└── ...
```

## Components and Interfaces

### 1. API 端点设计

#### 1.1 文件转换端点 (ConvertEndpoints.cs)

```csharp
// POST /api/v1/convert/dwg
// Content-Type: multipart/form-data
public record DwgConvertRequest(
    IFormFile File,
    bool IncludeXrefs = false,
    bool PreserveXData = true
);

public record ConversionResponse(
    string RequestId,
    HyCadDocument? Document,
    List<ConversionWarning> Warnings,
    ConversionMetadata Metadata
);

public record ConversionWarning(
    string Code,
    string Message,
    string? EntityHandle
);

public record ConversionMetadata(
    string SourceFormat,
    string SourceVersion,
    int EntityCount,
    int LayerCount,
    int BlockCount,
    TimeSpan ProcessingTime
);
```

#### 1.2 文件导出端点 (ExportEndpoints.cs)

```csharp
// POST /api/v1/export/dwg
// Content-Type: application/json
public record DwgExportRequest(
    HyCadDocument Document,
    DwgVersion TargetVersion = DwgVersion.AC1032,  // AutoCAD 2018
    bool CompressOutput = true
);

public record ExportResponse(
    string RequestId,
    string? DownloadUrl,           // 同步完成时返回
    string? JobId,                 // 异步任务时返回
    List<ExportWarning> Warnings
);

public enum DwgVersion
{
    AC1015 = 15,  // AutoCAD 2000
    AC1018 = 18,  // AutoCAD 2004
    AC1021 = 21,  // AutoCAD 2007
    AC1024 = 24,  // AutoCAD 2010
    AC1027 = 27,  // AutoCAD 2013
    AC1032 = 32   // AutoCAD 2018
}
```

#### 1.3 异步任务端点 (JobEndpoints.cs)

```csharp
// GET /api/v1/jobs/{jobId}
public record JobStatusResponse(
    string JobId,
    JobState State,
    int Progress,           // 0-100
    string? DownloadUrl,    // 完成时返回
    string? ErrorMessage,
    DateTimeOffset CreatedAt,
    DateTimeOffset? CompletedAt
);

public enum JobState
{
    Pending,
    Processing,
    Completed,
    Failed,
    Cancelled
}
```

### 2. 核心服务接口

#### 2.1 DWG 解析服务

```csharp
public interface IDwgParserService
{
    /// <summary>
    /// 解析 DWG 文件流并转换为 HyCadDocument
    /// </summary>
    Task<ConversionResult> ParseAsync(
        Stream dwgStream,
        DwgParseOptions options,
        CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 流式解析大文件，逐步返回实体
    /// </summary>
    IAsyncEnumerable<HyCadEntity> ParseStreamingAsync(
        Stream dwgStream,
        DwgParseOptions options,
        CancellationToken cancellationToken = default);
}

public record DwgParseOptions(
    bool IncludeXrefs = false,
    bool PreserveXData = true,
    bool ParseBlocks = true,
    bool ParseDimStyles = true
);

public record ConversionResult(
    HyCadDocument Document,
    List<ConversionWarning> Warnings,
    ConversionMetadata Metadata
);
```

#### 2.2 导出服务

```csharp
public interface IExportService
{
    Task<Stream> ExportToDwgAsync(
        HyCadDocument document,
        DwgExportOptions options,
        CancellationToken cancellationToken = default);
    
    Task<Stream> ExportToDxfAsync(
        HyCadDocument document,
        DxfExportOptions options,
        CancellationToken cancellationToken = default);
}

public record DwgExportOptions(
    DwgVersion Version = DwgVersion.AC1032,
    bool Compress = true
);

public record DxfExportOptions(
    DxfVersion Version = DxfVersion.R2018,
    bool Binary = false
);
```

#### 2.3 任务队列服务

```csharp
public interface IJobQueueService
{
    Task<string> EnqueueAsync<TJob>(TJob job, CancellationToken cancellationToken = default)
        where TJob : IConversionJob;
    
    Task<JobStatusResponse?> GetStatusAsync(string jobId, CancellationToken cancellationToken = default);
    
    Task CancelAsync(string jobId, CancellationToken cancellationToken = default);
}

public interface IConversionJob
{
    string JobId { get; }
    JobType Type { get; }
}
```

### 3. 实体转换器接口

```csharp
public interface IEntityConverter<TAcadEntity, THyCadEntity>
    where TAcadEntity : ACadSharp.Entities.Entity
    where THyCadEntity : HyCadEntity
{
    /// <summary>
    /// ACadSharp 实体 → HyCad 实体
    /// </summary>
    THyCadEntity ToHyCad(TAcadEntity acadEntity, ConversionContext context);
    
    /// <summary>
    /// HyCad 实体 → ACadSharp 实体
    /// </summary>
    TAcadEntity ToAcad(THyCadEntity hyCadEntity, ConversionContext context);
    
    /// <summary>
    /// 是否支持该实体类型
    /// </summary>
    bool CanConvert(Type entityType);
}

public class ConversionContext
{
    public Dictionary<string, HyCadLayer> Layers { get; init; } = new();
    public Dictionary<string, HyCadBlock> Blocks { get; init; } = new();
    public Dictionary<string, DimensionStyle> DimStyles { get; init; } = new();
    public List<ConversionWarning> Warnings { get; } = new();
}
```

## Data Models

### 数据格式策略：Protobuf 优先 + JSON 兼容

服务支持两种数据格式，通过 `Accept` / `Content-Type` header 选择：

| Header | 格式 | 用途 |
|--------|------|------|
| `application/x-protobuf` | Protobuf (默认) | 生产环境，高性能 |
| `application/json` | JSON | 调试、兼容、浏览器直接调用 |

### Protobuf 定义 (proto/hycad_cad.proto)

```protobuf
syntax = "proto3";
package hycad.cad;

// 复用现有 proto 目录，扩展 CAD 文档定义
import "hycad.collab.proto";  // 复用现有协作协议定义

message CadDocument {
  string version = 1;
  repeated CadEntity entities = 2;
  repeated CadLayer layers = 3;
  repeated CadBlock blocks = 4;
  repeated DimensionStyle dimension_styles = 5;
  DocumentMetadata metadata = 6;
}

message CadEntity {
  string id = 1;
  string layer = 2;
  LineStyle style = 3;
  
  oneof entity_type {
    Line line = 10;
    Circle circle = 11;
    Arc arc = 12;
    Polyline polyline = 13;
    Ellipse ellipse = 14;
    Text text = 15;
    MText mtext = 16;
    Point point = 17;
    Spline spline = 18;
    Hatch hatch = 19;
    Dimension dimension = 20;
    Insert insert = 21;
    Solid solid = 22;
    Leader leader = 23;
  }
}

message Point2D {
  double x = 1;
  double y = 2;
}

message Line {
  Point2D start = 1;
  Point2D end = 2;
}

message Circle {
  Point2D center = 1;
  double radius = 2;
}

message Arc {
  Point2D center = 1;
  double radius = 2;
  double start_angle = 3;  // radians
  double end_angle = 4;    // radians
}

message Polyline {
  repeated Point2D points = 1;
  repeated double bulges = 2;
  bool closed = 3;
}

message Spline {
  repeated Point2D control_points = 1;
  int32 degree = 2;
  bool closed = 3;
  repeated double knots = 4;
  repeated double weights = 5;  // empty = non-rational
}

message Hatch {
  repeated BoundaryPath boundary_paths = 1;
  string pattern_name = 2;
  bool solid_fill = 3;
  HatchPatternType pattern_type = 4;
  double pattern_angle = 5;
  double pattern_scale = 6;
}

message Dimension {
  DimensionType dimension_type = 1;
  Point2D definition_point = 2;
  Point2D text_midpoint = 3;
  optional Point2D definition_point_1 = 4;
  optional Point2D definition_point_2 = 5;
  optional Point2D definition_point_3 = 6;
  string text = 7;
  double text_rotation = 8;
  string dimension_style_name = 9;
  double measurement = 10;
}

// ... 其他实体类型定义

message LineStyle {
  Color color = 1;
  float width = 2;
  LineType line_type = 3;
  Lineweight lineweight = 4;
  optional string linetype_name = 5;
}

message Color {
  oneof color_type {
    uint32 index = 1;      // ACI index
    RgbColor rgb = 2;
    bool by_layer = 3;
    bool by_block = 4;
  }
}

message RgbColor {
  uint32 r = 1;
  uint32 g = 2;
  uint32 b = 3;
}

enum LineType {
  LINE_TYPE_SOLID = 0;
  LINE_TYPE_DASHED = 1;
  LINE_TYPE_DOTTED = 2;
  LINE_TYPE_DASH_DOT = 3;
}

enum DimensionType {
  DIMENSION_TYPE_LINEAR = 0;
  DIMENSION_TYPE_ALIGNED = 1;
  DIMENSION_TYPE_ANGULAR = 2;
  DIMENSION_TYPE_RADIAL = 3;
  DIMENSION_TYPE_DIAMETER = 4;
  DIMENSION_TYPE_ORDINATE = 5;
}
```

### C# 模型 (从 Protobuf 生成 + JSON 兼容)

```csharp
/// <summary>
/// 完整的 CAD 文档，支持 Protobuf 和 JSON 序列化
/// </summary>
[JsonSerializable(typeof(HyCadDocument))]
public record HyCadDocument
{
    public required string Version { get; init; } = "1.0";
    public required List<HyCadEntity> Entities { get; init; }
    public required List<HyCadLayer> Layers { get; init; }
    public required List<HyCadBlock> Blocks { get; init; }
    public required List<HyCadDimensionStyle> DimensionStyles { get; init; }
    public HyCadDocumentMetadata? Metadata { get; init; }
}

public record HyCadDocumentMetadata
{
    public string? Title { get; init; }
    public string? Author { get; init; }
    public string? Comments { get; init; }
    public DateTimeOffset? CreatedAt { get; init; }
    public DateTimeOffset? ModifiedAt { get; init; }
}
```

### HyCadEntity (实体基类)

```csharp
/// <summary>
/// 实体基类，使用 discriminated union 模式
/// </summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadLine), "Line")]
[JsonDerivedType(typeof(HyCadCircle), "Circle")]
[JsonDerivedType(typeof(HyCadArc), "Arc")]
[JsonDerivedType(typeof(HyCadPolyline), "Polyline")]
[JsonDerivedType(typeof(HyCadEllipse), "Ellipse")]
[JsonDerivedType(typeof(HyCadText), "Text")]
[JsonDerivedType(typeof(HyCadMText), "MText")]
[JsonDerivedType(typeof(HyCadPoint), "Point")]
[JsonDerivedType(typeof(HyCadSpline), "Spline")]
[JsonDerivedType(typeof(HyCadHatch), "Hatch")]
[JsonDerivedType(typeof(HyCadDimension), "Dimension")]
[JsonDerivedType(typeof(HyCadInsert), "Insert")]
[JsonDerivedType(typeof(HyCadSolid), "Solid")]
[JsonDerivedType(typeof(HyCadLeader), "Leader")]
public abstract record HyCadEntity
{
    public required Guid Id { get; init; }
    public required string Layer { get; init; }
    public required HyCadLineStyle Style { get; init; }
}
```

### 具体实体类型

```csharp
public record HyCadLine : HyCadEntity
{
    public required HyCadPoint2D Start { get; init; }
    public required HyCadPoint2D End { get; init; }
}

public record HyCadCircle : HyCadEntity
{
    public required HyCadPoint2D Center { get; init; }
    public required double Radius { get; init; }
}

public record HyCadArc : HyCadEntity
{
    public required HyCadPoint2D Center { get; init; }
    public required double Radius { get; init; }
    public required double StartAngle { get; init; }  // radians
    public required double EndAngle { get; init; }    // radians
}

public record HyCadPolyline : HyCadEntity
{
    public required List<HyCadPoint2D> Points { get; init; }
    public required List<double> Bulges { get; init; }
    public required bool Closed { get; init; }
}

public record HyCadSpline : HyCadEntity
{
    public required List<HyCadPoint2D> ControlPoints { get; init; }
    public required int Degree { get; init; }
    public required bool Closed { get; init; }
    public required List<double> Knots { get; init; }
    public List<double>? Weights { get; init; }  // null = non-rational
}

public record HyCadHatch : HyCadEntity
{
    public required List<HyCadBoundaryPath> BoundaryPaths { get; init; }
    public required string PatternName { get; init; }
    public required bool SolidFill { get; init; }
    public required HyCadHatchPatternType PatternType { get; init; }
    public required double PatternAngle { get; init; }
    public required double PatternScale { get; init; }
}

public record HyCadDimension : HyCadEntity
{
    public required HyCadDimensionType DimensionType { get; init; }
    public required HyCadPoint2D DefinitionPoint { get; init; }
    public required HyCadPoint2D TextMidpoint { get; init; }
    public HyCadPoint2D? DefinitionPoint1 { get; init; }
    public HyCadPoint2D? DefinitionPoint2 { get; init; }
    public HyCadPoint2D? DefinitionPoint3 { get; init; }
    public required string Text { get; init; }
    public required double TextRotation { get; init; }
    public required string DimensionStyleName { get; init; }
    public required double Measurement { get; init; }
}
```

### 支持类型

```csharp
public record HyCadPoint2D(double X, double Y);

public record HyCadLineStyle
{
    public required HyCadColor Color { get; init; }
    public required float Width { get; init; }
    public required HyCadLineType LineType { get; init; }
    public required HyCadLineweight Lineweight { get; init; }
    public string? LinetypeName { get; init; }
}

[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadColorIndex), "Index")]
[JsonDerivedType(typeof(HyCadColorRgb), "Rgb")]
[JsonDerivedType(typeof(HyCadColorByLayer), "ByLayer")]
[JsonDerivedType(typeof(HyCadColorByBlock), "ByBlock")]
public abstract record HyCadColor;

public record HyCadColorIndex(byte Index) : HyCadColor;
public record HyCadColorRgb(byte R, byte G, byte B) : HyCadColor;
public record HyCadColorByLayer : HyCadColor;
public record HyCadColorByBlock : HyCadColor;

public enum HyCadLineType { Solid, Dashed, Dotted, DashDot }

[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadLineweightByLayer), "ByLayer")]
[JsonDerivedType(typeof(HyCadLineweightByBlock), "ByBlock")]
[JsonDerivedType(typeof(HyCadLineweightDefault), "Default")]
[JsonDerivedType(typeof(HyCadLineweightValue), "Value")]
public abstract record HyCadLineweight;

public record HyCadLineweightByLayer : HyCadLineweight;
public record HyCadLineweightByBlock : HyCadLineweight;
public record HyCadLineweightDefault : HyCadLineweight;
public record HyCadLineweightValue(float Millimeters) : HyCadLineweight;
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*



### Property 1: Round-Trip Consistency (核心属性)

*For any* valid HyCadDocument, exporting to DWG/DXF then importing back SHALL produce an equivalent document with all entities, layers, blocks, and dimension styles preserved.

**Validates: Requirements 5.6**

### Property 2: Entity Data Preservation

*For any* supported entity type (Line, Circle, Arc, Polyline, Spline, Hatch, Dimension, etc.), conversion from ACadSharp to HyCad and back SHALL preserve all geometric and style properties including:
- Polyline bulge values
- Spline control points, knots, and weights
- Hatch boundary paths, pattern name, angle, and scale
- Dimension definition points, measurement, and style reference

**Validates: Requirements 5.2, 5.3, 5.4, 5.5**

### Property 3: Document Metadata Extraction

*For any* valid DWG/DXF file, parsing SHALL extract all layers, blocks, and dimension styles present in the source file with no data loss.

**Validates: Requirements 1.5, 1.6, 1.7**

### Property 4: Invalid Input Handling

*For any* corrupted or unsupported DWG/DXF file, the service SHALL return a valid error response with appropriate error code and description, never crash or hang.

**Validates: Requirements 1.2**

### Property 5: Version Support

*For any* supported DWG version (AC1015-AC1032) and DXF format (ASCII/Binary), export SHALL produce a valid file that can be opened by AutoCAD.

**Validates: Requirements 2.2, 4.2, 4.3**

### Property 6: Chinese Text Preservation

*For any* document containing Chinese text, export and re-import SHALL preserve the text content with correct encoding.

**Validates: Requirements 2.5**

### Property 7: Performance Bounds

*For any* DWG file under 10MB, parsing SHALL complete within 5 seconds on standard hardware.

**Validates: Requirements 7.1**

### Property 8: Unsupported Entity Graceful Handling

*For any* HyCadDocument containing unsupported entity types, export SHALL skip those entities and include them in the warnings list, while successfully exporting all supported entities.

**Validates: Requirements 2.3**

## Error Handling

### Error Response Format (RFC 9457 Problem Details)

```csharp
public record ProblemDetailsResponse
{
    public required string Type { get; init; }        // URI reference
    public required string Title { get; init; }       // Short summary
    public required int Status { get; init; }         // HTTP status code
    public string? Detail { get; init; }              // Detailed explanation
    public string? Instance { get; init; }            // Request URI
    public string? TraceId { get; init; }             // W3C Trace ID
    public Dictionary<string, object>? Extensions { get; init; }
}
```

### Error Types

| Error Type | HTTP Status | Description |
|------------|-------------|-------------|
| `/errors/invalid-file-format` | 400 | 文件格式无效或损坏 |
| `/errors/unsupported-version` | 400 | 不支持的 DWG/DXF 版本 |
| `/errors/file-too-large` | 413 | 文件超过大小限制 |
| `/errors/conversion-failed` | 422 | 转换过程中发生错误 |
| `/errors/job-not-found` | 404 | 任务 ID 不存在 |
| `/errors/rate-limited` | 429 | 请求频率超限 |
| `/errors/internal-error` | 500 | 内部服务器错误 |

### Exception Handling Strategy

```csharp
public class ExceptionHandlingMiddleware
{
    public async Task InvokeAsync(HttpContext context, RequestDelegate next)
    {
        try
        {
            await next(context);
        }
        catch (FileFormatException ex)
        {
            await WriteProblemDetails(context, 400, "/errors/invalid-file-format", ex);
        }
        catch (UnsupportedVersionException ex)
        {
            await WriteProblemDetails(context, 400, "/errors/unsupported-version", ex);
        }
        catch (ConversionException ex)
        {
            await WriteProblemDetails(context, 422, "/errors/conversion-failed", ex);
        }
        catch (Exception ex)
        {
            _logger.LogError(ex, "Unhandled exception");
            await WriteProblemDetails(context, 500, "/errors/internal-error", ex);
        }
    }
}
```

## Testing Strategy

### 测试金字塔

```
                    ┌─────────────┐
                    │   E2E Tests │  (少量，验证完整流程)
                    │   (5-10)    │
                    └──────┬──────┘
                           │
                ┌──────────┴──────────┐
                │  Integration Tests  │  (中等，验证组件集成)
                │      (20-50)        │
                └──────────┬──────────┘
                           │
        ┌──────────────────┴──────────────────┐
        │         Property-Based Tests         │  (核心，验证正确性属性)
        │              (50-100)                │
        └──────────────────┬───────────────────┘
                           │
    ┌──────────────────────┴──────────────────────┐
    │              Unit Tests                      │  (大量，验证单元逻辑)
    │                (200+)                        │
    └──────────────────────────────────────────────┘
```

### Property-Based Testing (FsCheck)

使用 FsCheck 库进行属性测试，每个属性至少运行 100 次迭代。

```csharp
// Property Test Example: Round-Trip Consistency
[Property(MaxTest = 100)]
public Property RoundTrip_PreservesDocument()
{
    return Prop.ForAll(
        HyCadDocumentGenerator.Generate(),
        document =>
        {
            // Export to DWG
            var dwgStream = _exportService.ExportToDwgAsync(document, new()).Result;
            
            // Import back
            var result = _parserService.ParseAsync(dwgStream, new()).Result;
            
            // Verify equivalence
            return DocumentComparer.AreEquivalent(document, result.Document);
        });
}

// Generator for HyCadDocument
public static class HyCadDocumentGenerator
{
    public static Arbitrary<HyCadDocument> Generate() =>
        Arb.From(
            from entityCount in Gen.Choose(1, 100)
            from entities in Gen.ListOf(entityCount, EntityGenerator.Generate())
            from layers in Gen.ListOf(Gen.Choose(1, 10).Sample(1, 1).Head, LayerGenerator.Generate())
            select new HyCadDocument
            {
                Version = "1.0",
                Entities = entities.ToList(),
                Layers = layers.ToList(),
                Blocks = new List<HyCadBlock>(),
                DimensionStyles = new List<HyCadDimensionStyle>()
            });
}
```

### Unit Tests (xUnit)

```csharp
public class LineConverterTests
{
    [Fact]
    public void ToHyCad_ValidLine_ReturnsCorrectCoordinates()
    {
        // Arrange
        var acadLine = new ACadSharp.Entities.Line
        {
            StartPoint = new CSMath.XYZ(0, 0, 0),
            EndPoint = new CSMath.XYZ(100, 100, 0)
        };
        var converter = new LineConverter();
        
        // Act
        var result = converter.ToHyCad(acadLine, new ConversionContext());
        
        // Assert
        Assert.Equal(0, result.Start.X);
        Assert.Equal(0, result.Start.Y);
        Assert.Equal(100, result.End.X);
        Assert.Equal(100, result.End.Y);
    }
}
```

### Integration Tests (WebApplicationFactory)

```csharp
public class ConvertEndpointsTests : IClassFixture<WebApplicationFactory<Program>>
{
    private readonly HttpClient _client;
    
    [Fact]
    public async Task ConvertDwg_ValidFile_ReturnsHyCadDocument()
    {
        // Arrange
        using var content = new MultipartFormDataContent();
        content.Add(new StreamContent(File.OpenRead("TestFiles/sample.dwg")), "file", "sample.dwg");
        
        // Act
        var response = await _client.PostAsync("/api/v1/convert/dwg", content);
        
        // Assert
        response.EnsureSuccessStatusCode();
        var result = await response.Content.ReadFromJsonAsync<ConversionResponse>();
        Assert.NotNull(result?.Document);
        Assert.True(result.Document.Entities.Count > 0);
    }
}
```

### 测试文件集

```
tests/
└── TestFiles/
    ├── valid/
    │   ├── simple_line.dwg
    │   ├── complex_polyline.dwg
    │   ├── spline_with_weights.dwg
    │   ├── hatch_patterns.dwg
    │   ├── dimensions_all_types.dwg
    │   ├── blocks_nested.dwg
    │   ├── chinese_text.dwg
    │   └── large_100k_entities.dwg
    ├── invalid/
    │   ├── corrupted.dwg
    │   ├── truncated.dwg
    │   └── wrong_extension.txt
    └── versions/
        ├── r2000_ac1015.dwg
        ├── r2004_ac1018.dwg
        ├── r2007_ac1021.dwg
        ├── r2010_ac1024.dwg
        ├── r2013_ac1027.dwg
        └── r2018_ac1032.dwg
```

## Deployment Architecture

### Docker 镜像构建

```dockerfile
# Dockerfile.aot - Native AOT 构建
FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /src

# 复制项目文件
COPY ["src/AcadSharpService/AcadSharpService.csproj", "AcadSharpService/"]
RUN dotnet restore "AcadSharpService/AcadSharpService.csproj"

# 复制源代码
COPY src/ .

# Native AOT 发布
RUN dotnet publish "AcadSharpService/AcadSharpService.csproj" \
    -c Release \
    -r linux-x64 \
    --self-contained \
    -p:PublishAot=true \
    -o /app/publish

# 运行时镜像 - Chiseled Ubuntu
FROM mcr.microsoft.com/dotnet/runtime-deps:10.0-noble-chiseled AS runtime
WORKDIR /app
COPY --from=build /app/publish .

# 健康检查
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

EXPOSE 8080
ENTRYPOINT ["./AcadSharpService"]
```

### Kubernetes 部署

```yaml
# k8s/deployment.yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: acadsharp-service
spec:
  replicas: 3
  selector:
    matchLabels:
      app: acadsharp-service
  template:
    metadata:
      labels:
        app: acadsharp-service
    spec:
      containers:
      - name: acadsharp-service
        image: hycad/acadsharp-service:latest
        ports:
        - containerPort: 8080
        resources:
          requests:
            memory: "256Mi"
            cpu: "250m"
          limits:
            memory: "1Gi"
            cpu: "1000m"
        livenessProbe:
          httpGet:
            path: /health
            port: 8080
          initialDelaySeconds: 5
          periodSeconds: 10
        readinessProbe:
          httpGet:
            path: /ready
            port: 8080
          initialDelaySeconds: 5
          periodSeconds: 5
        env:
        - name: ASPNETCORE_ENVIRONMENT
          value: "Production"
        - name: OTEL_EXPORTER_OTLP_ENDPOINT
          value: "http://otel-collector:4317"
```

### .NET Aspire AppHost (可选)

```csharp
// AppHost/Program.cs
var builder = DistributedApplication.CreateBuilder(args);

var redis = builder.AddRedis("redis");

var acadsharpService = builder.AddProject<Projects.AcadSharpService>("acadsharp-service")
    .WithReference(redis)
    .WithExternalHttpEndpoints();

builder.Build().Run();
```

## API Documentation

### OpenAPI 3.1 规范

服务使用 .NET 10 内置 OpenAPI 支持自动生成文档：

```csharp
// Program.cs
builder.Services.AddOpenApi(options =>
{
    options.AddDocumentTransformer((document, context, ct) =>
    {
        document.Info = new OpenApiInfo
        {
            Title = "ACadSharp Service API",
            Version = "v1",
            Description = "DWG/DXF file conversion service for Hy-CAD",
            Contact = new OpenApiContact
            {
                Name = "Hy-CAD Team",
                Email = "support@hycad.io"
            }
        };
        return Task.CompletedTask;
    });
});

app.MapOpenApi();
app.MapScalarApiReference(); // Scalar UI for API docs
```

### API 端点汇总

| Method | Endpoint | Description |
|--------|----------|-------------|
| POST | `/api/v1/convert/dwg` | 转换 DWG 文件为 HyCadJson |
| POST | `/api/v1/convert/dxf` | 转换 DXF 文件为 HyCadJson |
| POST | `/api/v1/export/dwg` | 导出 HyCadJson 为 DWG 文件 |
| POST | `/api/v1/export/dxf` | 导出 HyCadJson 为 DXF 文件 |
| GET | `/api/v1/jobs/{jobId}` | 查询异步任务状态 |
| DELETE | `/api/v1/jobs/{jobId}` | 取消异步任务 |
| GET | `/health` | 健康检查 |
| GET | `/ready` | 就绪检查 |
| GET | `/metrics` | Prometheus 指标 |
| GET | `/openapi/v1.json` | OpenAPI 规范 |

## Dependencies

### NuGet 包 (Directory.Packages.props)

```xml
<Project>
  <PropertyGroup>
    <ManagePackageVersionsCentrally>true</ManagePackageVersionsCentrally>
  </PropertyGroup>
  <ItemGroup>
    <!-- ACadSharp (从 NuGet 引用，不需要本地源码) -->
    <PackageVersion Include="ACadSharp" Version="1.5.*" />
    
    <!-- Protobuf -->
    <PackageVersion Include="Google.Protobuf" Version="3.28.*" />
    <PackageVersion Include="Grpc.Tools" Version="2.67.*" />
    
    <!-- ASP.NET Core -->
    <PackageVersion Include="Microsoft.AspNetCore.OpenApi" Version="10.0.*" />
    <PackageVersion Include="Asp.Versioning.Http" Version="8.1.*" />
    <PackageVersion Include="Scalar.AspNetCore" Version="1.2.*" />
    
    <!-- Observability -->
    <PackageVersion Include="OpenTelemetry.Extensions.Hosting" Version="1.9.*" />
    <PackageVersion Include="OpenTelemetry.Instrumentation.AspNetCore" Version="1.9.*" />
    <PackageVersion Include="OpenTelemetry.Exporter.Prometheus.AspNetCore" Version="1.9.*" />
    <PackageVersion Include="OpenTelemetry.Exporter.OpenTelemetryProtocol" Version="1.9.*" />
    
    <!-- Testing -->
    <PackageVersion Include="xunit" Version="2.9.*" />
    <PackageVersion Include="FsCheck" Version="2.16.*" />
    <PackageVersion Include="FsCheck.Xunit" Version="2.16.*" />
    <PackageVersion Include="Microsoft.AspNetCore.Mvc.Testing" Version="10.0.*" />
    <PackageVersion Include="FluentAssertions" Version="6.12.*" />
    
    <!-- Optional: Aspire -->
    <PackageVersion Include="Aspire.Hosting" Version="9.0.*" />
    <PackageVersion Include="Aspire.Hosting.Redis" Version="9.0.*" />
  </ItemGroup>
</Project>
```

### Protobuf 代码生成配置

```xml
<!-- AcadSharpService.csproj -->
<ItemGroup>
  <!-- 引用共享的 proto 文件 -->
  <Protobuf Include="..\..\proto\hycad_cad.proto" GrpcServices="None" />
  <Protobuf Include="..\..\proto\hycad.collab.proto" GrpcServices="None" />
</ItemGroup>
```

### 内容协商中间件

```csharp
// Program.cs
builder.Services.AddControllers(options =>
{
    options.InputFormatters.Insert(0, new ProtobufInputFormatter());
    options.OutputFormatters.Insert(0, new ProtobufOutputFormatter());
});

// 支持 Accept header 选择格式
// Accept: application/x-protobuf -> Protobuf
// Accept: application/json -> JSON (默认)
```
