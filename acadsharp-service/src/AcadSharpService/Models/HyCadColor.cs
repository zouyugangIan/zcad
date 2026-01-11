using System.Text.Json.Serialization;

namespace AcadSharpService.Models;

/// <summary>
/// 颜色基类 - 支持多态 JSON 序列化
/// </summary>
[JsonPolymorphic(TypeDiscriminatorPropertyName = "type")]
[JsonDerivedType(typeof(HyCadColorIndex), "Index")]
[JsonDerivedType(typeof(HyCadColorRgb), "Rgb")]
[JsonDerivedType(typeof(HyCadColorByLayer), "ByLayer")]
[JsonDerivedType(typeof(HyCadColorByBlock), "ByBlock")]
public abstract record HyCadColor;

/// <summary>
/// ACI 索引颜色 (1-255)
/// </summary>
public record HyCadColorIndex(byte Index) : HyCadColor;

/// <summary>
/// RGB 真彩色
/// </summary>
public record HyCadColorRgb(byte R, byte G, byte B) : HyCadColor;

/// <summary>
/// 随层颜色
/// </summary>
public record HyCadColorByLayer : HyCadColor
{
    public static HyCadColorByLayer Instance { get; } = new();
}

/// <summary>
/// 随块颜色
/// </summary>
public record HyCadColorByBlock : HyCadColor
{
    public static HyCadColorByBlock Instance { get; } = new();
}
