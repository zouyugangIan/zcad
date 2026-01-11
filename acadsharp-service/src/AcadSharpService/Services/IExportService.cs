using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// 文件导出服务接口
/// </summary>
public interface IExportService
{
    /// <summary>
    /// 导出为 DWG 文件
    /// </summary>
    Task<Stream> ExportToDwgAsync(
        HyCadDocument document,
        DwgExportOptions options,
        CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 导出为 DXF 文件
    /// </summary>
    Task<Stream> ExportToDxfAsync(
        HyCadDocument document,
        DxfExportOptions options,
        CancellationToken cancellationToken = default);
}
