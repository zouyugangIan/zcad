using System.Diagnostics;
using System.Text.Json;
using AcadSharpService.Json;
using AcadSharpService.Services;
using Microsoft.AspNetCore.Mvc;

namespace AcadSharpService.Middleware;

/// <summary>
/// 异常处理中间件
/// </summary>
public static class ExceptionHandlingMiddleware
{
    /// <summary>
    /// 处理异常并返回 Problem Details 响应
    /// </summary>
    public static async Task HandleExceptionAsync(HttpContext context, Exception exception)
    {
        var logger = context.RequestServices.GetRequiredService<ILogger<Program>>();
        
        var (statusCode, errorType, title, detail) = exception switch
        {
            Microsoft.AspNetCore.Http.BadHttpRequestException badReq => (400, "/errors/bad-request", "Bad Request", badReq.Message),
            FileFormatException => (400, "/errors/invalid-file-format", "Invalid File Format", exception.Message),
            UnsupportedVersionException => (400, "/errors/unsupported-version", "Unsupported Version", exception.Message),
            FileTooLargeException => (413, "/errors/file-too-large", "File Too Large", exception.Message),
            ConversionException => (422, "/errors/conversion-failed", "Conversion Failed", exception.Message),
            JobNotFoundException => (404, "/errors/job-not-found", "Job Not Found", exception.Message),
            OperationCanceledException => (499, "/errors/request-cancelled", "Request Cancelled", "The request was cancelled"),
            _ => (500, "/errors/internal-error", "Internal Server Error", "An unexpected error occurred")
        };

        if (statusCode >= 500)
        {
            logger.LogError(exception, "Unhandled exception: {Message}", exception.Message);
        }
        else
        {
            logger.LogWarning("Request failed: {ErrorType} - {Message}", errorType, exception.Message);
        }

        var problemDetails = new ProblemDetails
        {
            Type = errorType,
            Title = title,
            Status = statusCode,
            Detail = detail,
            Instance = context.Request.Path
        };

        // 添加 Trace ID
        var traceId = Activity.Current?.Id ?? context.TraceIdentifier;
        problemDetails.Extensions["traceId"] = traceId;

        context.Response.StatusCode = statusCode;
        context.Response.ContentType = "application/problem+json";

        await context.Response.WriteAsJsonAsync(
            problemDetails, 
            HyCadJsonContext.Default.ProblemDetails);
    }
}

/// <summary>
/// 不支持的版本异常
/// </summary>
public class UnsupportedVersionException : Exception
{
    public UnsupportedVersionException(string message) : base(message) { }
}

/// <summary>
/// 文件过大异常
/// </summary>
public class FileTooLargeException : Exception
{
    public FileTooLargeException(string message) : base(message) { }
}

/// <summary>
/// 转换异常
/// </summary>
public class ConversionException : Exception
{
    public ConversionException(string message) : base(message) { }
    public ConversionException(string message, Exception innerException) : base(message, innerException) { }
}

/// <summary>
/// 任务未找到异常
/// </summary>
public class JobNotFoundException : Exception
{
    public JobNotFoundException(string jobId) : base($"Job not found: {jobId}") { }
}
