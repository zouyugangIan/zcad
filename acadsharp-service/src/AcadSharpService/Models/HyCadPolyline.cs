namespace AcadSharpService.Models;

/// <summary>
/// 多段线实体 - 支持直线段和弧段 (通过 bulge 值)
/// </summary>
public record HyCadPolyline : HyCadEntity
{
    /// <summary>
    /// 顶点列表
    /// </summary>
    public required List<HyCadPoint2D> Points { get; init; }
    
    /// <summary>
    /// Bulge 值列表 - 每个值对应一个顶点到下一个顶点的弧度
    /// bulge = tan(θ/4)，其中 θ 是弧的包含角
    /// 正值表示逆时针弧，负值表示顺时针弧
    /// 0 表示直线段
    /// </summary>
    public required List<double> Bulges { get; init; }
    
    /// <summary>
    /// 是否闭合
    /// </summary>
    public required bool Closed { get; init; }
    
    /// <summary>
    /// 全局宽度 (可选)
    /// </summary>
    public double? ConstantWidth { get; init; }
    
    /// <summary>
    /// 起始宽度列表 (可选，用于变宽多段线)
    /// </summary>
    public List<double>? StartWidths { get; init; }
    
    /// <summary>
    /// 结束宽度列表 (可选，用于变宽多段线)
    /// </summary>
    public List<double>? EndWidths { get; init; }
}
