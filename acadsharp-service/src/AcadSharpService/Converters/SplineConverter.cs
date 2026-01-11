using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 样条曲线转换器
/// </summary>
public class SplineConverter : EntityConverterBase<Spline, HyCadSpline>
{
    public override HyCadSpline ToHyCadTyped(Spline acadSpline, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadSpline);
        
        var controlPoints = acadSpline.ControlPoints
            .Select(p => new HyCadPoint2D(p.X, p.Y))
            .ToList();
        
        var knots = acadSpline.Knots.ToList();
        
        var weights = acadSpline.Weights?.Count > 0 
            ? acadSpline.Weights.ToList() 
            : null;
        
        var fitPoints = acadSpline.FitPoints?.Count > 0
            ? acadSpline.FitPoints.Select(p => new HyCadPoint2D(p.X, p.Y)).ToList()
            : null;

        return new HyCadSpline
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            ControlPoints = controlPoints,
            Degree = acadSpline.Degree,
            Closed = acadSpline.Flags.HasFlag(SplineFlags.Closed),
            Knots = knots,
            Weights = weights,
            FitPoints = fitPoints,
            StartTangent = acadSpline.StartTangent != default 
                ? new HyCadPoint2D(acadSpline.StartTangent.X, acadSpline.StartTangent.Y) 
                : null,
            EndTangent = acadSpline.EndTangent != default 
                ? new HyCadPoint2D(acadSpline.EndTangent.X, acadSpline.EndTangent.Y) 
                : null
        };
    }

    public override Spline ToAcadTyped(HyCadSpline hyCadSpline, ConversionContext context, CadDocument document)
    {
        var spline = new Spline
        {
            Degree = hyCadSpline.Degree
        };

        // Add control points
        foreach (var point in hyCadSpline.ControlPoints)
        {
            spline.ControlPoints.Add(new CSMath.XYZ(point.X, point.Y, 0));
        }

        // Add knots
        foreach (var knot in hyCadSpline.Knots)
        {
            spline.Knots.Add(knot);
        }

        // Add weights if present
        if (hyCadSpline.Weights != null)
        {
            foreach (var weight in hyCadSpline.Weights)
            {
                spline.Weights.Add(weight);
            }
        }

        // Add fit points if present
        if (hyCadSpline.FitPoints != null)
        {
            foreach (var point in hyCadSpline.FitPoints)
            {
                spline.FitPoints.Add(new CSMath.XYZ(point.X, point.Y, 0));
            }
        }

        // Set tangents
        if (hyCadSpline.StartTangent.HasValue)
        {
            spline.StartTangent = new CSMath.XYZ(
                hyCadSpline.StartTangent.Value.X, 
                hyCadSpline.StartTangent.Value.Y, 
                0);
        }

        if (hyCadSpline.EndTangent.HasValue)
        {
            spline.EndTangent = new CSMath.XYZ(
                hyCadSpline.EndTangent.Value.X, 
                hyCadSpline.EndTangent.Value.Y, 
                0);
        }

        // Set closed flag
        if (hyCadSpline.Closed)
        {
            spline.Flags |= SplineFlags.Closed;
        }

        ApplyCommonProperties(spline, hyCadSpline, document);
        
        return spline;
    }
}
