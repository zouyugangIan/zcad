using AcadSharpService.Models;
using AcadSharpService.Services;

namespace AcadSharpService.Endpoints;

/// <summary>
/// 文件导出端点
/// </summary>
public static class ExportEndpoints
{
    public static void MapExportEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/v1/export")
            .WithTags("Export")
            .WithOpenApi();

        group.MapPost("/dwg", ExportDwg)
            .WithName("ExportDwg")
            .WithSummary("Export HyCad document to DWG format")
            .Produces(200, contentType: "application/octet-stream")
            .Produces<ExportResponse>(202)
            .ProducesProblem(400)
            .ProducesProblem(422);

        group.MapPost("/dxf", ExportDxf)
            .WithName("ExportDxf")
            .WithSummary("Export HyCad document to DXF format")
            .Produces(200, contentType: "application/octet-stream")
            .Produces<ExportResponse>(202)
            .ProducesProblem(400)
            .ProducesProblem(422);
    }

    private static async Task<IResult> ExportDwg(
        DwgExportRequest request,
        IExportService exportService,
        IJobQueueService jobQueue,
        IConfiguration configuration,
        ILogger<Program> logger,
        CancellationToken cancellationToken)
    {
        logger.LogInformation("Received DWG export request: {EntityCount} entities, version: {Version}", 
            request.Document.Entities.Count, request.TargetVersion);

        // 检查是否需要异步处理
        var asyncThresholdMb = configuration.GetValue<int>("Conversion:AsyncThresholdMB", 10);
        var estimatedSizeMb = request.Document.Entities.Count / 1000.0; // 粗略估计

        if (estimatedSizeMb > asyncThresholdMb)
        {
            // 大文件使用异步处理
            var jobId = Guid.NewGuid().ToString();
            var job = new DwgExportJob(
                jobId, 
                request.Document, 
                new DwgExportOptions(request.TargetVersion, request.CompressOutput));
            
            await jobQueue.EnqueueAsync(job, cancellationToken);

            var response = new ExportResponse(
                Guid.NewGuid().ToString(),
                null,
                jobId,
                new List<ExportWarning>()
            );

            return Results.Accepted($"/api/v1/jobs/{jobId}", response);
        }

        // 小文件同步处理
        var options = new DwgExportOptions(request.TargetVersion, request.CompressOutput);
        var stream = await exportService.ExportToDwgAsync(request.Document, options, cancellationToken);

        return Results.File(
            stream, 
            "application/octet-stream", 
            $"export_{DateTime.UtcNow:yyyyMMddHHmmss}.dwg");
    }

    private static async Task<IResult> ExportDxf(
        DxfExportRequest request,
        IExportService exportService,
        IJobQueueService jobQueue,
        IConfiguration configuration,
        ILogger<Program> logger,
        CancellationToken cancellationToken)
    {
        logger.LogInformation("Received DXF export request: {EntityCount} entities, version: {Version}, binary: {Binary}", 
            request.Document.Entities.Count, request.TargetVersion, request.Binary);

        // 检查是否需要异步处理
        var asyncThresholdMb = configuration.GetValue<int>("Conversion:AsyncThresholdMB", 10);
        var estimatedSizeMb = request.Document.Entities.Count / 1000.0;

        if (estimatedSizeMb > asyncThresholdMb)
        {
            var jobId = Guid.NewGuid().ToString();
            var job = new DxfExportJob(
                jobId, 
                request.Document, 
                new DxfExportOptions(request.TargetVersion, request.Binary));
            
            await jobQueue.EnqueueAsync(job, cancellationToken);

            var response = new ExportResponse(
                Guid.NewGuid().ToString(),
                null,
                jobId,
                new List<ExportWarning>()
            );

            return Results.Accepted($"/api/v1/jobs/{jobId}", response);
        }

        // 小文件同步处理
        var options = new DxfExportOptions(request.TargetVersion, request.Binary);
        var stream = await exportService.ExportToDxfAsync(request.Document, options, cancellationToken);

        var extension = request.Binary ? "dxf" : "dxf";
        return Results.File(
            stream, 
            "application/octet-stream", 
            $"export_{DateTime.UtcNow:yyyyMMddHHmmss}.{extension}");
    }
}
