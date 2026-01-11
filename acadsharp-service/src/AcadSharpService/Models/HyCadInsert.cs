namespace AcadSharpService.Models;

/// <summary>
/// 块引用实体
/// </summary>
public record HyCadInsert : HyCadEntity
{
    /// <summary>
    /// 块名称
    /// </summary>
    public required string BlockName { get; init; }
    
    /// <summary>
    /// 插入点
    /// </summary>
    public required HyCadPoint2D InsertionPoint { get; init; }
    
    /// <summary>
    /// X 方向缩放因子
    /// </summary>
    public required double ScaleX { get; init; }
    
    /// <summary>
    /// Y 方向缩放因子
    /// </summary>
    public required double ScaleY { get; init; }
    
    /// <summary>
    /// Z 方向缩放因子
    /// </summary>
    public double ScaleZ { get; init; } = 1.0;
    
    /// <summary>
    /// 旋转角度 (弧度)
    /// </summary>
    public required double Rotation { get; init; }
    
    /// <summary>
    /// 列数 (用于阵列插入)
    /// </summary>
    public int ColumnCount { get; init; } = 1;
    
    /// <summary>
    /// 行数 (用于阵列插入)
    /// </summary>
    public int RowCount { get; init; } = 1;
    
    /// <summary>
    /// 列间距
    /// </summary>
    public double ColumnSpacing { get; init; } = 0;
    
    /// <summary>
    /// 行间距
    /// </summary>
    public double RowSpacing { get; init; } = 0;
    
    /// <summary>
    /// 属性值列表
    /// </summary>
    public List<HyCadAttribute>? Attributes { get; init; }
}

/// <summary>
/// 块属性
/// </summary>
public record HyCadAttribute
{
    /// <summary>
    /// 属性标签
    /// </summary>
    public required string Tag { get; init; }
    
    /// <summary>
    /// 属性值
    /// </summary>
    public required string Value { get; init; }
    
    /// <summary>
    /// 插入点
    /// </summary>
    public required HyCadPoint2D InsertionPoint { get; init; }
    
    /// <summary>
    /// 文本高度
    /// </summary>
    public required double Height { get; init; }
    
    /// <summary>
    /// 旋转角度
    /// </summary>
    public double Rotation { get; init; } = 0;
    
    /// <summary>
    /// 是否可见
    /// </summary>
    public bool Visible { get; init; } = true;
}
