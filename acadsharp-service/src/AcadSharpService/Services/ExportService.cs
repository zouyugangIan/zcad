using ACadSharp;
using ACadSharp.IO;
using AcadSharpService.Converters;
using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// 文件导出服务实现
/// </summary>
public class ExportService : IExportService
{
    private readonly ILogger<ExportService> _logger;
    private readonly EntityConverterFactory _converterFactory;

    public ExportService(
        ILogger<ExportService> logger,
        EntityConverterFactory converterFactory)
    {
        _logger = logger;
        _converterFactory = converterFactory;
    }

    public async Task<Stream> ExportToDwgAsync(
        HyCadDocument document,
        DwgExportOptions options,
        CancellationToken cancellationToken = default)
    {
        _logger.LogInformation("Starting DWG export with version {Version}", options.Version);

        var cadDocument = await ConvertToCadDocumentAsync(document, options.Version, cancellationToken);

        var memoryStream = new MemoryStream();
        
        await Task.Run(() =>
        {
            using var writer = new DwgWriter(memoryStream, cadDocument);
            writer.Write();
        }, cancellationToken);

        memoryStream.Position = 0;
        
        _logger.LogInformation("DWG export completed: {Size} bytes", memoryStream.Length);
        
        return memoryStream;
    }

    public async Task<Stream> ExportToDxfAsync(
        HyCadDocument document,
        DxfExportOptions options,
        CancellationToken cancellationToken = default)
    {
        _logger.LogInformation("Starting DXF export with version {Version}, binary={Binary}", 
            options.Version, options.Binary);

        var cadDocument = await ConvertToCadDocumentAsync(document, (DwgVersion)(int)options.Version, cancellationToken);

        var memoryStream = new MemoryStream();
        
        await Task.Run(() =>
        {
            using var writer = new DxfWriter(memoryStream, cadDocument, options.Binary);
            writer.Write();
        }, cancellationToken);

        memoryStream.Position = 0;
        
        _logger.LogInformation("DXF export completed: {Size} bytes", memoryStream.Length);
        
        return memoryStream;
    }

    private async Task<CadDocument> ConvertToCadDocumentAsync(
        HyCadDocument document,
        DwgVersion version,
        CancellationToken cancellationToken)
    {
        return await Task.Run(() =>
        {
            var cadDocument = new CadDocument();
            cadDocument.Header.Version = ConvertVersion(version);

            var context = new ConversionContext();

            // 创建图层
            foreach (var layer in document.Layers)
            {
                cancellationToken.ThrowIfCancellationRequested();
                
                var cadLayer = ConvertLayer(layer);
                if (!cadDocument.Layers.Contains(cadLayer.Name))
                {
                    cadDocument.Layers.Add(cadLayer);
                }
                context.Layers[layer.Name] = layer;
            }

            // 创建块定义
            foreach (var block in document.Blocks)
            {
                cancellationToken.ThrowIfCancellationRequested();
                
                var cadBlock = ConvertBlock(block, context, cadDocument);
                context.Blocks[block.Name] = block;
            }

            // 创建标注样式
            foreach (var dimStyle in document.DimensionStyles)
            {
                cancellationToken.ThrowIfCancellationRequested();
                
                var cadDimStyle = ConvertDimensionStyle(dimStyle);
                if (!cadDocument.DimensionStyles.Contains(cadDimStyle.Name))
                {
                    cadDocument.DimensionStyles.Add(cadDimStyle);
                }
            }

            // 创建实体
            foreach (var entity in document.Entities)
            {
                cancellationToken.ThrowIfCancellationRequested();
                
                try
                {
                    var cadEntity = _converterFactory.ConvertToAcad(entity, context, cadDocument);
                    if (cadEntity != null)
                    {
                        cadDocument.ModelSpace.Entities.Add(cadEntity);
                    }
                }
                catch (Exception ex)
                {
                    _logger.LogWarning(ex, "Failed to convert entity {EntityType} to CAD format", 
                        entity.GetType().Name);
                }
            }

            return cadDocument;
        }, cancellationToken);
    }

    private static ACadVersion ConvertVersion(DwgVersion version)
    {
        return version switch
        {
            DwgVersion.AC1015 => ACadVersion.AC1015,
            DwgVersion.AC1018 => ACadVersion.AC1018,
            DwgVersion.AC1021 => ACadVersion.AC1021,
            DwgVersion.AC1024 => ACadVersion.AC1024,
            DwgVersion.AC1027 => ACadVersion.AC1027,
            DwgVersion.AC1032 => ACadVersion.AC1032,
            _ => ACadVersion.AC1032
        };
    }

    private static ACadSharp.Tables.Layer ConvertLayer(HyCadLayer layer)
    {
        var cadLayer = new ACadSharp.Tables.Layer(layer.Name)
        {
            Color = ConvertColor(layer.Color),
            LineWeight = ConvertLineweight(layer.Lineweight),
            IsOn = layer.IsVisible,
            PlotFlag = layer.IsPlottable
        };

        if (layer.IsFrozen)
            cadLayer.Flags |= ACadSharp.Tables.LayerFlags.Frozen;
        if (layer.IsLocked)
            cadLayer.Flags |= ACadSharp.Tables.LayerFlags.Locked;

        return cadLayer;
    }

    private ACadSharp.Tables.BlockRecord ConvertBlock(
        HyCadBlock block, 
        ConversionContext context,
        CadDocument cadDocument)
    {
        var cadBlock = new ACadSharp.Tables.BlockRecord(block.Name);
        
        // Set base point via BlockEntity
        if (cadBlock.BlockEntity != null)
        {
            cadBlock.BlockEntity.BasePoint = new CSMath.XYZ(block.BasePoint.X, block.BasePoint.Y, 0);
        }

        foreach (var entity in block.Entities)
        {
            try
            {
                var cadEntity = _converterFactory.ConvertToAcad(entity, context, cadDocument);
                if (cadEntity != null)
                {
                    cadBlock.Entities.Add(cadEntity);
                }
            }
            catch (Exception ex)
            {
                _logger.LogWarning(ex, "Failed to convert block entity");
            }
        }

        cadDocument.BlockRecords.Add(cadBlock);
        return cadBlock;
    }

    private static ACadSharp.Tables.DimensionStyle ConvertDimensionStyle(HyCadDimensionStyle dimStyle)
    {
        return new ACadSharp.Tables.DimensionStyle(dimStyle.Name)
        {
            TextHeight = dimStyle.TextHeight,
            ArrowSize = dimStyle.ArrowSize,
            ExtensionLineOffset = dimStyle.ExtensionLineOffset,
            ExtensionLineExtension = dimStyle.ExtensionLineExtension,
            DimensionLineGap = dimStyle.TextGap,
            ScaleFactor = dimStyle.ScaleFactor,
            LinearScaleFactor = dimStyle.LinearScaleFactor,
            DecimalPlaces = (short)dimStyle.DecimalPlaces,
            AngularDecimalPlaces = (short)dimStyle.AngularDecimalPlaces,
            Prefix = dimStyle.Prefix ?? string.Empty,
            Suffix = dimStyle.Suffix ?? string.Empty
        };
    }

    private static ACadSharp.Color ConvertColor(HyCadColor color)
    {
        return color switch
        {
            HyCadColorByLayer => ACadSharp.Color.ByLayer,
            HyCadColorByBlock => ACadSharp.Color.ByBlock,
            HyCadColorIndex idx => new ACadSharp.Color(idx.Index),
            HyCadColorRgb rgb => new ACadSharp.Color(rgb.R, rgb.G, rgb.B),
            _ => ACadSharp.Color.ByLayer
        };
    }

    private static LineWeightType ConvertLineweight(HyCadLineweight lineweight)
    {
        return lineweight switch
        {
            HyCadLineweightByLayer => LineWeightType.ByLayer,
            HyCadLineweightByBlock => LineWeightType.ByBlock,
            HyCadLineweightDefault => LineWeightType.Default,
            HyCadLineweightValue v => (LineWeightType)(int)(v.Millimeters * 100),
            _ => LineWeightType.ByLayer
        };
    }
}
