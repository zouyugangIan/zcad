namespace AcadSharpService.Models;

/// <summary>
/// 文本对齐方式
/// </summary>
public enum HyCadTextAlignment
{
    Left,
    Center,
    Right,
    Aligned,
    Middle,
    Fit,
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleCenter,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight
}

/// <summary>
/// 单行文本实体
/// </summary>
public record HyCadText : HyCadEntity
{
    /// <summary>
    /// 文本内容
    /// </summary>
    public required string Content { get; init; }
    
    /// <summary>
    /// 插入点
    /// </summary>
    public required HyCadPoint2D InsertionPoint { get; init; }
    
    /// <summary>
    /// 文本高度
    /// </summary>
    public required double Height { get; init; }
    
    /// <summary>
    /// 旋转角度 (弧度)
    /// </summary>
    public required double Rotation { get; init; }
    
    /// <summary>
    /// 宽度因子
    /// </summary>
    public double WidthFactor { get; init; } = 1.0;
    
    /// <summary>
    /// 倾斜角度 (弧度)
    /// </summary>
    public double ObliqueAngle { get; init; } = 0;
    
    /// <summary>
    /// 文本样式名称
    /// </summary>
    public string? StyleName { get; init; }
    
    /// <summary>
    /// 对齐方式
    /// </summary>
    public HyCadTextAlignment Alignment { get; init; } = HyCadTextAlignment.Left;
    
    /// <summary>
    /// 对齐点 (用于非左对齐文本)
    /// </summary>
    public HyCadPoint2D? AlignmentPoint { get; init; }
}

/// <summary>
/// 多行文本实体
/// </summary>
public record HyCadMText : HyCadEntity
{
    /// <summary>
    /// 文本内容 (可包含格式代码)
    /// </summary>
    public required string Content { get; init; }
    
    /// <summary>
    /// 插入点
    /// </summary>
    public required HyCadPoint2D InsertionPoint { get; init; }
    
    /// <summary>
    /// 文本高度
    /// </summary>
    public required double Height { get; init; }
    
    /// <summary>
    /// 参考矩形宽度
    /// </summary>
    public required double ReferenceRectangleWidth { get; init; }
    
    /// <summary>
    /// 旋转角度 (弧度)
    /// </summary>
    public double Rotation { get; init; } = 0;
    
    /// <summary>
    /// 行间距因子
    /// </summary>
    public double LineSpacingFactor { get; init; } = 1.0;
    
    /// <summary>
    /// 文本样式名称
    /// </summary>
    public string? StyleName { get; init; }
    
    /// <summary>
    /// 附着点 (1-9，对应九宫格位置)
    /// </summary>
    public int AttachmentPoint { get; init; } = 1;
}
