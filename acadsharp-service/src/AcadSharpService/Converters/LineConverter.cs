using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 直线实体转换器
/// </summary>
public class LineConverter : EntityConverterBase<ACadSharp.Entities.Line, HyCadLine>
{
    public override HyCadLine ToHyCadTyped(ACadSharp.Entities.Line acadLine, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadLine);
        
        return new HyCadLine
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Start = new HyCadPoint2D(acadLine.StartPoint.X, acadLine.StartPoint.Y),
            End = new HyCadPoint2D(acadLine.EndPoint.X, acadLine.EndPoint.Y)
        };
    }

    public override ACadSharp.Entities.Line ToAcadTyped(HyCadLine hyCadLine, ConversionContext context, CadDocument document)
    {
        var line = new ACadSharp.Entities.Line
        {
            StartPoint = new CSMath.XYZ(hyCadLine.Start.X, hyCadLine.Start.Y, 0),
            EndPoint = new CSMath.XYZ(hyCadLine.End.X, hyCadLine.End.Y, 0)
        };

        ApplyCommonProperties(line, hyCadLine, document);
        
        return line;
    }
}
