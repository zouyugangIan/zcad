using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 圆实体转换器
/// </summary>
public class CircleConverter : EntityConverterBase<ACadSharp.Entities.Circle, HyCadCircle>
{
    public override HyCadCircle ToHyCadTyped(ACadSharp.Entities.Circle acadCircle, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadCircle);
        
        return new HyCadCircle
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Center = new HyCadPoint2D(acadCircle.Center.X, acadCircle.Center.Y),
            Radius = acadCircle.Radius
        };
    }

    public override ACadSharp.Entities.Circle ToAcadTyped(HyCadCircle hyCadCircle, ConversionContext context, CadDocument document)
    {
        var circle = new ACadSharp.Entities.Circle
        {
            Center = new CSMath.XYZ(hyCadCircle.Center.X, hyCadCircle.Center.Y, 0),
            Radius = hyCadCircle.Radius
        };

        ApplyCommonProperties(circle, hyCadCircle, document);
        
        return circle;
    }
}
