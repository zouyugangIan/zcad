namespace AcadSharpService.Models;

/// <summary>
/// 2D 点坐标
/// </summary>
public readonly record struct HyCadPoint2D(double X, double Y)
{
    public static HyCadPoint2D Zero => new(0, 0);
    
    public static HyCadPoint2D FromXYZ(double x, double y, double z = 0) => new(x, y);
    
    public double DistanceTo(HyCadPoint2D other)
    {
        var dx = X - other.X;
        var dy = Y - other.Y;
        return Math.Sqrt(dx * dx + dy * dy);
    }
}
