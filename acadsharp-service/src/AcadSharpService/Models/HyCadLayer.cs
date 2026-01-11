namespace AcadSharpService.Models;

/// <summary>
/// 图层定义
/// </summary>
public record HyCadLayer
{
    /// <summary>
    /// 图层名称
    /// </summary>
    public required string Name { get; init; }
    
    /// <summary>
    /// 图层颜色
    /// </summary>
    public required HyCadColor Color { get; init; }
    
    /// <summary>
    /// 线型名称
    /// </summary>
    public required string LinetypeName { get; init; }
    
    /// <summary>
    /// 线宽
    /// </summary>
    public required HyCadLineweight Lineweight { get; init; }
    
    /// <summary>
    /// 是否可见
    /// </summary>
    public bool IsVisible { get; init; } = true;
    
    /// <summary>
    /// 是否冻结
    /// </summary>
    public bool IsFrozen { get; init; } = false;
    
    /// <summary>
    /// 是否锁定
    /// </summary>
    public bool IsLocked { get; init; } = false;
    
    /// <summary>
    /// 是否可打印
    /// </summary>
    public bool IsPlottable { get; init; } = true;
    
    /// <summary>
    /// 图层描述
    /// </summary>
    public string? Description { get; init; }
}
