namespace AcadSharpService.Models;

/// <summary>
/// 样条曲线实体 - NURBS 曲线
/// </summary>
public record HyCadSpline : HyCadEntity
{
    /// <summary>
    /// 控制点列表
    /// </summary>
    public required List<HyCadPoint2D> ControlPoints { get; init; }
    
    /// <summary>
    /// 曲线阶数 (通常为 3，即三次样条)
    /// </summary>
    public required int Degree { get; init; }
    
    /// <summary>
    /// 是否闭合
    /// </summary>
    public required bool Closed { get; init; }
    
    /// <summary>
    /// 节点向量
    /// </summary>
    public required List<double> Knots { get; init; }
    
    /// <summary>
    /// 权重列表 (可选，null 表示非有理样条)
    /// </summary>
    public List<double>? Weights { get; init; }
    
    /// <summary>
    /// 拟合点列表 (可选，用于拟合样条)
    /// </summary>
    public List<HyCadPoint2D>? FitPoints { get; init; }
    
    /// <summary>
    /// 起始切向量 (可选)
    /// </summary>
    public HyCadPoint2D? StartTangent { get; init; }
    
    /// <summary>
    /// 结束切向量 (可选)
    /// </summary>
    public HyCadPoint2D? EndTangent { get; init; }
}
