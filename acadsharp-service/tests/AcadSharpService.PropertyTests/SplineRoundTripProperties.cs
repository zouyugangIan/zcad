using ACadSharp;
using AcadSharpService.Converters;
using AcadSharpService.Models;
using FsCheck;
using FsCheck.Xunit;
using FluentAssertions;

namespace AcadSharpService.PropertyTests;

/// <summary>
/// Property 2: Entity Data Preservation - Spline
/// For any spline with valid control points, knots, and weights, converting ACadSharp → HyCad → ACadSharp
/// should preserve all geometric properties.
/// Validates: Requirements 5.3
/// </summary>
public class SplineRoundTripProperties
{
    private readonly SplineConverter _converter = new();

    /// <summary>
    /// Property: Spline round-trip preserves control points
    /// For any spline with valid control points, converting ACadSharp → HyCad → ACadSharp
    /// should produce equivalent control point coordinates.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property SplineRoundTrip_PreservesControlPoints()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var pointGen = from x in coordGen
                       from y in coordGen
                       select new CSMath.XYZ(x, y, 0);
        
        // Generate 4-10 control points for a valid spline
        var pointsGen = Gen.ListOf(Gen.Choose(4, 10).Sample(1, 1).Head, pointGen);
        var degreeGen = Gen.Choose(2, 3); // Quadratic or cubic splines

        var splineGen = from points in pointsGen
                        from degree in degreeGen
                        select (points.ToList(), degree);

        return Prop.ForAll(Arb.From(splineGen), data =>
        {
            var (points, degree) = data;
            if (points.Count < degree + 1) return true; // Skip invalid splines

            var original = new ACadSharp.Entities.Spline();
            original.Degree = (short)degree;
            foreach (var pt in points)
            {
                original.ControlPoints.Add(pt);
            }

            // Generate valid knot vector
            int knotCount = points.Count + degree + 1;
            for (int i = 0; i < knotCount; i++)
            {
                original.Knots.Add(i);
            }

            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _converter.ToHyCadTyped(original, context);
            var roundTripped = _converter.ToAcadTyped(hyCad, context, document);

            // Verify control point count
            if (roundTripped.ControlPoints.Count != original.ControlPoints.Count)
                return false;

            // Verify each control point
            for (int i = 0; i < original.ControlPoints.Count; i++)
            {
                var origPt = original.ControlPoints[i];
                var rtPt = roundTripped.ControlPoints[i];
                if (Math.Abs(rtPt.X - origPt.X) > 1e-10 ||
                    Math.Abs(rtPt.Y - origPt.Y) > 1e-10)
                    return false;
            }

            // Verify degree
            return roundTripped.Degree == original.Degree;
        });
    }


    /// <summary>
    /// Property: Spline round-trip preserves knot vector
    /// For any spline with a valid knot vector, converting ACadSharp → HyCad → ACadSharp
    /// should preserve the knot values.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property SplineRoundTrip_PreservesKnots()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var pointGen = from x in coordGen
                       from y in coordGen
                       select new CSMath.XYZ(x, y, 0);
        
        var pointsGen = Gen.ListOf(5, pointGen); // Fixed 5 control points
        var degree = 3; // Cubic spline

        return Prop.ForAll(Arb.From(pointsGen), points =>
        {
            var pointList = points.ToList();
            if (pointList.Count < 4) return true;

            var original = new ACadSharp.Entities.Spline();
            original.Degree = (short)degree;
            foreach (var pt in pointList)
            {
                original.ControlPoints.Add(pt);
            }

            // Generate clamped knot vector
            int knotCount = pointList.Count + degree + 1;
            for (int i = 0; i < knotCount; i++)
            {
                double knotValue = i < degree + 1 ? 0 : 
                                   i >= knotCount - degree - 1 ? 1 : 
                                   (double)(i - degree) / (knotCount - 2 * degree - 1);
                original.Knots.Add(knotValue);
            }

            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _converter.ToHyCadTyped(original, context);
            var roundTripped = _converter.ToAcadTyped(hyCad, context, document);

            // Verify knot count
            if (roundTripped.Knots.Count != original.Knots.Count)
                return false;

            // Verify each knot value
            for (int i = 0; i < original.Knots.Count; i++)
            {
                if (Math.Abs(roundTripped.Knots[i] - original.Knots[i]) > 1e-10)
                    return false;
            }

            return true;
        });
    }
}
