using System.Text.Json.Serialization;

namespace AcadSharpService.Models;

/// <summary>
/// 填充图案类型
/// </summary>
public enum HyCadHatchPatternType
{
    UserDefined,
    Predefined,
    Custom
}

/// <summary>
/// 边界路径类型
/// </summary>
public enum HyCadBoundaryPathType
{
    Polyline,
    Circle,
    Ellipse,
    Spline
}

/// <summary>
/// 边界路径基类
/// </summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "pathType")]
[JsonDerivedType(typeof(HyCadPolylineBoundary), "Polyline")]
[JsonDerivedType(typeof(HyCadCircleBoundary), "Circle")]
[JsonDerivedType(typeof(HyCadEllipseBoundary), "Ellipse")]
public abstract record HyCadBoundaryPath;

/// <summary>
/// 多段线边界
/// </summary>
public record HyCadPolylineBoundary : HyCadBoundaryPath
{
    public required List<HyCadPoint2D> Points { get; init; }
    public required List<double> Bulges { get; init; }
    public required bool Closed { get; init; }
}

/// <summary>
/// 圆边界
/// </summary>
public record HyCadCircleBoundary : HyCadBoundaryPath
{
    public required HyCadPoint2D Center { get; init; }
    public required double Radius { get; init; }
}

/// <summary>
/// 椭圆边界
/// </summary>
public record HyCadEllipseBoundary : HyCadBoundaryPath
{
    public required HyCadPoint2D Center { get; init; }
    public required HyCadPoint2D MajorAxis { get; init; }
    public required double MinorAxisRatio { get; init; }
    public required double StartAngle { get; init; }
    public required double EndAngle { get; init; }
}

/// <summary>
/// 填充实体
/// </summary>
public record HyCadHatch : HyCadEntity
{
    /// <summary>
    /// 边界路径列表
    /// </summary>
    public required List<HyCadBoundaryPath> BoundaryPaths { get; init; }
    
    /// <summary>
    /// 图案名称
    /// </summary>
    public required string PatternName { get; init; }
    
    /// <summary>
    /// 是否实体填充
    /// </summary>
    public required bool SolidFill { get; init; }
    
    /// <summary>
    /// 图案类型
    /// </summary>
    public required HyCadHatchPatternType PatternType { get; init; }
    
    /// <summary>
    /// 图案角度 (弧度)
    /// </summary>
    public required double PatternAngle { get; init; }
    
    /// <summary>
    /// 图案比例
    /// </summary>
    public required double PatternScale { get; init; }
    
    /// <summary>
    /// 是否关联边界
    /// </summary>
    public bool Associative { get; init; } = true;
}
