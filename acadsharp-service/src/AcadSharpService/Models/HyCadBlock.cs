namespace AcadSharpService.Models;

/// <summary>
/// 块定义
/// </summary>
public record HyCadBlock
{
    /// <summary>
    /// 块名称
    /// </summary>
    public required string Name { get; init; }
    
    /// <summary>
    /// 基点
    /// </summary>
    public required HyCadPoint2D BasePoint { get; init; }
    
    /// <summary>
    /// 块内实体列表
    /// </summary>
    public required List<HyCadEntity> Entities { get; init; }
    
    /// <summary>
    /// 是否为匿名块
    /// </summary>
    public bool IsAnonymous { get; init; } = false;
    
    /// <summary>
    /// 是否为外部参照
    /// </summary>
    public bool IsXref { get; init; } = false;
    
    /// <summary>
    /// 外部参照路径 (仅当 IsXref 为 true 时有效)
    /// </summary>
    public string? XrefPath { get; init; }
    
    /// <summary>
    /// 块描述
    /// </summary>
    public string? Description { get; init; }
    
    /// <summary>
    /// 属性定义列表
    /// </summary>
    public List<HyCadAttributeDefinition>? AttributeDefinitions { get; init; }
}

/// <summary>
/// 属性定义
/// </summary>
public record HyCadAttributeDefinition
{
    /// <summary>
    /// 属性标签
    /// </summary>
    public required string Tag { get; init; }
    
    /// <summary>
    /// 提示文本
    /// </summary>
    public required string Prompt { get; init; }
    
    /// <summary>
    /// 默认值
    /// </summary>
    public required string DefaultValue { get; init; }
    
    /// <summary>
    /// 插入点
    /// </summary>
    public required HyCadPoint2D InsertionPoint { get; init; }
    
    /// <summary>
    /// 文本高度
    /// </summary>
    public required double Height { get; init; }
    
    /// <summary>
    /// 是否可见
    /// </summary>
    public bool Visible { get; init; } = true;
    
    /// <summary>
    /// 是否为常量
    /// </summary>
    public bool IsConstant { get; init; } = false;
    
    /// <summary>
    /// 是否需要验证
    /// </summary>
    public bool IsVerify { get; init; } = false;
    
    /// <summary>
    /// 是否预设
    /// </summary>
    public bool IsPreset { get; init; } = false;
}
