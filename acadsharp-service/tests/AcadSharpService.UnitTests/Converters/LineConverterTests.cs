using ACadSharp;
using AcadSharpService.Converters;
using AcadSharpService.Models;
using FluentAssertions;
using Xunit;

namespace AcadSharpService.UnitTests.Converters;

public class LineConverterTests
{
    private readonly LineConverter _converter = new();

    [Fact]
    public void ToHyCad_ValidLine_ReturnsCorrectCoordinates()
    {
        // Arrange
        var acadLine = new ACadSharp.Entities.Line
        {
            StartPoint = new CSMath.XYZ(0, 0, 0),
            EndPoint = new CSMath.XYZ(100, 100, 0)
        };
        var context = new ConversionContext();

        // Act
        var result = _converter.ToHyCadTyped(acadLine, context);

        // Assert
        result.Start.X.Should().Be(0);
        result.Start.Y.Should().Be(0);
        result.End.X.Should().Be(100);
        result.End.Y.Should().Be(100);
    }

    [Fact]
    public void ToHyCad_LineWithNegativeCoordinates_PreservesValues()
    {
        // Arrange
        var acadLine = new ACadSharp.Entities.Line
        {
            StartPoint = new CSMath.XYZ(-50, -25, 0),
            EndPoint = new CSMath.XYZ(50, 25, 0)
        };
        var context = new ConversionContext();

        // Act
        var result = _converter.ToHyCadTyped(acadLine, context);

        // Assert
        result.Start.X.Should().Be(-50);
        result.Start.Y.Should().Be(-25);
        result.End.X.Should().Be(50);
        result.End.Y.Should().Be(25);
    }

    [Fact]
    public void ToAcad_ValidHyCadLine_ReturnsCorrectCoordinates()
    {
        // Arrange
        var hyCadLine = new HyCadLine
        {
            Id = Guid.NewGuid(),
            Layer = "0",
            Style = HyCadLineStyle.Default,
            Start = new HyCadPoint2D(10, 20),
            End = new HyCadPoint2D(30, 40)
        };
        var context = new ConversionContext();
        var document = new CadDocument();

        // Act
        var result = _converter.ToAcadTyped(hyCadLine, context, document);

        // Assert
        result.StartPoint.X.Should().Be(10);
        result.StartPoint.Y.Should().Be(20);
        result.EndPoint.X.Should().Be(30);
        result.EndPoint.Y.Should().Be(40);
    }

    [Fact]
    public void RoundTrip_Line_PreservesCoordinates()
    {
        // Arrange
        var originalLine = new ACadSharp.Entities.Line
        {
            StartPoint = new CSMath.XYZ(123.456, 789.012, 0),
            EndPoint = new CSMath.XYZ(345.678, 901.234, 0)
        };
        var context = new ConversionContext();
        var document = new CadDocument();

        // Act
        var hyCadLine = _converter.ToHyCadTyped(originalLine, context);
        var roundTrippedLine = _converter.ToAcadTyped(hyCadLine, context, document);

        // Assert
        roundTrippedLine.StartPoint.X.Should().BeApproximately(originalLine.StartPoint.X, 0.0001);
        roundTrippedLine.StartPoint.Y.Should().BeApproximately(originalLine.StartPoint.Y, 0.0001);
        roundTrippedLine.EndPoint.X.Should().BeApproximately(originalLine.EndPoint.X, 0.0001);
        roundTrippedLine.EndPoint.Y.Should().BeApproximately(originalLine.EndPoint.Y, 0.0001);
    }
}
