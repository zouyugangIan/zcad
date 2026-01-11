namespace AcadSharpService.Models;

/// <summary>
/// DWG 版本
/// </summary>
public enum DwgVersion
{
    AC1015 = 15,  // AutoCAD 2000
    AC1018 = 18,  // AutoCAD 2004
    AC1021 = 21,  // AutoCAD 2007
    AC1024 = 24,  // AutoCAD 2010
    AC1027 = 27,  // AutoCAD 2013
    AC1032 = 32   // AutoCAD 2018
}

/// <summary>
/// DXF 版本
/// </summary>
public enum DxfVersion
{
    R2000 = 15,
    R2004 = 18,
    R2007 = 21,
    R2010 = 24,
    R2013 = 27,
    R2018 = 32
}

/// <summary>
/// DWG 导出请求
/// </summary>
public record DwgExportRequest(
    HyCadDocument Document,
    DwgVersion TargetVersion = DwgVersion.AC1032,
    bool CompressOutput = true
);

/// <summary>
/// DXF 导出请求
/// </summary>
public record DxfExportRequest(
    HyCadDocument Document,
    DxfVersion TargetVersion = DxfVersion.R2018,
    bool Binary = false
);

/// <summary>
/// DWG 导出选项
/// </summary>
public record DwgExportOptions(
    DwgVersion Version = DwgVersion.AC1032,
    bool Compress = true
);

/// <summary>
/// DXF 导出选项
/// </summary>
public record DxfExportOptions(
    DxfVersion Version = DxfVersion.R2018,
    bool Binary = false
);

/// <summary>
/// 导出警告
/// </summary>
public record ExportWarning(
    string Code,
    string Message,
    string? EntityId = null
);

/// <summary>
/// 导出响应
/// </summary>
public record ExportResponse(
    string RequestId,
    string? DownloadUrl,
    string? JobId,
    List<ExportWarning> Warnings
);
