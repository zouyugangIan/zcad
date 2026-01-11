using ACadSharp;
using ACadSharp.Entities;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 块引用转换器
/// </summary>
public class InsertConverter : EntityConverterBase<Insert, HyCadInsert>
{
    public override HyCadInsert ToHyCadTyped(Insert acadInsert, ConversionContext context)
    {
        var (id, layer, style, handle) = ConvertCommonProperties(acadInsert);
        
        return new HyCadInsert
        {
            Id = id,
            Layer = layer,
            Style = style,
            Handle = handle,
            BlockName = acadInsert.Block?.Name ?? string.Empty,
            InsertionPoint = new HyCadPoint2D(acadInsert.InsertPoint.X, acadInsert.InsertPoint.Y),
            ScaleX = acadInsert.XScale,
            ScaleY = acadInsert.YScale,
            ScaleZ = acadInsert.ZScale,
            Rotation = acadInsert.Rotation,
            ColumnCount = acadInsert.ColumnCount,
            RowCount = acadInsert.RowCount,
            ColumnSpacing = acadInsert.ColumnSpacing,
            RowSpacing = acadInsert.RowSpacing
        };
    }

    public override Insert ToAcadTyped(HyCadInsert hyCadInsert, ConversionContext context, CadDocument document)
    {
        // Get block reference - Insert requires a BlockRecord in constructor
        ACadSharp.Tables.BlockRecord? block = null;
        if (!string.IsNullOrEmpty(hyCadInsert.BlockName) &&
            document.BlockRecords.TryGetValue(hyCadInsert.BlockName, out var foundBlock))
        {
            block = foundBlock;
        }
        
        // If block not found, use model space as fallback
        block ??= document.ModelSpace;

        var insert = new Insert(block)
        {
            InsertPoint = new CSMath.XYZ(hyCadInsert.InsertionPoint.X, hyCadInsert.InsertionPoint.Y, 0),
            XScale = hyCadInsert.ScaleX,
            YScale = hyCadInsert.ScaleY,
            ZScale = hyCadInsert.ScaleZ,
            Rotation = hyCadInsert.Rotation,
            ColumnCount = (ushort)hyCadInsert.ColumnCount,
            RowCount = (ushort)hyCadInsert.RowCount,
            ColumnSpacing = hyCadInsert.ColumnSpacing,
            RowSpacing = hyCadInsert.RowSpacing
        };

        ApplyCommonProperties(insert, hyCadInsert, document);
        
        return insert;
    }
}
