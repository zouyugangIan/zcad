using System.Collections.Concurrent;
using System.Threading.Channels;
using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// 任务队列服务实现 (内存队列)
/// </summary>
public class JobQueueService : IJobQueueService
{
    private readonly ILogger<JobQueueService> _logger;
    private readonly ConcurrentDictionary<string, JobInfo> _jobs = new();
    private readonly Channel<IConversionJob> _jobChannel;

    public JobQueueService(ILogger<JobQueueService> logger)
    {
        _logger = logger;
        _jobChannel = Channel.CreateBounded<IConversionJob>(new BoundedChannelOptions(100)
        {
            FullMode = BoundedChannelFullMode.Wait
        });
    }

    public async Task<string> EnqueueAsync<TJob>(TJob job, CancellationToken cancellationToken = default)
        where TJob : IConversionJob
    {
        var jobInfo = new JobInfo
        {
            JobId = job.JobId,
            Type = job.Type,
            State = JobState.Pending,
            CreatedAt = DateTimeOffset.UtcNow
        };

        _jobs[job.JobId] = jobInfo;

        await _jobChannel.Writer.WriteAsync(job, cancellationToken);
        
        _logger.LogInformation("Job {JobId} enqueued with type {JobType}", job.JobId, job.Type);

        return job.JobId;
    }

    public Task<JobStatusResponse?> GetStatusAsync(string jobId, CancellationToken cancellationToken = default)
    {
        if (!_jobs.TryGetValue(jobId, out var jobInfo))
        {
            return Task.FromResult<JobStatusResponse?>(null);
        }

        var response = new JobStatusResponse(
            jobInfo.JobId,
            jobInfo.State,
            jobInfo.Progress,
            jobInfo.ResultPath,
            jobInfo.ErrorMessage,
            jobInfo.CreatedAt,
            jobInfo.CompletedAt
        );

        return Task.FromResult<JobStatusResponse?>(response);
    }

    public Task CancelAsync(string jobId, CancellationToken cancellationToken = default)
    {
        if (_jobs.TryGetValue(jobId, out var jobInfo))
        {
            jobInfo.CancellationTokenSource.Cancel();
            jobInfo.State = JobState.Cancelled;
            jobInfo.CompletedAt = DateTimeOffset.UtcNow;
            
            _logger.LogInformation("Job {JobId} cancelled", jobId);
        }

        return Task.CompletedTask;
    }

    public async Task<IConversionJob?> DequeueAsync(CancellationToken cancellationToken = default)
    {
        try
        {
            return await _jobChannel.Reader.ReadAsync(cancellationToken);
        }
        catch (OperationCanceledException)
        {
            return null;
        }
    }

    public Task UpdateStatusAsync(string jobId, JobState state, int progress, string? resultPath = null, string? errorMessage = null)
    {
        if (_jobs.TryGetValue(jobId, out var jobInfo))
        {
            jobInfo.State = state;
            jobInfo.Progress = progress;
            jobInfo.ResultPath = resultPath;
            jobInfo.ErrorMessage = errorMessage;

            if (state is JobState.Completed or JobState.Failed or JobState.Cancelled)
            {
                jobInfo.CompletedAt = DateTimeOffset.UtcNow;
            }

            _logger.LogDebug("Job {JobId} status updated: {State}, progress: {Progress}%", 
                jobId, state, progress);
        }

        return Task.CompletedTask;
    }
}

/// <summary>
/// 后台任务处理器
/// </summary>
public class BackgroundJobProcessor : BackgroundService
{
    private readonly ILogger<BackgroundJobProcessor> _logger;
    private readonly IJobQueueService _jobQueue;
    private readonly IDwgParserService _dwgParser;
    private readonly IDxfParserService _dxfParser;
    private readonly IExportService _exportService;

    public BackgroundJobProcessor(
        ILogger<BackgroundJobProcessor> logger,
        IJobQueueService jobQueue,
        IDwgParserService dwgParser,
        IDxfParserService dxfParser,
        IExportService exportService)
    {
        _logger = logger;
        _jobQueue = jobQueue;
        _dwgParser = dwgParser;
        _dxfParser = dxfParser;
        _exportService = exportService;
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        _logger.LogInformation("Background job processor started");

        while (!stoppingToken.IsCancellationRequested)
        {
            try
            {
                var job = await _jobQueue.DequeueAsync(stoppingToken);
                if (job == null) continue;

                _logger.LogInformation("Processing job {JobId} of type {JobType}", job.JobId, job.Type);

                await _jobQueue.UpdateStatusAsync(job.JobId, JobState.Processing, 0);

                try
                {
                    await ProcessJobAsync(job, stoppingToken);
                    await _jobQueue.UpdateStatusAsync(job.JobId, JobState.Completed, 100);
                }
                catch (OperationCanceledException)
                {
                    await _jobQueue.UpdateStatusAsync(job.JobId, JobState.Cancelled, 0);
                }
                catch (Exception ex)
                {
                    _logger.LogError(ex, "Job {JobId} failed", job.JobId);
                    await _jobQueue.UpdateStatusAsync(job.JobId, JobState.Failed, 0, errorMessage: ex.Message);
                }
            }
            catch (OperationCanceledException)
            {
                break;
            }
            catch (Exception ex)
            {
                _logger.LogError(ex, "Error in job processor loop");
                await Task.Delay(1000, stoppingToken);
            }
        }

        _logger.LogInformation("Background job processor stopped");
    }

    private async Task ProcessJobAsync(IConversionJob job, CancellationToken cancellationToken)
    {
        switch (job)
        {
            case DwgConversionJob dwgJob:
                await _dwgParser.ParseAsync(dwgJob.FileStream, dwgJob.Options, cancellationToken);
                break;
            
            case DxfConversionJob dxfJob:
                await _dxfParser.ParseAsync(dxfJob.FileStream, dxfJob.Options, cancellationToken);
                break;
            
            case DwgExportJob dwgExportJob:
                await _exportService.ExportToDwgAsync(dwgExportJob.Document, dwgExportJob.Options, cancellationToken);
                break;
            
            case DxfExportJob dxfExportJob:
                await _exportService.ExportToDxfAsync(dxfExportJob.Document, dxfExportJob.Options, cancellationToken);
                break;
            
            default:
                throw new NotSupportedException($"Unknown job type: {job.GetType().Name}");
        }
    }
}
