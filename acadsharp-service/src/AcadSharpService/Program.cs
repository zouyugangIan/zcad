using System.Threading.RateLimiting;
using AcadSharpService.Endpoints;
using AcadSharpService.Infrastructure;
using AcadSharpService.Json;
using AcadSharpService.Middleware;
using AcadSharpService.Services;
using Microsoft.AspNetCore.Diagnostics;
using Microsoft.AspNetCore.Http.Features;
using Microsoft.AspNetCore.RateLimiting;
using OpenTelemetry.Metrics;
using OpenTelemetry.Resources;
using OpenTelemetry.Trace;
using Scalar.AspNetCore;
using Serilog;

var builder = WebApplication.CreateSlimBuilder(args);

// 配置 Serilog
Log.Logger = new LoggerConfiguration()
    .ReadFrom.Configuration(builder.Configuration)
    .Enrich.FromLogContext()
    .WriteTo.Console(outputTemplate: "[{Timestamp:HH:mm:ss} {Level:u3}] {Message:lj} {Properties:j}{NewLine}{Exception}")
    .CreateLogger();

builder.Host.UseSerilog();

// 配置 JSON 序列化 (使用 Source Generator)
builder.Services.ConfigureHttpJsonOptions(options =>
{
    options.SerializerOptions.TypeInfoResolverChain.Insert(0, HyCadJsonContext.Default);
});

// 配置文件上传大小限制
builder.Services.Configure<FormOptions>(options =>
{
    options.MultipartBodyLengthLimit = 200 * 1024 * 1024; // 200MB
});

// 配置 CORS
builder.Services.AddCors(options =>
{
    options.AddDefaultPolicy(policy =>
    {
        policy.AllowAnyOrigin()
              .AllowAnyMethod()
              .AllowAnyHeader();
    });
});

// 配置 OpenAPI
builder.Services.AddOpenApi(options =>
{
    options.AddDocumentTransformer((document, context, ct) =>
    {
        document.Info = new()
        {
            Title = "ACadSharp Service API",
            Version = "v1",
            Description = "DWG/DXF file conversion service for Hy-CAD Cloud"
        };
        return Task.CompletedTask;
    });
});

// 配置 OpenTelemetry
builder.Services.AddOpenTelemetry()
    .ConfigureResource(resource => resource.AddService("AcadSharpService"))
    .WithTracing(tracing => tracing
        .AddAspNetCoreInstrumentation()
        .AddHttpClientInstrumentation()
        .AddOtlpExporter())
    .WithMetrics(metrics => metrics
        .AddAspNetCoreInstrumentation()
        .AddHttpClientInstrumentation()
        .AddPrometheusExporter());

// 配置限流
builder.Services.AddRateLimiter(options =>
{
    options.AddFixedWindowLimiter("fixed", config =>
    {
        config.Window = TimeSpan.FromMinutes(1);
        config.PermitLimit = 100;
        config.QueueLimit = 10;
    });
});

// 配置健康检查
builder.Services.AddHealthChecks();

// 注册服务
builder.Services.AddSingleton<IDwgParserService, DwgParserService>();
builder.Services.AddSingleton<IDxfParserService, DxfParserService>();
builder.Services.AddSingleton<IExportService, ExportService>();
builder.Services.AddSingleton<IJobQueueService, JobQueueService>();
builder.Services.AddSingleton<IFileValidationService, FileValidationService>();

// 注册实体转换器
builder.Services.AddEntityConverters();

// 注册后台任务处理器
builder.Services.AddHostedService<BackgroundJobProcessor>();

var app = builder.Build();

// 配置中间件管道
app.UseExceptionHandler(exceptionApp =>
{
    exceptionApp.Run(async context =>
    {
        var exceptionFeature = context.Features.Get<IExceptionHandlerFeature>();
        if (exceptionFeature != null)
        {
            await ExceptionHandlingMiddleware.HandleExceptionAsync(context, exceptionFeature.Error);
        }
    });
});

app.UseSerilogRequestLogging();
app.UseCors();
app.UseRateLimiter();

// 配置 OpenAPI 端点
app.MapOpenApi();
app.MapScalarApiReference();

// 配置 Prometheus 指标端点
app.MapPrometheusScrapingEndpoint("/metrics");

// 配置健康检查端点
app.MapHealthEndpoints();

// 配置 API 端点
app.MapConvertEndpoints();
app.MapExportEndpoints();
app.MapJobEndpoints();

app.Run();

// 用于集成测试
public partial class Program { }
