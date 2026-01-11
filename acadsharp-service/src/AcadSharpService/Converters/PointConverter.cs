using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 点实体转换器
/// </summary>
public class PointConverter : EntityConverterBase<Point, HyCadPoint>
{
    public override HyCadPoint ToHyCadTyped(Point acadPoint, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadPoint);
        
        return new HyCadPoint
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Position = new HyCadPoint2D(acadPoint.Location.X, acadPoint.Location.Y)
        };
    }

    public override Point ToAcadTyped(HyCadPoint hyCadPoint, ConversionContext context, CadDocument document)
    {
        var point = new Point
        {
            Location = new CSMath.XYZ(hyCadPoint.Position.X, hyCadPoint.Position.Y, 0)
        };

        ApplyCommonProperties(point, hyCadPoint, document);
        
        return point;
    }
}
