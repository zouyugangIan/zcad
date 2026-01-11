using AcadSharpService.Models;
using AcadSharpService.Services;

namespace AcadSharpService.Endpoints;

/// <summary>
/// 文件转换端点
/// </summary>
public static class ConvertEndpoints
{
    public static void MapConvertEndpoints(this IEndpointRouteBuilder app)
    {
        var group = app.MapGroup("/api/v1/convert")
            .WithTags("Convert")
            .WithOpenApi();

        group.MapPost("/dwg", ConvertDwg)
            .DisableAntiforgery()
            .WithName("ConvertDwg")
            .WithSummary("Convert DWG file to HyCad JSON format")
            .Produces<ConversionResponse>(200)
            .ProducesProblem(400)
            .ProducesProblem(413)
            .ProducesProblem(422);

        group.MapPost("/dxf", ConvertDxf)
            .DisableAntiforgery()
            .WithName("ConvertDxf")
            .WithSummary("Convert DXF file to HyCad JSON format")
            .Produces<ConversionResponse>(200)
            .ProducesProblem(400)
            .ProducesProblem(413)
            .ProducesProblem(422);
    }

    private static async Task<IResult> ConvertDwg(
        IFormFile file,
        bool includeXrefs,
        bool preserveXData,
        IDwgParserService parserService,
        IFileValidationService validationService,
        ILogger<Program> logger,
        CancellationToken cancellationToken)
    {
        logger.LogInformation("Received DWG conversion request: {FileName}, size: {Size} bytes", 
            file.FileName, file.Length);

        // 验证文件
        await using var stream = file.OpenReadStream();
        var validationResult = await validationService.ValidateDwgAsync(stream, file.FileName, cancellationToken);
        
        if (!validationResult.IsValid)
        {
            return Results.Problem(
                detail: validationResult.ErrorMessage,
                statusCode: 400,
                title: "Invalid File",
                type: $"/errors/{validationResult.ErrorCode?.ToLowerInvariant()}");
        }

        // 重置流位置
        stream.Position = 0;

        // 解析文件
        var options = new DwgParseOptions(includeXrefs, preserveXData);
        var result = await parserService.ParseAsync(stream, options, cancellationToken);

        var response = new ConversionResponse(
            Guid.NewGuid().ToString(),
            result.Document,
            result.Warnings,
            result.Metadata
        );

        return Results.Ok(response);
    }

    private static async Task<IResult> ConvertDxf(
        IFormFile file,
        bool preserveXData,
        IDxfParserService parserService,
        IFileValidationService validationService,
        ILogger<Program> logger,
        CancellationToken cancellationToken)
    {
        logger.LogInformation("Received DXF conversion request: {FileName}, size: {Size} bytes", 
            file.FileName, file.Length);

        // 验证文件
        await using var stream = file.OpenReadStream();
        var validationResult = await validationService.ValidateDxfAsync(stream, file.FileName, cancellationToken);
        
        if (!validationResult.IsValid)
        {
            return Results.Problem(
                detail: validationResult.ErrorMessage,
                statusCode: 400,
                title: "Invalid File",
                type: $"/errors/{validationResult.ErrorCode?.ToLowerInvariant()}");
        }

        // 重置流位置
        stream.Position = 0;

        // 解析文件
        var options = new DxfParseOptions(preserveXData);
        var result = await parserService.ParseAsync(stream, options, cancellationToken);

        var response = new ConversionResponse(
            Guid.NewGuid().ToString(),
            result.Document,
            result.Warnings,
            result.Metadata
        );

        return Results.Ok(response);
    }
}
