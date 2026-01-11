using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// DWG 文件解析服务接口
/// </summary>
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
