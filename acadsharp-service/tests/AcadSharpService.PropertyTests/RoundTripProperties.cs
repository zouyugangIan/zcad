using ACadSharp;
using AcadSharpService.Converters;
using AcadSharpService.Models;
using FsCheck;
using FsCheck.Xunit;
using FluentAssertions;

namespace AcadSharpService.PropertyTests;

/// <summary>
/// Property 1: Round-Trip Consistency
/// For any valid entity, converting to HyCad and back should preserve all geometric properties.
/// Validates: Requirements 5.6
/// </summary>
public class RoundTripProperties
{
    private readonly LineConverter _lineConverter = new();
    private readonly CircleConverter _circleConverter = new();
    private readonly ArcConverter _arcConverter = new();

    // Custom generator for valid coordinates
    private static Arbitrary<double> ValidCoordinate() =>
        Arb.From(Gen.Choose(-1000000, 1000000).Select(i => i / 100.0));

    // Custom generator for positive values (radius)
    private static Arbitrary<double> PositiveValue() =>
        Arb.From(Gen.Choose(1, 1000000).Select(i => i / 100.0));

    // Custom generator for angles (0 to 2*PI)
    private static Arbitrary<double> ValidAngle() =>
        Arb.From(Gen.Choose(0, 628).Select(i => i / 100.0));

    /// <summary>
    /// Property: Line round-trip preserves coordinates
    /// For any line with valid coordinates, converting ACadSharp → HyCad → ACadSharp
    /// should produce equivalent start and end points.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property LineRoundTrip_PreservesCoordinates()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var lineGen = from x1 in coordGen
                      from y1 in coordGen
                      from x2 in coordGen
                      from y2 in coordGen
                      select (x1, y1, x2, y2);

        return Prop.ForAll(Arb.From(lineGen), coords =>
        {
            var (x1, y1, x2, y2) = coords;
            var original = new ACadSharp.Entities.Line
            {
                StartPoint = new CSMath.XYZ(x1, y1, 0),
                EndPoint = new CSMath.XYZ(x2, y2, 0)
            };
            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _lineConverter.ToHyCadTyped(original, context);
            var roundTripped = _lineConverter.ToAcadTyped(hyCad, context, document);

            return Math.Abs(roundTripped.StartPoint.X - original.StartPoint.X) < 1e-10
                && Math.Abs(roundTripped.StartPoint.Y - original.StartPoint.Y) < 1e-10
                && Math.Abs(roundTripped.EndPoint.X - original.EndPoint.X) < 1e-10
                && Math.Abs(roundTripped.EndPoint.Y - original.EndPoint.Y) < 1e-10;
        });
    }

    /// <summary>
    /// Property: Circle round-trip preserves center and radius
    /// For any circle with valid center and positive radius, converting ACadSharp → HyCad → ACadSharp
    /// should produce equivalent center point and radius.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property CircleRoundTrip_PreservesCenterAndRadius()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var radiusGen = Gen.Choose(1, 1000000).Select(i => i / 100.0);
        var circleGen = from cx in coordGen
                        from cy in coordGen
                        from r in radiusGen
                        select (cx, cy, r);

        return Prop.ForAll(Arb.From(circleGen), data =>
        {
            var (cx, cy, radius) = data;
            var original = new ACadSharp.Entities.Circle
            {
                Center = new CSMath.XYZ(cx, cy, 0),
                Radius = radius
            };
            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _circleConverter.ToHyCadTyped(original, context);
            var roundTripped = _circleConverter.ToAcadTyped(hyCad, context, document);

            return Math.Abs(roundTripped.Center.X - original.Center.X) < 1e-10
                && Math.Abs(roundTripped.Center.Y - original.Center.Y) < 1e-10
                && Math.Abs(roundTripped.Radius - original.Radius) < 1e-10;
        });
    }

    /// <summary>
    /// Property: Arc round-trip preserves all properties
    /// For any arc with valid center, positive radius, and valid angles,
    /// converting ACadSharp → HyCad → ACadSharp should preserve all properties.
    /// </summary>
    [Property(MaxTest = 100)]
    public Property ArcRoundTrip_PreservesAllProperties()
    {
        var coordGen = Gen.Choose(-1000000, 1000000).Select(i => i / 100.0);
        var radiusGen = Gen.Choose(1, 1000000).Select(i => i / 100.0);
        var angleGen = Gen.Choose(0, 628).Select(i => i / 100.0); // 0 to ~2*PI

        var arcGen = from cx in coordGen
                     from cy in coordGen
                     from r in radiusGen
                     from sa in angleGen
                     from ea in angleGen
                     select (cx, cy, r, sa, ea);

        return Prop.ForAll(Arb.From(arcGen), data =>
        {
            var (cx, cy, radius, startAngle, endAngle) = data;
            var original = new ACadSharp.Entities.Arc
            {
                Center = new CSMath.XYZ(cx, cy, 0),
                Radius = radius,
                StartAngle = startAngle,
                EndAngle = endAngle
            };
            var context = new ConversionContext();
            var document = new CadDocument();

            var hyCad = _arcConverter.ToHyCadTyped(original, context);
            var roundTripped = _arcConverter.ToAcadTyped(hyCad, context, document);

            return Math.Abs(roundTripped.Center.X - original.Center.X) < 1e-10
                && Math.Abs(roundTripped.Center.Y - original.Center.Y) < 1e-10
                && Math.Abs(roundTripped.Radius - original.Radius) < 1e-10
                && Math.Abs(roundTripped.StartAngle - original.StartAngle) < 1e-10
                && Math.Abs(roundTripped.EndAngle - original.EndAngle) < 1e-10;
        });
    }
}
