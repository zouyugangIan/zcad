using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 多段线实体转换器 (LwPolyline)
/// </summary>
public class LwPolylineConverter : EntityConverterBase<LwPolyline, HyCadPolyline>
{
    public override HyCadPolyline ToHyCadTyped(LwPolyline acadPolyline, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadPolyline);
        
        var points = new List<HyCadPoint2D>();
        var bulges = new List<double>();
        var startWidths = new List<double>();
        var endWidths = new List<double>();

        foreach (var vertex in acadPolyline.Vertices)
        {
            points.Add(new HyCadPoint2D(vertex.Location.X, vertex.Location.Y));
            bulges.Add(vertex.Bulge);
            startWidths.Add(vertex.StartWidth);
            endWidths.Add(vertex.EndWidth);
        }

        return new HyCadPolyline
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Points = points,
            Bulges = bulges,
            Closed = acadPolyline.Flags.HasFlag(LwPolylineFlags.Closed),
            ConstantWidth = acadPolyline.ConstantWidth > 0 ? acadPolyline.ConstantWidth : null,
            StartWidths = startWidths.Any(w => w != 0) ? startWidths : null,
            EndWidths = endWidths.Any(w => w != 0) ? endWidths : null
        };
    }

    public override LwPolyline ToAcadTyped(HyCadPolyline hyCadPolyline, ConversionContext context, CadDocument document)
    {
        var polyline = new LwPolyline();

        for (int i = 0; i < hyCadPolyline.Points.Count; i++)
        {
            var point = hyCadPolyline.Points[i];
            var bulge = i < hyCadPolyline.Bulges.Count ? hyCadPolyline.Bulges[i] : 0;
            var startWidth = hyCadPolyline.StartWidths != null && i < hyCadPolyline.StartWidths.Count 
                ? hyCadPolyline.StartWidths[i] : 0;
            var endWidth = hyCadPolyline.EndWidths != null && i < hyCadPolyline.EndWidths.Count 
                ? hyCadPolyline.EndWidths[i] : 0;

            polyline.Vertices.Add(new LwPolyline.Vertex(new CSMath.XY(point.X, point.Y))
            {
                Bulge = bulge,
                StartWidth = startWidth,
                EndWidth = endWidth
            });
        }

        if (hyCadPolyline.Closed)
        {
            polyline.Flags |= LwPolylineFlags.Closed;
        }

        if (hyCadPolyline.ConstantWidth.HasValue)
        {
            polyline.ConstantWidth = hyCadPolyline.ConstantWidth.Value;
        }

        ApplyCommonProperties(polyline, hyCadPolyline, document);
        
        return polyline;
    }
}

/// <summary>
/// 2D 多段线转换器 (Polyline2D)
/// </summary>
public class Polyline2DConverter : EntityConverterBase<Polyline2D, HyCadPolyline>
{
    public override HyCadPolyline ToHyCadTyped(Polyline2D acadPolyline, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadPolyline);
        
        var points = new List<HyCadPoint2D>();
        var bulges = new List<double>();
        var startWidths = new List<double>();
        var endWidths = new List<double>();

        foreach (var vertex in acadPolyline.Vertices)
        {
            points.Add(new HyCadPoint2D(vertex.Location.X, vertex.Location.Y));
            bulges.Add(vertex.Bulge);
            startWidths.Add(vertex.StartWidth);
            endWidths.Add(vertex.EndWidth);
        }

        return new HyCadPolyline
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Points = points,
            Bulges = bulges,
            Closed = acadPolyline.Flags.HasFlag(PolylineFlags.ClosedPolylineOrClosedPolygonMeshInM),
            StartWidths = startWidths.Any(w => w != 0) ? startWidths : null,
            EndWidths = endWidths.Any(w => w != 0) ? endWidths : null
        };
    }

    public override Polyline2D ToAcadTyped(HyCadPolyline hyCadPolyline, ConversionContext context, CadDocument document)
    {
        var polyline = new Polyline2D();

        for (int i = 0; i < hyCadPolyline.Points.Count; i++)
        {
            var point = hyCadPolyline.Points[i];
            var bulge = i < hyCadPolyline.Bulges.Count ? hyCadPolyline.Bulges[i] : 0;
            var startWidth = hyCadPolyline.StartWidths != null && i < hyCadPolyline.StartWidths.Count 
                ? hyCadPolyline.StartWidths[i] : 0;
            var endWidth = hyCadPolyline.EndWidths != null && i < hyCadPolyline.EndWidths.Count 
                ? hyCadPolyline.EndWidths[i] : 0;

            polyline.Vertices.Add(new Vertex2D
            {
                Location = new CSMath.XYZ(point.X, point.Y, 0),
                Bulge = bulge,
                StartWidth = startWidth,
                EndWidth = endWidth
            });
        }

        if (hyCadPolyline.Closed)
        {
            polyline.Flags |= PolylineFlags.ClosedPolylineOrClosedPolygonMeshInM;
        }

        ApplyCommonProperties(polyline, hyCadPolyline, document);
        
        return polyline;
    }
}
