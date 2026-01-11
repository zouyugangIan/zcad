using ACadSharp;
using AcadSharpService.Converters;
using AcadSharpService.Models;
using FsCheck;
using FsCheck.Xunit;
using FluentAssertions;

namespace AcadSharpService.PropertyTests;

/// <summary>
/// Property 2: Entity Data Preservation - Polyline
/// For any polyline with valid points and bulge values, converting ACadSharp → HyCad → ACadSharp
/// should preserve all geometric properties including bulge values.
/// Validates: Requirements 5.2
/// </summary>
public class PolylineRoundTripProperties
{
    private readonly LwPolylineConverter _converter = new();

    /// <summary>
    /// Property: Polyline round-trip preserves points
    /// For any polyline with valid vertices, converting ACadSharp → HyCad → ACadSharp
    /// should produce equivalent vertex coordinates.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property PolylineRoundTrip_PreservesPoints()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var pointGen = from x in coordGen
                       from y in coordGen
                       select new CSMath.XY(x, y);
        
        var pointsGen = Gen.ListOf(Gen.Choose(3, 20).Sample(1, 1).Head, pointGen);
        var closedGen = Gen.Elements(true, false);

        var polylineGen = from points in pointsGen
                          from closed in closedGen
                          select (points.ToList(), closed);

        return Prop.ForAll(Arb.From(polylineGen), data =>
        {
            var (points, closed) = data;
            if (points.Count < 2) return true; // Skip invalid polylines

            var original = new ACadSharp.Entities.LwPolyline();
            foreach (var pt in points)
            {
                original.Vertices.Add(new ACadSharp.Entities.LwPolyline.Vertex(pt));
            }
            original.IsClosed = closed;

            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _converter.ToHyCadTyped(original, context);
            var roundTripped = _converter.ToAcadTyped(hyCad, context, document);

            // Verify point count
            if (roundTripped.Vertices.Count != original.Vertices.Count)
                return false;

            // Verify each point
            for (int i = 0; i < original.Vertices.Count; i++)
            {
                var origPt = original.Vertices[i].Location;
                var rtPt = roundTripped.Vertices[i].Location;
                if (Math.Abs(rtPt.X - origPt.X) > 1e-10 ||
                    Math.Abs(rtPt.Y - origPt.Y) > 1e-10)
                    return false;
            }

            // Verify closed flag
            return roundTripped.IsClosed == original.IsClosed;
        });
    }


    /// <summary>
    /// Property: Polyline round-trip preserves bulge values
    /// For any polyline with bulge values (arc segments), converting ACadSharp → HyCad → ACadSharp
    /// should preserve the bulge values that define arc curvature.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property PolylineRoundTrip_PreservesBulgeValues()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var bulgeGen = Gen.Choose(-100, 100).Select(i => i / 100.0); // -1 to 1 range
        
        var vertexGen = from x in coordGen
                        from y in coordGen
                        from bulge in bulgeGen
                        select (new CSMath.XY(x, y), bulge);
        
        var verticesGen = Gen.ListOf(Gen.Choose(3, 10).Sample(1, 1).Head, vertexGen);

        return Prop.ForAll(Arb.From(verticesGen), vertices =>
        {
            var vertexList = vertices.ToList();
            if (vertexList.Count < 2) return true;

            var original = new ACadSharp.Entities.LwPolyline();
            foreach (var (pt, bulge) in vertexList)
            {
                original.Vertices.Add(new ACadSharp.Entities.LwPolyline.Vertex(pt) { Bulge = bulge });
            }

            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _converter.ToHyCadTyped(original, context);
            var roundTripped = _converter.ToAcadTyped(hyCad, context, document);

            // Verify bulge values
            for (int i = 0; i < original.Vertices.Count; i++)
            {
                var origBulge = original.Vertices[i].Bulge;
                var rtBulge = roundTripped.Vertices[i].Bulge;
                if (Math.Abs(rtBulge - origBulge) > 1e-10)
                    return false;
            }

            return true;
        });
    }
}
