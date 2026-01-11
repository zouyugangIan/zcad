using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 椭圆转换器
/// </summary>
public class EllipseConverter : EntityConverterBase<Ellipse, HyCadEllipse>
{
    public override HyCadEllipse ToHyCadTyped(Ellipse acadEllipse, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadEllipse);
        
        // MajorAxisEndPoint is relative to center, convert to absolute
        var majorAxisEndpoint = new HyCadPoint2D(
            acadEllipse.Center.X + acadEllipse.MajorAxisEndPoint.X,
            acadEllipse.Center.Y + acadEllipse.MajorAxisEndPoint.Y);
        
        return new HyCadEllipse
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Center = new HyCadPoint2D(acadEllipse.Center.X, acadEllipse.Center.Y),
            MajorAxisEndpoint = majorAxisEndpoint,
            RadiusRatio = acadEllipse.RadiusRatio,
            StartAngle = acadEllipse.StartParameter,
            EndAngle = acadEllipse.EndParameter
        };
    }

    public override Ellipse ToAcadTyped(HyCadEllipse hyCadEllipse, ConversionContext context, CadDocument document)
    {
        // Calculate endpoint relative to center
        var endPointX = hyCadEllipse.MajorAxisEndpoint.X - hyCadEllipse.Center.X;
        var endPointY = hyCadEllipse.MajorAxisEndpoint.Y - hyCadEllipse.Center.Y;
        
        var ellipse = new Ellipse
        {
            Center = new CSMath.XYZ(hyCadEllipse.Center.X, hyCadEllipse.Center.Y, 0),
            MajorAxisEndPoint = new CSMath.XYZ(endPointX, endPointY, 0),
            RadiusRatio = hyCadEllipse.RadiusRatio,
            StartParameter = hyCadEllipse.StartAngle,
            EndParameter = hyCadEllipse.EndAngle
        };

        ApplyCommonProperties(ellipse, hyCadEllipse, document);
        
        return ellipse;
    }
}
