using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 实体转换器接口
/// </summary>
public interface IEntityConverter
{
    /// <summary>
    /// 是否支持该 ACadSharp 实体类型
    /// </summary>
    bool CanConvertFromAcad(Type acadEntityType);
    
    /// <summary>
    /// 是否支持该 HyCad 实体类型
    /// </summary>
    bool CanConvertFromHyCad(Type hyCadEntityType);
    
    /// <summary>
    /// ACadSharp 实体 → HyCad 实体
    /// </summary>
    HyCadEntity? ToHyCad(ACadSharp.Entities.Entity acadEntity, ConversionContext context);
    
    /// <summary>
    /// HyCad 实体 → ACadSharp 实体
    /// </summary>
    ACadSharp.Entities.Entity? ToAcad(HyCadEntity hyCadEntity, ConversionContext context, CadDocument document);
}

/// <summary>
/// 泛型实体转换器接口
/// </summary>
public interface IEntityConverter<TAcadEntity, THyCadEntity> : IEntityConverter
    where TAcadEntity : ACadSharp.Entities.Entity
    where THyCadEntity : HyCadEntity
{
    /// <summary>
    /// ACadSharp 实体 → HyCad 实体 (类型安全版本)
    /// </summary>
    THyCadEntity ToHyCadTyped(TAcadEntity acadEntity, ConversionContext context);
    
    /// <summary>
    /// HyCad 实体 → ACadSharp 实体 (类型安全版本)
    /// </summary>
    TAcadEntity ToAcadTyped(THyCadEntity hyCadEntity, ConversionContext context, CadDocument document);
}

/// <summary>
/// 转换上下文
/// </summary>
public class ConversionContext
{
    public Dictionary<string, HyCadLayer> Layers { get; init; } = new();
    public Dictionary<string, HyCadBlock> Blocks { get; init; } = new();
    public Dictionary<string, HyCadDimensionStyle> DimStyles { get; init; } = new();
    public List<ConversionWarning> Warnings { get; } = new();
}
