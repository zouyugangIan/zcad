using System.Text.Json.Serialization;

namespace AcadSharpService.Models;

/// <summary>
/// 线型枚举
/// </summary>
public enum HyCadLineType
{
    Solid,
    Dashed,
    Dotted,
    DashDot,
    DashDotDot,
    Center,
    Hidden,
    Phantom
}

/// <summary>
/// 线宽基类 - 支持多态 JSON 序列化
/// </summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadLineweightByLayer), "ByLayer")]
[JsonDerivedType(typeof(HyCadLineweightByBlock), "ByBlock")]
[JsonDerivedType(typeof(HyCadLineweightDefault), "Default")]
[JsonDerivedType(typeof(HyCadLineweightValue), "Value")]
public abstract record HyCadLineweight;

public record HyCadLineweightByLayer : HyCadLineweight
{
    public static HyCadLineweightByLayer Instance { get; } = new();
}

public record HyCadLineweightByBlock : HyCadLineweight
{
    public static HyCadLineweightByBlock Instance { get; } = new();
}

public record HyCadLineweightDefault : HyCadLineweight
{
    public static HyCadLineweightDefault Instance { get; } = new();
}

public record HyCadLineweightValue(float Millimeters) : HyCadLineweight;

/// <summary>
/// 线型样式
/// </summary>
public record HyCadLineStyle
{
    public required HyCadColor Color { get; init; }
    public required float Width { get; init; }
    public required HyCadLineType LineType { get; init; }
    public required HyCadLineweight Lineweight { get; init; }
    public string? LinetypeName { get; init; }
    
    public static HyCadLineStyle Default => new()
    {
        Color = HyCadColorByLayer.Instance,
        Width = 0,
        LineType = HyCadLineType.Solid,
        Lineweight = HyCadLineweightByLayer.Instance
    };
}
