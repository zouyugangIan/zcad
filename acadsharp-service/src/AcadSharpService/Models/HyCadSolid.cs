namespace AcadSharpService.Models;

/// <summary>
/// 实体填充 (2D Solid) - 三角形或四边形填充
/// </summary>
public record HyCadSolid : HyCadEntity
{
    /// <summary>
    /// 第一个角点
    /// </summary>
    public required HyCadPoint2D Point1 { get; init; }
    
    /// <summary>
    /// 第二个角点
    /// </summary>
    public required HyCadPoint2D Point2 { get; init; }
    
    /// <summary>
    /// 第三个角点
    /// </summary>
    public required HyCadPoint2D Point3 { get; init; }
    
    /// <summary>
    /// 第四个角点 (与 Point3 相同时为三角形)
    /// </summary>
    public required HyCadPoint2D Point4 { get; init; }
}

/// <summary>
/// 引线实体
/// </summary>
public record HyCadLeader : HyCadEntity
{
    /// <summary>
    /// 引线顶点列表
    /// </summary>
    public required List<HyCadPoint2D> Vertices { get; init; }
    
    /// <summary>
    /// 是否有箭头
    /// </summary>
    public bool HasArrowhead { get; init; } = true;
    
    /// <summary>
    /// 箭头大小
    /// </summary>
    public double ArrowheadSize { get; init; } = 2.5;
    
    /// <summary>
    /// 引线路径类型 (0=直线, 1=样条)
    /// </summary>
    public int PathType { get; init; } = 0;
    
    /// <summary>
    /// 关联的注释文本
    /// </summary>
    public string? AnnotationText { get; init; }
    
    /// <summary>
    /// 标注样式名称
    /// </summary>
    public string? DimensionStyleName { get; init; }
}
