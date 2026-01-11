namespace AcadSharpService.Models;

/// <summary>
/// 转换警告
/// </summary>
public record ConversionWarning(
    string Code,
    string Message,
    string? EntityHandle = null
);

/// <summary>
/// 转换元数据
/// </summary>
public record ConversionMetadata(
    string SourceFormat,
    string SourceVersion,
    int EntityCount,
    int LayerCount,
    int BlockCount,
    TimeSpan ProcessingTime
);

/// <summary>
/// 转换响应
/// </summary>
public record ConversionResponse(
    string RequestId,
    HyCadDocument? Document,
    List<ConversionWarning> Warnings,
    ConversionMetadata Metadata
);

/// <summary>
/// 转换结果 (内部使用)
/// </summary>
public record ConversionResult(
    HyCadDocument Document,
    List<ConversionWarning> Warnings,
    ConversionMetadata Metadata
);

/// <summary>
/// DWG 解析选项
/// </summary>
public record DwgParseOptions(
    bool IncludeXrefs = false,
    bool PreserveXData = true,
    bool ParseBlocks = true,
    bool ParseDimStyles = true
);

/// <summary>
/// DXF 解析选项
/// </summary>
public record DxfParseOptions(
    bool PreserveXData = true,
    bool ParseBlocks = true,
    bool ParseDimStyles = true
);
