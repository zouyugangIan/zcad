namespace AcadSharpService.Models;

/// <summary>
/// 任务状态
/// </summary>
public enum JobState
{
    Pending,
    Processing,
    Completed,
    Failed,
    Cancelled
}

/// <summary>
/// 任务类型
/// </summary>
public enum JobType
{
    ConvertDwg,
    ConvertDxf,
    ExportDwg,
    ExportDxf
}

/// <summary>
/// 任务状态响应
/// </summary>
public record JobStatusResponse(
    string JobId,
    JobState State,
    int Progress,
    string? DownloadUrl,
    string? ErrorMessage,
    DateTimeOffset CreatedAt,
    DateTimeOffset? CompletedAt
);

/// <summary>
/// 转换任务接口
/// </summary>
public interface IConversionJob
{
    string JobId { get; }
    JobType Type { get; }
}

/// <summary>
/// DWG 转换任务
/// </summary>
public record DwgConversionJob(
    string JobId,
    Stream FileStream,
    DwgParseOptions Options
) : IConversionJob
{
    public JobType Type => JobType.ConvertDwg;
}

/// <summary>
/// DXF 转换任务
/// </summary>
public record DxfConversionJob(
    string JobId,
    Stream FileStream,
    DxfParseOptions Options
) : IConversionJob
{
    public JobType Type => JobType.ConvertDxf;
}

/// <summary>
/// DWG 导出任务
/// </summary>
public record DwgExportJob(
    string JobId,
    HyCadDocument Document,
    DwgExportOptions Options
) : IConversionJob
{
    public JobType Type => JobType.ExportDwg;
}

/// <summary>
/// DXF 导出任务
/// </summary>
public record DxfExportJob(
    string JobId,
    HyCadDocument Document,
    DxfExportOptions Options
) : IConversionJob
{
    public JobType Type => JobType.ExportDxf;
}

/// <summary>
/// 任务信息 (内部使用)
/// </summary>
public class JobInfo
{
    public required string JobId { get; init; }
    public required JobType Type { get; init; }
    public JobState State { get; set; } = JobState.Pending;
    public int Progress { get; set; } = 0;
    public string? ResultPath { get; set; }
    public string? ErrorMessage { get; set; }
    public DateTimeOffset CreatedAt { get; init; } = DateTimeOffset.UtcNow;
    public DateTimeOffset? CompletedAt { get; set; }
    public CancellationTokenSource CancellationTokenSource { get; } = new();
}
