using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 单行文本转换器
/// </summary>
public class TextConverter : EntityConverterBase<TextEntity, HyCadText>
{
    public override HyCadText ToHyCadTyped(TextEntity acadText, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadText);
        
        return new HyCadText
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Content = acadText.Value,
            InsertionPoint = new HyCadPoint2D(acadText.InsertPoint.X, acadText.InsertPoint.Y),
            Height = acadText.Height,
            Rotation = acadText.Rotation,
            WidthFactor = acadText.WidthFactor,
            ObliqueAngle = acadText.ObliqueAngle,
            StyleName = acadText.Style?.Name,
            Alignment = ConvertAlignment(acadText.HorizontalAlignment, acadText.VerticalAlignment),
            AlignmentPoint = acadText.AlignmentPoint != default 
                ? new HyCadPoint2D(acadText.AlignmentPoint.X, acadText.AlignmentPoint.Y) 
                : null
        };
    }

    public override TextEntity ToAcadTyped(HyCadText hyCadText, ConversionContext context, CadDocument document)
    {
        var text = new TextEntity
        {
            Value = hyCadText.Content,
            InsertPoint = new CSMath.XYZ(hyCadText.InsertionPoint.X, hyCadText.InsertionPoint.Y, 0),
            Height = hyCadText.Height,
            Rotation = hyCadText.Rotation,
            WidthFactor = hyCadText.WidthFactor,
            ObliqueAngle = hyCadText.ObliqueAngle
        };

        if (hyCadText.AlignmentPoint.HasValue)
        {
            text.AlignmentPoint = new CSMath.XYZ(
                hyCadText.AlignmentPoint.Value.X, 
                hyCadText.AlignmentPoint.Value.Y, 
                0);
        }

        var (hAlign, vAlign) = ConvertAlignment(hyCadText.Alignment);
        text.HorizontalAlignment = hAlign;
        text.VerticalAlignment = vAlign;

        if (!string.IsNullOrEmpty(hyCadText.StyleName) && 
            document.TextStyles.TryGetValue(hyCadText.StyleName, out var textStyle))
        {
            text.Style = textStyle;
        }

        ApplyCommonProperties(text, hyCadText, document);
        
        return text;
    }

    private static HyCadTextAlignment ConvertAlignment(
        TextHorizontalAlignment hAlign, 
        TextVerticalAlignmentType vAlign)
    {
        return (hAlign, vAlign) switch
        {
            (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Baseline) => HyCadTextAlignment.Left,
            (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Baseline) => HyCadTextAlignment.Center,
            (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Baseline) => HyCadTextAlignment.Right,
            (TextHorizontalAlignment.Aligned, _) => HyCadTextAlignment.Aligned,
            (TextHorizontalAlignment.Middle, _) => HyCadTextAlignment.Middle,
            (TextHorizontalAlignment.Fit, _) => HyCadTextAlignment.Fit,
            (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Top) => HyCadTextAlignment.TopLeft,
            (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Top) => HyCadTextAlignment.TopCenter,
            (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Top) => HyCadTextAlignment.TopRight,
            (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Middle) => HyCadTextAlignment.MiddleLeft,
            (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Middle) => HyCadTextAlignment.MiddleCenter,
            (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Middle) => HyCadTextAlignment.MiddleRight,
            (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Bottom) => HyCadTextAlignment.BottomLeft,
            (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Bottom) => HyCadTextAlignment.BottomCenter,
            (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Bottom) => HyCadTextAlignment.BottomRight,
            _ => HyCadTextAlignment.Left
        };
    }

    private static (TextHorizontalAlignment, TextVerticalAlignmentType) ConvertAlignment(HyCadTextAlignment alignment)
    {
        return alignment switch
        {
            HyCadTextAlignment.Left => (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.Center => (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.Right => (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.Aligned => (TextHorizontalAlignment.Aligned, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.Middle => (TextHorizontalAlignment.Middle, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.Fit => (TextHorizontalAlignment.Fit, TextVerticalAlignmentType.Baseline),
            HyCadTextAlignment.TopLeft => (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Top),
            HyCadTextAlignment.TopCenter => (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Top),
            HyCadTextAlignment.TopRight => (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Top),
            HyCadTextAlignment.MiddleLeft => (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Middle),
            HyCadTextAlignment.MiddleCenter => (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Middle),
            HyCadTextAlignment.MiddleRight => (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Middle),
            HyCadTextAlignment.BottomLeft => (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Bottom),
            HyCadTextAlignment.BottomCenter => (TextHorizontalAlignment.Center, TextVerticalAlignmentType.Bottom),
            HyCadTextAlignment.BottomRight => (TextHorizontalAlignment.Right, TextVerticalAlignmentType.Bottom),
            _ => (TextHorizontalAlignment.Left, TextVerticalAlignmentType.Baseline)
        };
    }
}

/// <summary>
/// 多行文本转换器
/// </summary>
public class MTextConverter : EntityConverterBase<MText, HyCadMText>
{
    public override HyCadMText ToHyCadTyped(MText acadMText, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadMText);
        
        return new HyCadMText
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            Content = acadMText.Value,
            InsertionPoint = new HyCadPoint2D(acadMText.InsertPoint.X, acadMText.InsertPoint.Y),
            Height = acadMText.Height,
            ReferenceRectangleWidth = acadMText.RectangleWidth,
            Rotation = acadMText.Rotation,
            LineSpacingFactor = acadMText.LineSpacing,
            StyleName = acadMText.Style?.Name,
            AttachmentPoint = (int)acadMText.AttachmentPoint
        };
    }

    public override MText ToAcadTyped(HyCadMText hyCadMText, ConversionContext context, CadDocument document)
    {
        var mtext = new MText
        {
            Value = hyCadMText.Content,
            InsertPoint = new CSMath.XYZ(hyCadMText.InsertionPoint.X, hyCadMText.InsertionPoint.Y, 0),
            Height = hyCadMText.Height,
            RectangleWidth = hyCadMText.ReferenceRectangleWidth,
            LineSpacing = hyCadMText.LineSpacingFactor,
            AttachmentPoint = (AttachmentPointType)hyCadMText.AttachmentPoint
        };

        // Note: MText.Rotation is read-only in ACadSharp 3.x
        // Rotation is calculated from the XDirection vector
        // For now, we skip setting rotation for MText export

        if (!string.IsNullOrEmpty(hyCadMText.StyleName) && 
            document.TextStyles.TryGetValue(hyCadMText.StyleName, out var textStyle))
        {
            mtext.Style = textStyle;
        }

        ApplyCommonProperties(mtext, hyCadMText, document);
        
        return mtext;
    }
}
