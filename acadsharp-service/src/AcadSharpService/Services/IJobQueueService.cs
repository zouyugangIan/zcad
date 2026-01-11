using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// 任务队列服务接口
/// </summary>
public interface IJobQueueService
{
    /// <summary>
    /// 将任务加入队列
    /// </summary>
    Task<string> EnqueueAsync<TJob>(TJob job, CancellationToken cancellationToken = default)
        where TJob : IConversionJob;
    
    /// <summary>
    /// 获取任务状态
    /// </summary>
    Task<JobStatusResponse?> GetStatusAsync(string jobId, CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 取消任务
    /// </summary>
    Task CancelAsync(string jobId, CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 获取下一个待处理任务
    /// </summary>
    Task<IConversionJob?> DequeueAsync(CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 更新任务状态
    /// </summary>
    Task UpdateStatusAsync(string jobId, JobState state, int progress, string? resultPath = null, string? errorMessage = null);
}
