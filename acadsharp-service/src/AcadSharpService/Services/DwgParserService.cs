using System.Diagnostics;
using System.Runtime.CompilerServices;
using ACadSharp;
using ACadSharp.IO;
using AcadSharpService.Converters;
using AcadSharpService.Models;

namespace AcadSharpService.Services;

/// <summary>
/// DWG 文件解析服务实现
/// </summary>
public class DwgParserService : IDwgParserService
{
    private readonly ILogger<DwgParserService> _logger;
    private readonly EntityConverterFactory _converterFactory;

    public DwgParserService(
        ILogger<DwgParserService> logger,
        EntityConverterFactory converterFactory)
    {
        _logger = logger;
        _converterFactory = converterFactory;
    }

    public async Task<ConversionResult> ParseAsync(
        Stream dwgStream,
        DwgParseOptions options,
        CancellationToken cancellationToken = default)
    {
        var stopwatch = Stopwatch.StartNew();
        var warnings = new List<ConversionWarning>();

        _logger.LogInformation("Starting DWG parsing");

        // 使用 ACadSharp 解析 DWG 文件
        CadDocument cadDocument;
        try
        {
            using var reader = new DwgReader(dwgStream);
            cadDocument = await Task.Run(() => reader.Read(), cancellationToken);
        }
        catch (Exception ex)
        {
            _logger.LogError(ex, "Failed to parse DWG file");
            throw new FileFormatException("Failed to parse DWG file", ex);
        }

        // 创建转换上下文
        var context = new ConversionContext();

        // 转换图层
        var layers = new List<HyCadLayer>();
        foreach (var layer in cadDocument.Layers)
        {
            try
            {
                var hyCadLayer = ConvertLayer(layer);
                layers.Add(hyCadLayer);
                context.Layers[layer.Name] = hyCadLayer;
            }
            catch (Exception ex)
            {
                _logger.LogWarning(ex, "Failed to convert layer {LayerName}", layer.Name);
                warnings.Add(new ConversionWarning("LAYER_CONVERSION_FAILED", $"Failed to convert layer: {layer.Name}"));
            }
        }

        // 转换块定义
        var blocks = new List<HyCadBlock>();
        if (options.ParseBlocks)
        {
            foreach (var block in cadDocument.BlockRecords)
            {
                if (block.Name.StartsWith("*")) continue; // 跳过匿名块
                
                try
                {
                    var hyCadBlock = ConvertBlock(block, context);
                    blocks.Add(hyCadBlock);
                    context.Blocks[block.Name] = hyCadBlock;
                }
                catch (Exception ex)
                {
                    _logger.LogWarning(ex, "Failed to convert block {BlockName}", block.Name);
                    warnings.Add(new ConversionWarning("BLOCK_CONVERSION_FAILED", $"Failed to convert block: {block.Name}"));
                }
            }
        }

        // 转换标注样式
        var dimStyles = new List<HyCadDimensionStyle>();
        if (options.ParseDimStyles)
        {
            foreach (var dimStyle in cadDocument.DimensionStyles)
            {
                try
                {
                    var hyCadDimStyle = ConvertDimensionStyle(dimStyle);
                    dimStyles.Add(hyCadDimStyle);
                }
                catch (Exception ex)
                {
                    _logger.LogWarning(ex, "Failed to convert dimension style {StyleName}", dimStyle.Name);
                    warnings.Add(new ConversionWarning("DIMSTYLE_CONVERSION_FAILED", $"Failed to convert dimension style: {dimStyle.Name}"));
                }
            }
        }

        // 转换实体
        var entities = new List<HyCadEntity>();
        var modelSpace = cadDocument.ModelSpace;
        
        foreach (var entity in modelSpace.Entities)
        {
            cancellationToken.ThrowIfCancellationRequested();
            
            try
            {
                var hyCadEntity = _converterFactory.ConvertToHyCad(entity, context);
                if (hyCadEntity != null)
                {
                    entities.Add(hyCadEntity);
                }
            }
            catch (Exception ex)
            {
                _logger.LogWarning(ex, "Failed to convert entity {EntityType} with handle {Handle}", 
                    entity.GetType().Name, entity.Handle);
                warnings.Add(new ConversionWarning(
                    "ENTITY_CONVERSION_FAILED", 
                    $"Failed to convert entity: {entity.GetType().Name}",
                    entity.Handle.ToString()));
            }
        }

        stopwatch.Stop();

        var document = new HyCadDocument
        {
            Version = "1.0",
            Entities = entities,
            Layers = layers,
            Blocks = blocks,
            DimensionStyles = dimStyles,
            Metadata = new HyCadDocumentMetadata
            {
                SourceFormat = "DWG",
                SourceVersion = cadDocument.Header.Version.ToString(),
                CreatedAt = DateTimeOffset.UtcNow
            }
        };

        var metadata = new ConversionMetadata(
            "DWG",
            cadDocument.Header.Version.ToString(),
            entities.Count,
            layers.Count,
            blocks.Count,
            stopwatch.Elapsed
        );

        _logger.LogInformation("DWG parsing completed: {EntityCount} entities, {LayerCount} layers, {BlockCount} blocks in {ElapsedMs}ms",
            entities.Count, layers.Count, blocks.Count, stopwatch.ElapsedMilliseconds);

        return new ConversionResult(document, warnings, metadata);
    }

    public async IAsyncEnumerable<HyCadEntity> ParseStreamingAsync(
        Stream dwgStream,
        DwgParseOptions options,
        [EnumeratorCancellation] CancellationToken cancellationToken = default)
    {
        _logger.LogInformation("Starting streaming DWG parsing");

        CadDocument cadDocument;
        using var reader = new DwgReader(dwgStream);
        cadDocument = await Task.Run(() => reader.Read(), cancellationToken);

        var context = new ConversionContext();

        // 先加载图层到上下文
        foreach (var layer in cadDocument.Layers)
        {
            try
            {
                context.Layers[layer.Name] = ConvertLayer(layer);
            }
            catch
            {
                // 忽略图层转换错误
            }
        }

        // 流式返回实体
        foreach (var entity in cadDocument.ModelSpace.Entities)
        {
            cancellationToken.ThrowIfCancellationRequested();

            HyCadEntity? hyCadEntity = null;
            try
            {
                hyCadEntity = _converterFactory.ConvertToHyCad(entity, context);
            }
            catch (Exception ex)
            {
                _logger.LogWarning(ex, "Failed to convert entity in streaming mode");
            }

            if (hyCadEntity != null)
            {
                yield return hyCadEntity;
            }
        }
    }

    private static HyCadLayer ConvertLayer(ACadSharp.Tables.Layer layer)
    {
        return new HyCadLayer
        {
            Name = layer.Name,
            Color = ConvertColor(layer.Color),
            LinetypeName = layer.LineType?.Name ?? "Continuous",
            Lineweight = ConvertLineweight(layer.LineWeight),
            IsVisible = layer.IsOn,
            IsFrozen = layer.Flags.HasFlag(ACadSharp.Tables.LayerFlags.Frozen),
            IsLocked = layer.Flags.HasFlag(ACadSharp.Tables.LayerFlags.Locked),
            IsPlottable = layer.PlotFlag
        };
    }

    private HyCadBlock ConvertBlock(ACadSharp.Tables.BlockRecord block, ConversionContext context)
    {
        var entities = new List<HyCadEntity>();
        
        foreach (var entity in block.Entities)
        {
            try
            {
                var hyCadEntity = _converterFactory.ConvertToHyCad(entity, context);
                if (hyCadEntity != null)
                {
                    entities.Add(hyCadEntity);
                }
            }
            catch
            {
                // 忽略块内实体转换错误
            }
        }

        // Get base point from BlockEntity if available
        var basePoint = block.BlockEntity?.BasePoint ?? new CSMath.XYZ(0, 0, 0);

        return new HyCadBlock
        {
            Name = block.Name,
            BasePoint = new HyCadPoint2D(basePoint.X, basePoint.Y),
            Entities = entities,
            IsAnonymous = block.IsAnonymous,
            IsXref = false, // TODO: Check XRef status via block.Source or other means in ACadSharp 3.x
            XrefPath = null
        };
    }

    private static HyCadDimensionStyle ConvertDimensionStyle(ACadSharp.Tables.DimensionStyle dimStyle)
    {
        return new HyCadDimensionStyle
        {
            Name = dimStyle.Name,
            TextHeight = dimStyle.TextHeight,
            ArrowSize = dimStyle.ArrowSize,
            ExtensionLineOffset = dimStyle.ExtensionLineOffset,
            ExtensionLineExtension = dimStyle.ExtensionLineExtension,
            TextGap = dimStyle.DimensionLineGap,
            ScaleFactor = dimStyle.ScaleFactor,
            LinearScaleFactor = dimStyle.LinearScaleFactor,
            DecimalPlaces = dimStyle.DecimalPlaces,
            AngularDecimalPlaces = dimStyle.AngularDecimalPlaces,
            TextStyleName = dimStyle.Style?.Name,
            DimensionLineColor = ConvertColor(dimStyle.DimensionLineColor),
            ExtensionLineColor = ConvertColor(dimStyle.ExtensionLineColor),
            TextColor = ConvertColor(dimStyle.TextColor),
            Prefix = dimStyle.Prefix,
            Suffix = dimStyle.Suffix
        };
    }

    private static HyCadColor ConvertColor(ACadSharp.Color color)
    {
        if (color.IsByLayer)
            return HyCadColorByLayer.Instance;
        if (color.IsByBlock)
            return HyCadColorByBlock.Instance;
        if (color.IsTrueColor)
            return new HyCadColorRgb(color.R, color.G, color.B);
        
        return new HyCadColorIndex((byte)color.Index);
    }

    private static HyCadLineweight ConvertLineweight(LineWeightType lineweight)
    {
        return lineweight switch
        {
            LineWeightType.ByLayer => HyCadLineweightByLayer.Instance,
            LineWeightType.ByBlock => HyCadLineweightByBlock.Instance,
            LineWeightType.Default => HyCadLineweightDefault.Instance,
            _ => new HyCadLineweightValue((float)lineweight / 100f)
        };
    }
}

/// <summary>
/// 文件格式异常
/// </summary>
public class FileFormatException : Exception
{
    public FileFormatException(string message) : base(message) { }
    public FileFormatException(string message, Exception innerException) : base(message, innerException) { }
}
