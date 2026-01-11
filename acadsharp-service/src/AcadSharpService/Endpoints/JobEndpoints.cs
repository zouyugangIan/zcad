using AcadSharpService.Middleware;
using AcadSharpService.Models;
using AcadSharpService.Services;

namespace AcadSharpService.Endpoints;

/// <summary>
/// 任务管理端点
/// </summary>
public static class JobEndpoints
{
    public static void MapJobEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/v1/jobs")
            .WithTags("Jobs")
            .WithOpenApi();

        group.MapGet("/{jobId}", GetJobStatus)
            .WithName("GetJobStatus")
            .WithSummary("Get the status of an async job")
            .Produces<JobStatusResponse>(200)
            .ProducesProblem(404);

        group.MapDelete("/{jobId}", CancelJob)
            .WithName("CancelJob")
            .WithSummary("Cancel an async job")
            .Produces(204)
            .ProducesProblem(404);

        group.MapGet("/{jobId}/download", DownloadJobResult)
            .WithName("DownloadJobResult")
            .WithSummary("Download the result of a completed job")
            .Produces(200, contentType: "application/octet-stream")
            .ProducesProblem(404)
            .ProducesProblem(400);
    }

    private static async Task<IResult> GetJobStatus(
        string jobId,
        IJobQueueService jobQueue,
        CancellationToken cancellationToken)
    {
        var status = await jobQueue.GetStatusAsync(jobId, cancellationToken);
        
        if (status == null)
        {
            throw new JobNotFoundException(jobId);
        }

        return Results.Ok(status);
    }

    private static async Task<IResult> CancelJob(
        string jobId,
        IJobQueueService jobQueue,
        ILogger<Program> logger,
        CancellationToken cancellationToken)
    {
        var status = await jobQueue.GetStatusAsync(jobId, cancellationToken);
        
        if (status == null)
        {
            throw new JobNotFoundException(jobId);
        }

        await jobQueue.CancelAsync(jobId, cancellationToken);
        
        logger.LogInformation("Job {JobId} cancelled", jobId);
        
        return Results.NoContent();
    }

    private static async Task<IResult> DownloadJobResult(
        string jobId,
        IJobQueueService jobQueue,
        CancellationToken cancellationToken)
    {
        var status = await jobQueue.GetStatusAsync(jobId, cancellationToken);
        
        if (status == null)
        {
            throw new JobNotFoundException(jobId);
        }

        if (status.State != JobState.Completed)
        {
            return Results.Problem(
                detail: $"Job is not completed. Current state: {status.State}",
                statusCode: 400,
                title: "Job Not Ready",
                type: "/errors/job-not-ready");
        }

        if (string.IsNullOrEmpty(status.DownloadUrl))
        {
            return Results.Problem(
                detail: "Job result is not available",
                statusCode: 400,
                title: "Result Not Available",
                type: "/errors/result-not-available");
        }

        // 在实际实现中，这里应该从存储中读取文件
        // 目前返回一个占位响应
        return Results.Problem(
            detail: "File download not implemented in this version",
            statusCode: 501,
            title: "Not Implemented",
            type: "/errors/not-implemented");
    }
}
