namespace AcadSharpService.Services;

/// <summary>
/// 文件验证服务接口
/// </summary>
public interface IFileValidationService
{
    /// <summary>
    /// 验证文件是否为有效的 DWG 文件
    /// </summary>
    Task<FileValidationResult> ValidateDwgAsync(Stream fileStream, string fileName, CancellationToken cancellationToken = default);
    
    /// <summary>
    /// 验证文件是否为有效的 DXF 文件
    /// </summary>
    Task<FileValidationResult> ValidateDxfAsync(Stream fileStream, string fileName, CancellationToken cancellationToken = default);
}

/// <summary>
/// 文件验证结果
/// </summary>
public record FileValidationResult(
    bool IsValid,
    string? ErrorCode = null,
    string? ErrorMessage = null
);
