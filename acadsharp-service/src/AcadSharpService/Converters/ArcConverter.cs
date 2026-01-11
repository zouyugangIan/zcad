using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 圆弧实体转换器
/// </summary>
public class ArcConverter : EntityConverterBase<ACadSharp.Entities.Arc, HyCadArc>
{
    public override HyCadArc ToHyCadTyped(ACadSharp.Entities.Arc acadArc, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadArc);
        
        return new HyCadArc
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Center = new HyCadPoint2D(acadArc.Center.X, acadArc.Center.Y),
            Radius = acadArc.Radius,
            StartAngle = acadArc.StartAngle,  // ACadSharp 使用弧度
            EndAngle = acadArc.EndAngle
        };
    }

    public override ACadSharp.Entities.Arc ToAcadTyped(HyCadArc hyCadArc, ConversionContext context, CadDocument document)
    {
        var arc = new ACadSharp.Entities.Arc
        {
            Center = new CSMath.XYZ(hyCadArc.Center.X, hyCadArc.Center.Y, 0),
            Radius = hyCadArc.Radius,
            StartAngle = hyCadArc.StartAngle,
            EndAngle = hyCadArc.EndAngle
        };

        ApplyCommonProperties(arc, hyCadArc, document);
        
        return arc;
    }
}
