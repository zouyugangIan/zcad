using System.Text.Json.Serialization;
using AcadSharpService.Models;

namespace AcadSharpService.Json;

/// <summary>
/// JSON Source Generator 上下文 - 用于 Native AOT 兼容的 JSON 序列化
/// </summary>
[JsonSourceGenerationOptions(
    WriteIndented = false,
    PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull,
    UseStringEnumConverter = true
)]
// 文档模型
[JsonSerializable(typeof(HyCadDocument))]
[JsonSerializable(typeof(HyCadDocumentMetadata))]

// 实体类型
[JsonSerializable(typeof(HyCadEntity))]
[JsonSerializable(typeof(HyCadLine))]
[JsonSerializable(typeof(HyCadCircle))]
[JsonSerializable(typeof(HyCadArc))]
[JsonSerializable(typeof(HyCadPolyline))]
[JsonSerializable(typeof(HyCadEllipse))]
[JsonSerializable(typeof(HyCadText))]
[JsonSerializable(typeof(HyCadMText))]
[JsonSerializable(typeof(HyCadPoint))]
[JsonSerializable(typeof(HyCadSpline))]
[JsonSerializable(typeof(HyCadHatch))]
[JsonSerializable(typeof(HyCadDimension))]
[JsonSerializable(typeof(HyCadInsert))]
[JsonSerializable(typeof(HyCadSolid))]
[JsonSerializable(typeof(HyCadLeader))]

// 支持类型
[JsonSerializable(typeof(HyCadPoint2D))]
[JsonSerializable(typeof(HyCadColor))]
[JsonSerializable(typeof(HyCadColorIndex))]
[JsonSerializable(typeof(HyCadColorRgb))]
[JsonSerializable(typeof(HyCadColorByLayer))]
[JsonSerializable(typeof(HyCadColorByBlock))]
[JsonSerializable(typeof(HyCadLineStyle))]
[JsonSerializable(typeof(HyCadLineweight))]
[JsonSerializable(typeof(HyCadLineweightByLayer))]
[JsonSerializable(typeof(HyCadLineweightByBlock))]
[JsonSerializable(typeof(HyCadLineweightDefault))]
[JsonSerializable(typeof(HyCadLineweightValue))]

// 图层和块
[JsonSerializable(typeof(HyCadLayer))]
[JsonSerializable(typeof(HyCadBlock))]
[JsonSerializable(typeof(HyCadDimensionStyle))]
[JsonSerializable(typeof(HyCadAttribute))]
[JsonSerializable(typeof(HyCadAttributeDefinition))]

// 填充边界
[JsonSerializable(typeof(HyCadBoundaryPath))]
[JsonSerializable(typeof(HyCadPolylineBoundary))]
[JsonSerializable(typeof(HyCadCircleBoundary))]
[JsonSerializable(typeof(HyCadEllipseBoundary))]

// API 模型
[JsonSerializable(typeof(ConversionResponse))]
[JsonSerializable(typeof(ConversionWarning))]
[JsonSerializable(typeof(ConversionMetadata))]
[JsonSerializable(typeof(DwgExportRequest))]
[JsonSerializable(typeof(DxfExportRequest))]
[JsonSerializable(typeof(ExportResponse))]
[JsonSerializable(typeof(ExportWarning))]
[JsonSerializable(typeof(JobStatusResponse))]

// 集合类型
[JsonSerializable(typeof(List<HyCadEntity>))]
[JsonSerializable(typeof(List<HyCadLayer>))]
[JsonSerializable(typeof(List<HyCadBlock>))]
[JsonSerializable(typeof(List<HyCadDimensionStyle>))]
[JsonSerializable(typeof(List<HyCadPoint2D>))]
[JsonSerializable(typeof(List<double>))]
[JsonSerializable(typeof(List<ConversionWarning>))]
[JsonSerializable(typeof(List<ExportWarning>))]
[JsonSerializable(typeof(List<HyCadBoundaryPath>))]
[JsonSerializable(typeof(List<HyCadAttribute>))]
[JsonSerializable(typeof(List<HyCadAttributeDefinition>))]

// 错误响应
[JsonSerializable(typeof(Microsoft.AspNetCore.Mvc.ProblemDetails))]
public partial class HyCadJsonContext : JsonSerializerContext
{
}
