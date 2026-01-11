namespace AcadSharpService.Models;

/// <summary>
/// 标注类型
/// </summary>
public enum HyCadDimensionType
{
    Linear,
    Aligned,
    Angular,
    Radial,
    Diameter,
    Ordinate,
    ArcLength
}

/// <summary>
/// 标注实体
/// </summary>
public record HyCadDimension : HyCadEntity
{
    /// <summary>
    /// 标注类型
    /// </summary>
    public required HyCadDimensionType DimensionType { get; init; }
    
    /// <summary>
    /// 定义点 (标注线位置)
    /// </summary>
    public required HyCadPoint2D DefinitionPoint { get; init; }
    
    /// <summary>
    /// 文本中点
    /// </summary>
    public required HyCadPoint2D TextMidpoint { get; init; }
    
    /// <summary>
    /// 第一定义点 (用于线性/对齐标注)
    /// </summary>
    public HyCadPoint2D? DefinitionPoint1 { get; init; }
    
    /// <summary>
    /// 第二定义点 (用于线性/对齐标注)
    /// </summary>
    public HyCadPoint2D? DefinitionPoint2 { get; init; }
    
    /// <summary>
    /// 第三定义点 (用于角度标注)
    /// </summary>
    public HyCadPoint2D? DefinitionPoint3 { get; init; }
    
    /// <summary>
    /// 圆心点 (用于半径/直径标注)
    /// </summary>
    public HyCadPoint2D? CenterPoint { get; init; }
    
    /// <summary>
    /// 标注文本 (空字符串表示使用测量值)
    /// </summary>
    public required string Text { get; init; }
    
    /// <summary>
    /// 文本旋转角度 (弧度)
    /// </summary>
    public required double TextRotation { get; init; }
    
    /// <summary>
    /// 标注样式名称
    /// </summary>
    public required string DimensionStyleName { get; init; }
    
    /// <summary>
    /// 测量值
    /// </summary>
    public required double Measurement { get; init; }
    
    /// <summary>
    /// 标注线旋转角度 (用于线性标注)
    /// </summary>
    public double? DimensionRotation { get; init; }
}
