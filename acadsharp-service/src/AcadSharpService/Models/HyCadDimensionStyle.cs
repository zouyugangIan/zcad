namespace AcadSharpService.Models;

/// <summary>
/// 标注样式定义
/// </summary>
public record HyCadDimensionStyle
{
    /// <summary>
    /// 样式名称
    /// </summary>
    public required string Name { get; init; }
    
    /// <summary>
    /// 文本高度
    /// </summary>
    public double TextHeight { get; init; } = 2.5;
    
    /// <summary>
    /// 箭头大小
    /// </summary>
    public double ArrowSize { get; init; } = 2.5;
    
    /// <summary>
    /// 尺寸线延伸长度
    /// </summary>
    public double DimensionLineExtension { get; init; } = 0;
    
    /// <summary>
    /// 尺寸界线偏移
    /// </summary>
    public double ExtensionLineOffset { get; init; } = 0.625;
    
    /// <summary>
    /// 尺寸界线延伸长度
    /// </summary>
    public double ExtensionLineExtension { get; init; } = 1.25;
    
    /// <summary>
    /// 文本与尺寸线间距
    /// </summary>
    public double TextGap { get; init; } = 0.625;
    
    /// <summary>
    /// 全局比例因子
    /// </summary>
    public double ScaleFactor { get; init; } = 1.0;
    
    /// <summary>
    /// 线性单位比例因子
    /// </summary>
    public double LinearScaleFactor { get; init; } = 1.0;
    
    /// <summary>
    /// 小数位数
    /// </summary>
    public int DecimalPlaces { get; init; } = 4;
    
    /// <summary>
    /// 角度小数位数
    /// </summary>
    public int AngularDecimalPlaces { get; init; } = 0;
    
    /// <summary>
    /// 文本样式名称
    /// </summary>
    public string? TextStyleName { get; init; }
    
    /// <summary>
    /// 箭头块名称 (第一个)
    /// </summary>
    public string? ArrowBlock1 { get; init; }
    
    /// <summary>
    /// 箭头块名称 (第二个)
    /// </summary>
    public string? ArrowBlock2 { get; init; }
    
    /// <summary>
    /// 引线箭头块名称
    /// </summary>
    public string? LeaderArrowBlock { get; init; }
    
    /// <summary>
    /// 尺寸线颜色
    /// </summary>
    public HyCadColor? DimensionLineColor { get; init; }
    
    /// <summary>
    /// 尺寸界线颜色
    /// </summary>
    public HyCadColor? ExtensionLineColor { get; init; }
    
    /// <summary>
    /// 文本颜色
    /// </summary>
    public HyCadColor? TextColor { get; init; }
    
    /// <summary>
    /// 前缀
    /// </summary>
    public string? Prefix { get; init; }
    
    /// <summary>
    /// 后缀
    /// </summary>
    public string? Suffix { get; init; }
}
