using System.Text.Json.Serialization;

namespace AcadSharpService.Models;

/// <summary>
/// 实体基类 - 使用 discriminated union 模式支持多态 JSON 序列化
/// </summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadLine), "Line")]
[JsonDerivedType(typeof(HyCadCircle), "Circle")]
[JsonDerivedType(typeof(HyCadArc), "Arc")]
[JsonDerivedType(typeof(HyCadPolyline), "Polyline")]
[JsonDerivedType(typeof(HyCadEllipse), "Ellipse")]
[JsonDerivedType(typeof(HyCadText), "Text")]
[JsonDerivedType(typeof(HyCadMText), "MText")]
[JsonDerivedType(typeof(HyCadPoint), "Point")]
[JsonDerivedType(typeof(HyCadSpline), "Spline")]
[JsonDerivedType(typeof(HyCadHatch), "Hatch")]
[JsonDerivedType(typeof(HyCadDimension), "Dimension")]
[JsonDerivedType(typeof(HyCadInsert), "Insert")]
[JsonDerivedType(typeof(HyCadSolid), "Solid")]
[JsonDerivedType(typeof(HyCadLeader), "Leader")]
public abstract record HyCadEntity
{
    public required Guid Id { get; init; }
    public required string Layer { get; init; }
    public required HyCadLineStyle Style { get; init; }
    public string? Handle { get; init; }
}

/// <summary>
/// 直线实体
/// </summary>
public record HyCadLine : HyCadEntity
{
    public required HyCadPoint2D Start { get; init; }
    public required HyCadPoint2D End { get; init; }
}

/// <summary>
/// 圆实体
/// </summary>
public record HyCadCircle : HyCadEntity
{
    public required HyCadPoint2D Center { get; init; }
    public required double Radius { get; init; }
}

/// <summary>
/// 圆弧实体
/// </summary>
public record HyCadArc : HyCadEntity
{
    public required HyCadPoint2D Center { get; init; }
    public required double Radius { get; init; }
    public required double StartAngle { get; init; }  // radians
    public required double EndAngle { get; init; }    // radians
}

/// <summary>
/// 椭圆实体
/// </summary>
public record HyCadEllipse : HyCadEntity
{
    public required HyCadPoint2D Center { get; init; }
    public required HyCadPoint2D MajorAxisEndpoint { get; init; }
    public required double RadiusRatio { get; init; }
    public required double StartAngle { get; init; }
    public required double EndAngle { get; init; }
}

/// <summary>
/// 点实体
/// </summary>
public record HyCadPoint : HyCadEntity
{
    public required HyCadPoint2D Position { get; init; }
}
