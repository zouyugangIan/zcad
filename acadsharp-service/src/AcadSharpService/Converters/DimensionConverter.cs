using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 标注实体转换器 - 支持所有标注类型
/// </summary>
public class DimensionConverter : IEntityConverter<Dimension, HyCadDimension>
{
    public bool CanConvertFromAcad(Type acadEntityType) => 
        typeof(Dimension).IsAssignableFrom(acadEntityType);
    
    public bool CanConvertFromHyCad(Type hyCadEntityType) => 
        hyCadEntityType == typeof(HyCadDimension);

    public HyCadEntity? ToHyCad(ACadSharp.Entities.Entity acadEntity, ConversionContext context)
    {
        if (acadEntity is Dimension dimension)
        {
            return ToHyCadTyped(dimension, context);
        }
        return null;
    }

    public ACadSharp.Entities.Entity? ToAcad(HyCadEntity hyCadEntity, ConversionContext context, CadDocument document)
    {
        if (hyCadEntity is HyCadDimension dimension)
        {
            return ToAcadTyped(dimension, context, document);
        }
        return null;
    }

    public HyCadDimension ToHyCadTyped(Dimension acadDimension, ConversionContext context)
    {
        var id = Guid.NewGuid();
        var layer = acadDimension.Layer?.Name ?? "0";
        var style = new HyCadLineStyle
        {
            Color = ConvertColor(acadDimension.Color),
            Width = 0,
            LineType = HyCadLineType.Solid,
            Lineweight = ConvertLineweight(acadDimension.LineWeight),
            LinetypeName = acadDimension.LineType?.Name
        };

        var dimensionType = GetDimensionType(acadDimension);
        
        return new HyCadDimension
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = acadDimension.Handle.ToString(),
            DimensionType = dimensionType,
            DefinitionPoint = new HyCadPoint2D(acadDimension.DefinitionPoint.X, acadDimension.DefinitionPoint.Y),
            TextMidpoint = new HyCadPoint2D(acadDimension.TextMiddlePoint.X, acadDimension.TextMiddlePoint.Y),
            DefinitionPoint1 = GetDefinitionPoint1(acadDimension),
            DefinitionPoint2 = GetDefinitionPoint2(acadDimension),
            DefinitionPoint3 = GetDefinitionPoint3(acadDimension),
            CenterPoint = GetCenterPoint(acadDimension),
            Text = acadDimension.Text ?? string.Empty,
            TextRotation = acadDimension.TextRotation,
            DimensionStyleName = acadDimension.Style?.Name ?? "Standard",
            Measurement = acadDimension.Measurement,
            DimensionRotation = GetDimensionRotation(acadDimension)
        };
    }

    public Dimension ToAcadTyped(HyCadDimension hyCadDimension, ConversionContext context, CadDocument document)
    {
        Dimension dimension = hyCadDimension.DimensionType switch
        {
            HyCadDimensionType.Linear => CreateLinearDimension(hyCadDimension),
            HyCadDimensionType.Aligned => CreateAlignedDimension(hyCadDimension),
            HyCadDimensionType.Angular => CreateAngularDimension(hyCadDimension),
            HyCadDimensionType.Radial => CreateRadialDimension(hyCadDimension),
            HyCadDimensionType.Diameter => CreateDiameterDimension(hyCadDimension),
            HyCadDimensionType.Ordinate => CreateOrdinateDimension(hyCadDimension),
            _ => CreateLinearDimension(hyCadDimension)
        };

        dimension.Text = hyCadDimension.Text;
        dimension.TextRotation = hyCadDimension.TextRotation;

        // Set dimension style
        if (!string.IsNullOrEmpty(hyCadDimension.DimensionStyleName) &&
            document.DimensionStyles.TryGetValue(hyCadDimension.DimensionStyleName, out var dimStyle))
        {
            dimension.Style = dimStyle;
        }

        // Apply common properties
        if (document.Layers.TryGetValue(hyCadDimension.Layer, out var layer))
        {
            dimension.Layer = layer;
        }
        dimension.Color = ConvertColor(hyCadDimension.Style.Color);
        dimension.LineWeight = ConvertLineweight(hyCadDimension.Style.Lineweight);

        return dimension;
    }

    private static HyCadDimensionType GetDimensionType(Dimension dimension)
    {
        return dimension switch
        {
            DimensionLinear => HyCadDimensionType.Linear,
            DimensionAligned => HyCadDimensionType.Aligned,
            DimensionAngular2Line => HyCadDimensionType.Angular,
            DimensionAngular3Pt => HyCadDimensionType.Angular,
            DimensionRadius => HyCadDimensionType.Radial,
            DimensionDiameter => HyCadDimensionType.Diameter,
            DimensionOrdinate => HyCadDimensionType.Ordinate,
            _ => HyCadDimensionType.Linear
        };
    }

    private static HyCadPoint2D? GetDefinitionPoint1(Dimension dimension)
    {
        return dimension switch
        {
            DimensionLinear linear => new HyCadPoint2D(linear.FirstPoint.X, linear.FirstPoint.Y),
            DimensionAligned aligned => new HyCadPoint2D(aligned.FirstPoint.X, aligned.FirstPoint.Y),
            DimensionAngular2Line angular2 => new HyCadPoint2D(angular2.FirstPoint.X, angular2.FirstPoint.Y),
            DimensionAngular3Pt angular3 => new HyCadPoint2D(angular3.FirstPoint.X, angular3.FirstPoint.Y),
            _ => null
        };
    }

    private static HyCadPoint2D? GetDefinitionPoint2(Dimension dimension)
    {
        return dimension switch
        {
            DimensionLinear linear => new HyCadPoint2D(linear.SecondPoint.X, linear.SecondPoint.Y),
            DimensionAligned aligned => new HyCadPoint2D(aligned.SecondPoint.X, aligned.SecondPoint.Y),
            DimensionAngular2Line angular2 => new HyCadPoint2D(angular2.SecondPoint.X, angular2.SecondPoint.Y),
            DimensionAngular3Pt angular3 => new HyCadPoint2D(angular3.SecondPoint.X, angular3.SecondPoint.Y),
            _ => null
        };
    }

    private static HyCadPoint2D? GetDefinitionPoint3(Dimension dimension)
    {
        return dimension switch
        {
            DimensionAngular3Pt angular3 => new HyCadPoint2D(angular3.AngleVertex.X, angular3.AngleVertex.Y),
            _ => null
        };
    }

    private static HyCadPoint2D? GetCenterPoint(Dimension dimension)
    {
        return dimension switch
        {
            DimensionRadius radial => new HyCadPoint2D(radial.AngleVertex.X, radial.AngleVertex.Y),
            DimensionDiameter diameter => new HyCadPoint2D(diameter.AngleVertex.X, diameter.AngleVertex.Y),
            _ => null
        };
    }

    private static double? GetDimensionRotation(Dimension dimension)
    {
        return dimension switch
        {
            DimensionLinear linear => linear.Rotation,
            _ => null
        };
    }

    private static DimensionLinear CreateLinearDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionLinear
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.DefinitionPoint1.HasValue)
            dim.FirstPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint1.Value.X, hyCadDimension.DefinitionPoint1.Value.Y, 0);
        if (hyCadDimension.DefinitionPoint2.HasValue)
            dim.SecondPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint2.Value.X, hyCadDimension.DefinitionPoint2.Value.Y, 0);
        if (hyCadDimension.DimensionRotation.HasValue)
            dim.Rotation = hyCadDimension.DimensionRotation.Value;

        return dim;
    }

    private static DimensionAligned CreateAlignedDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionAligned
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.DefinitionPoint1.HasValue)
            dim.FirstPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint1.Value.X, hyCadDimension.DefinitionPoint1.Value.Y, 0);
        if (hyCadDimension.DefinitionPoint2.HasValue)
            dim.SecondPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint2.Value.X, hyCadDimension.DefinitionPoint2.Value.Y, 0);

        return dim;
    }

    private static DimensionAngular3Pt CreateAngularDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionAngular3Pt
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.DefinitionPoint1.HasValue)
            dim.FirstPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint1.Value.X, hyCadDimension.DefinitionPoint1.Value.Y, 0);
        if (hyCadDimension.DefinitionPoint2.HasValue)
            dim.SecondPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint2.Value.X, hyCadDimension.DefinitionPoint2.Value.Y, 0);
        if (hyCadDimension.DefinitionPoint3.HasValue)
            dim.AngleVertex = new CSMath.XYZ(hyCadDimension.DefinitionPoint3.Value.X, hyCadDimension.DefinitionPoint3.Value.Y, 0);

        return dim;
    }

    private static DimensionRadius CreateRadialDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionRadius
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.CenterPoint.HasValue)
            dim.AngleVertex = new CSMath.XYZ(hyCadDimension.CenterPoint.Value.X, hyCadDimension.CenterPoint.Value.Y, 0);

        return dim;
    }

    private static DimensionDiameter CreateDiameterDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionDiameter
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.CenterPoint.HasValue)
            dim.AngleVertex = new CSMath.XYZ(hyCadDimension.CenterPoint.Value.X, hyCadDimension.CenterPoint.Value.Y, 0);

        return dim;
    }

    private static DimensionOrdinate CreateOrdinateDimension(HyCadDimension hyCadDimension)
    {
        var dim = new DimensionOrdinate
        {
            DefinitionPoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint.X, hyCadDimension.DefinitionPoint.Y, 0),
            TextMiddlePoint = new CSMath.XYZ(hyCadDimension.TextMidpoint.X, hyCadDimension.TextMidpoint.Y, 0)
        };

        if (hyCadDimension.DefinitionPoint1.HasValue)
            dim.FeatureLocation = new CSMath.XYZ(hyCadDimension.DefinitionPoint1.Value.X, hyCadDimension.DefinitionPoint1.Value.Y, 0);
        if (hyCadDimension.DefinitionPoint2.HasValue)
            dim.LeaderEndpoint = new CSMath.XYZ(hyCadDimension.DefinitionPoint2.Value.X, hyCadDimension.DefinitionPoint2.Value.Y, 0);

        return dim;
    }

    private static HyCadColor ConvertColor(ACadSharp.Color color)
    {
        if (color.IsByLayer) return HyCadColorByLayer.Instance;
        if (color.IsByBlock) return HyCadColorByBlock.Instance;
        if (color.IsTrueColor) return new HyCadColorRgb(color.R, color.G, color.B);
        return new HyCadColorIndex((byte)color.Index);
    }

    private static ACadSharp.Color ConvertColor(HyCadColor color)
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

    private static HyCadLineweight ConvertLineweight(LineWeightType lineweight)
    {
        return lineweight switch
        {
            LineWeightType.ByLayer => HyCadLineweightByLayer.Instance,
            LineWeightType.ByBlock => HyCadLineweightByBlock.Instance,
            LineWeightType.Default => HyCadLineweightDefault.Instance,
            _ => new HyCadLineweightValue((float)lineweight / 100f)
        };
    }

    private static LineWeightType ConvertLineweight(HyCadLineweight lineweight)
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
