using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 实体转换器基类
/// </summary>
public abstract class EntityConverterBase<TAcadEntity, THyCadEntity> : IEntityConverter<TAcadEntity, THyCadEntity>
    where TAcadEntity : ACadSharp.Entities.Entity
    where THyCadEntity : HyCadEntity
{
    public bool CanConvertFromAcad(Type acadEntityType) => acadEntityType == typeof(TAcadEntity);
    
    public bool CanConvertFromHyCad(Type hyCadEntityType) => hyCadEntityType == typeof(THyCadEntity);

    public HyCadEntity? ToHyCad(ACadSharp.Entities.Entity acadEntity, ConversionContext context)
    {
        if (acadEntity is TAcadEntity typedEntity)
        {
            return ToHyCadTyped(typedEntity, context);
        }
        return null;
    }

    public ACadSharp.Entities.Entity? ToAcad(HyCadEntity hyCadEntity, ConversionContext context, CadDocument document)
    {
        if (hyCadEntity is THyCadEntity typedEntity)
        {
            return ToAcadTyped(typedEntity, context, document);
        }
        return null;
    }

    public abstract THyCadEntity ToHyCadTyped(TAcadEntity acadEntity, ConversionContext context);
    
    public abstract TAcadEntity ToAcadTyped(THyCadEntity hyCadEntity, ConversionContext context, CadDocument document);

    /// <summary>
    /// 转换通用实体属性 (ACadSharp → HyCad)
    /// </summary>
    protected static (Guid Id, string Layer, HyCadLineStyle Style, string? Handle) ConvertCommonProperties(
        ACadSharp.Entities.Entity entity)
    {
        return (
            Guid.NewGuid(),
            entity.Layer?.Name ?? "0",
            new HyCadLineStyle
            {
                Color = ConvertColor(entity.Color),
                Width = 0,
                LineType = HyCadLineType.Solid,
                Lineweight = ConvertLineweight(entity.LineWeight),
                LinetypeName = entity.LineType?.Name
            },
            entity.Handle.ToString()
        );
    }

    /// <summary>
    /// 应用通用实体属性 (HyCad → ACadSharp)
    /// </summary>
    protected static void ApplyCommonProperties(
        ACadSharp.Entities.Entity entity,
        HyCadEntity hyCadEntity,
        CadDocument document)
    {
        // 设置图层
        if (document.Layers.TryGetValue(hyCadEntity.Layer, out var layer))
        {
            entity.Layer = layer;
        }

        // 设置颜色
        entity.Color = ConvertColor(hyCadEntity.Style.Color);
        
        // 设置线宽
        entity.LineWeight = ConvertLineweight(hyCadEntity.Style.Lineweight);
        
        // 设置线型
        if (!string.IsNullOrEmpty(hyCadEntity.Style.LinetypeName) && 
            document.LineTypes.TryGetValue(hyCadEntity.Style.LinetypeName, out var lineType))
        {
            entity.LineType = lineType;
        }
    }

    protected static HyCadColor ConvertColor(ACadSharp.Color color)
    {
        if (color.IsByLayer)
            return HyCadColorByLayer.Instance;
        if (color.IsByBlock)
            return HyCadColorByBlock.Instance;
        if (color.IsTrueColor)
            return new HyCadColorRgb(color.R, color.G, color.B);
        
        return new HyCadColorIndex((byte)color.Index);
    }

    protected static ACadSharp.Color ConvertColor(HyCadColor color)
    {
        return color switch
        {
            HyCadColorByLayer => ACadSharp.Color.ByLayer,
            HyCadColorByBlock => ACadSharp.Color.ByBlock,
            HyCadColorIndex idx => new ACadSharp.Color(idx.Index),
            HyCadColorRgb rgb => new ACadSharp.Color(rgb.R, rgb.G, rgb.B),
            _ => ACadSharp.Color.ByLayer
        };
    }

    protected static HyCadLineweight ConvertLineweight(LineWeightType lineweight)
    {
        return lineweight switch
        {
            LineWeightType.ByLayer => HyCadLineweightByLayer.Instance,
            LineWeightType.ByBlock => HyCadLineweightByBlock.Instance,
            LineWeightType.Default => HyCadLineweightDefault.Instance,
            _ => new HyCadLineweightValue((float)lineweight / 100f)
        };
    }

    protected static LineWeightType ConvertLineweight(HyCadLineweight lineweight)
    {
        return lineweight switch
        {
            HyCadLineweightByLayer => LineWeightType.ByLayer,
            HyCadLineweightByBlock => LineWeightType.ByBlock,
            HyCadLineweightDefault => LineWeightType.Default,
            HyCadLineweightValue v => (LineWeightType)(int)(v.Millimeters * 100),
            _ => LineWeightType.ByLayer
        };
    }
}
