namespace AcadSharpService.Services;

/// <summary>
/// 文件验证服务实现
/// </summary>
public class FileValidationService : IFileValidationService
{
    private readonly ILogger<FileValidationService> _logger;
    private readonly IConfiguration _configuration;

    // DWG 文件魔数 (AC10xx)
    private static readonly byte[] DwgMagicBytes = "AC10"u8.ToArray();
    
    // DXF ASCII 文件开头
    private static readonly string[] DxfAsciiHeaders = ["0", "SECTION"];

    public FileValidationService(
        ILogger<FileValidationService> logger,
        IConfiguration configuration)
    {
        _logger = logger;
        _configuration = configuration;
    }

    public async Task<FileValidationResult> ValidateDwgAsync(
        Stream fileStream, 
        string fileName, 
        CancellationToken cancellationToken = default)
    {
        // 检查文件扩展名
        if (!fileName.EndsWith(".dwg", StringComparison.OrdinalIgnoreCase))
        {
            return new FileValidationResult(false, "INVALID_EXTENSION", "File must have .dwg extension");
        }

        // 检查文件大小
        var maxSizeMb = _configuration.GetValue<int>("FileUpload:MaxFileSizeMB", 200);
        var maxSizeBytes = maxSizeMb * 1024L * 1024L;
        
        if (fileStream.Length > maxSizeBytes)
        {
            return new FileValidationResult(false, "FILE_TOO_LARGE", $"File size exceeds {maxSizeMb}MB limit");
        }

        if (fileStream.Length < 6)
        {
            return new FileValidationResult(false, "FILE_TOO_SMALL", "File is too small to be a valid DWG");
        }

        // 检查文件头 (魔数)
        var header = new byte[6];
        var originalPosition = fileStream.Position;
        
        try
        {
            fileStream.Position = 0;
            await fileStream.ReadExactlyAsync(header, cancellationToken);
            fileStream.Position = originalPosition;
        }
        catch (Exception ex)
        {
            _logger.LogWarning(ex, "Failed to read file header");
            return new FileValidationResult(false, "READ_ERROR", "Failed to read file header");
        }

        // 验证 DWG 魔数
        if (!header.AsSpan(0, 4).SequenceEqual(DwgMagicBytes))
        {
            return new FileValidationResult(false, "INVALID_FORMAT", "File is not a valid DWG file (invalid magic bytes)");
        }

        _logger.LogDebug("DWG file validated: {FileName}, size: {Size} bytes", fileName, fileStream.Length);
        
        return new FileValidationResult(true);
    }

    public async Task<FileValidationResult> ValidateDxfAsync(
        Stream fileStream, 
        string fileName, 
        CancellationToken cancellationToken = default)
    {
        // 检查文件扩展名
        if (!fileName.EndsWith(".dxf", StringComparison.OrdinalIgnoreCase))
        {
            return new FileValidationResult(false, "INVALID_EXTENSION", "File must have .dxf extension");
        }

        // 检查文件大小
        var maxSizeMb = _configuration.GetValue<int>("FileUpload:MaxFileSizeMB", 200);
        var maxSizeBytes = maxSizeMb * 1024L * 1024L;
        
        if (fileStream.Length > maxSizeBytes)
        {
            return new FileValidationResult(false, "FILE_TOO_LARGE", $"File size exceeds {maxSizeMb}MB limit");
        }

        if (fileStream.Length < 10)
        {
            return new FileValidationResult(false, "FILE_TOO_SMALL", "File is too small to be a valid DXF");
        }

        // 检查是否为 ASCII DXF 或 Binary DXF
        var header = new byte[22];
        var originalPosition = fileStream.Position;
        
        try
        {
            fileStream.Position = 0;
            var bytesRead = await fileStream.ReadAsync(header, cancellationToken);
            fileStream.Position = originalPosition;

            if (bytesRead < 10)
            {
                return new FileValidationResult(false, "READ_ERROR", "Failed to read file header");
            }
        }
        catch (Exception ex)
        {
            _logger.LogWarning(ex, "Failed to read file header");
            return new FileValidationResult(false, "READ_ERROR", "Failed to read file header");
        }

        // 检查 Binary DXF 签名
        var binaryDxfSignature = "AutoCAD Binary DXF"u8;
        if (header.AsSpan(0, Math.Min(18, header.Length)).SequenceEqual(binaryDxfSignature[..Math.Min(18, header.Length)]))
        {
            _logger.LogDebug("Binary DXF file validated: {FileName}", fileName);
            return new FileValidationResult(true);
        }

        // 检查 ASCII DXF (应该以 "0" 或空白开头)
        var headerText = System.Text.Encoding.ASCII.GetString(header).TrimStart();
        if (headerText.StartsWith("0") || headerText.StartsWith("SECTION", StringComparison.OrdinalIgnoreCase))
        {
            _logger.LogDebug("ASCII DXF file validated: {FileName}", fileName);
            return new FileValidationResult(true);
        }

        return new FileValidationResult(false, "INVALID_FORMAT", "File is not a valid DXF file");
    }
}
