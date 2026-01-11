using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// DXF 文件解析服务接口
/// </summary>
public interface IDxfParserService
{
    /// <summary>
    /// 解析 DXF 文件流并转换为 HyCadDocument
    /// </summary>
    Task<ConversionResult> ParseAsync(
        Stream dxfStream,
        DxfParseOptions options,
        CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 流式解析大文件，逐步返回实体
    /// </summary>
    IAsyncEnumerable<HyCadEntity> ParseStreamingAsync(
        Stream dxfStream,
        DxfParseOptions options,
        CancellationToken cancellationToken = default);
}
