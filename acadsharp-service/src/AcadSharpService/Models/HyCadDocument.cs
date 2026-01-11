namespace AcadSharpService.Models;

/// <summary>
/// 完整的 CAD 文档
/// </summary>
public record HyCadDocument
{
    /// <summary>
    /// 文档版本
    /// </summary>
    public required string Version { get; init; } = "1.0";
    
    /// <summary>
    /// 实体列表
    /// </summary>
    public required List<HyCadEntity> Entities { get; init; }
    
    /// <summary>
    /// 图层列表
    /// </summary>
    public required List<HyCadLayer> Layers { get; init; }
    
    /// <summary>
    /// 块定义列表
    /// </summary>
    public required List<HyCadBlock> Blocks { get; init; }
    
    /// <summary>
    /// 标注样式列表
    /// </summary>
    public required List<HyCadDimensionStyle> DimensionStyles { get; init; }
    
    /// <summary>
    /// 文档元数据
    /// </summary>
    public HyCadDocumentMetadata? Metadata { get; init; }
}

/// <summary>
/// 文档元数据
/// </summary>
public record HyCadDocumentMetadata
{
    /// <summary>
    /// 标题
    /// </summary>
    public string? Title { get; init; }
    
    /// <summary>
    /// 作者
    /// </summary>
    public string? Author { get; init; }
    
    /// <summary>
    /// 注释
    /// </summary>
    public string? Comments { get; init; }
    
    /// <summary>
    /// 创建时间
    /// </summary>
    public DateTimeOffset? CreatedAt { get; init; }
    
    /// <summary>
    /// 修改时间
    /// </summary>
    public DateTimeOffset? ModifiedAt { get; init; }
    
    /// <summary>
    /// 源文件格式
    /// </summary>
    public string? SourceFormat { get; init; }
    
    /// <summary>
    /// 源文件版本
    /// </summary>
    public string? SourceVersion { get; init; }
}
