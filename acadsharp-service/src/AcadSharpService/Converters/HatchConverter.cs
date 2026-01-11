using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 填充实体转换器
/// </summary>
public class HatchConverter : EntityConverterBase<Hatch, HyCadHatch>
{
    public override HyCadHatch ToHyCadTyped(Hatch acadHatch, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadHatch);
        
        var boundaryPaths = new List<HyCadBoundaryPath>();
        
        foreach (var path in acadHatch.Paths)
        {
            var hyCadPath = ConvertBoundaryPath(path);
            if (hyCadPath != null)
            {
                boundaryPaths.Add(hyCadPath);
            }
        }

        // Map ACadSharp HatchPatternType to our enum
        var patternType = (int)acadHatch.PatternType switch
        {
            0 => HyCadHatchPatternType.UserDefined,
            1 => HyCadHatchPatternType.Predefined,
            2 => HyCadHatchPatternType.Custom,
            _ => HyCadHatchPatternType.Predefined
        };

        return new HyCadHatch
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            BoundaryPaths = boundaryPaths,
            PatternName = acadHatch.Pattern?.Name ?? "SOLID",
            SolidFill = acadHatch.IsSolid,
            PatternType = patternType,
            PatternAngle = acadHatch.PatternAngle,
            PatternScale = acadHatch.PatternScale,
            Associative = acadHatch.IsAssociative
        };
    }

    public override Hatch ToAcadTyped(HyCadHatch hyCadHatch, ConversionContext context, CadDocument document)
    {
        var hatch = new Hatch
        {
            IsSolid = hyCadHatch.SolidFill,
            PatternAngle = hyCadHatch.PatternAngle,
            PatternScale = hyCadHatch.PatternScale,
            IsAssociative = hyCadHatch.Associative
        };

        // Set pattern type using integer cast
        hatch.PatternType = (HatchPatternType)(int)hyCadHatch.PatternType;

        // Add boundary paths
        foreach (var path in hyCadHatch.BoundaryPaths)
        {
            var acadPath = ConvertBoundaryPath(path);
            if (acadPath != null)
            {
                hatch.Paths.Add(acadPath);
            }
        }

        ApplyCommonProperties(hatch, hyCadHatch, document);
        
        return hatch;
    }

    private static HyCadBoundaryPath? ConvertBoundaryPath(Hatch.BoundaryPath path)
    {
        var points = new List<HyCadPoint2D>();
        var bulges = new List<double>();

        // Edge-based boundary
        foreach (var edge in path.Edges)
        {
            switch (edge)
            {
                case Hatch.BoundaryPath.Line line:
                    points.Add(new HyCadPoint2D(line.Start.X, line.Start.Y));
                    bulges.Add(0);
                    break;
                case Hatch.BoundaryPath.Arc arc:
                    // Add arc start point
                    var startX = arc.Center.X + arc.Radius * Math.Cos(arc.StartAngle);
                    var startY = arc.Center.Y + arc.Radius * Math.Sin(arc.StartAngle);
                    points.Add(new HyCadPoint2D(startX, startY));
                    bulges.Add(CalculateBulge(arc.StartAngle, arc.EndAngle, arc.CounterClockWise));
                    break;
                case Hatch.BoundaryPath.Ellipse ellipse:
                    points.Add(new HyCadPoint2D(ellipse.Center.X, ellipse.Center.Y));
                    bulges.Add(0);
                    break;
            }
        }

        if (points.Count > 0)
        {
            return new HyCadPolylineBoundary
            {
                Points = points,
                Bulges = bulges,
                Closed = true
            };
        }

        return null;
    }

    private static Hatch.BoundaryPath? ConvertBoundaryPath(HyCadBoundaryPath path)
    {
        switch (path)
        {
            case HyCadPolylineBoundary polyline:
                var boundaryPath = new Hatch.BoundaryPath();
                
                // Add edges as lines for simplicity
                for (int i = 0; i < polyline.Points.Count; i++)
                {
                    var current = polyline.Points[i];
                    var next = polyline.Points[(i + 1) % polyline.Points.Count];
                    
                    boundaryPath.Edges.Add(new Hatch.BoundaryPath.Line
                    {
                        Start = new CSMath.XY(current.X, current.Y),
                        End = new CSMath.XY(next.X, next.Y)
                    });
                }
                
                return boundaryPath;

            case HyCadCircleBoundary circle:
                var circlePath = new Hatch.BoundaryPath();
                circlePath.Edges.Add(new Hatch.BoundaryPath.Arc
                {
                    Center = new CSMath.XY(circle.Center.X, circle.Center.Y),
                    Radius = circle.Radius,
                    StartAngle = 0,
                    EndAngle = Math.PI * 2,
                    CounterClockWise = true
                });
                return circlePath;

            case HyCadEllipseBoundary ellipse:
                var ellipsePath = new Hatch.BoundaryPath();
                ellipsePath.Edges.Add(new Hatch.BoundaryPath.Ellipse
                {
                    Center = new CSMath.XY(ellipse.Center.X, ellipse.Center.Y),
                    MajorAxisEndPoint = new CSMath.XY(ellipse.MajorAxis.X, ellipse.MajorAxis.Y),
                    MinorToMajorRatio = ellipse.MinorAxisRatio,
                    StartAngle = ellipse.StartAngle,
                    EndAngle = ellipse.EndAngle,
                    CounterClockWise = true
                });
                return ellipsePath;
        }

        return null;
    }

    private static double CalculateBulge(double startAngle, double endAngle, bool ccw)
    {
        var angle = ccw ? endAngle - startAngle : startAngle - endAngle;
        if (angle < 0) angle += Math.PI * 2;
        return Math.Tan(angle / 4);
    }
}
