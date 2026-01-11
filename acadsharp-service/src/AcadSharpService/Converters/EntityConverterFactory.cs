using ACadSharp;
using AcadSharpService.Models;

namespace AcadSharpService.Converters;

/// <summary>
/// 实体转换器工厂
/// </summary>
public class EntityConverterFactory
{
    private readonly ILogger<EntityConverterFactory> _logger;
    private readonly Dictionary<Type, IEntityConverter> _acadConverters = new();
    private readonly Dictionary<Type, IEntityConverter> _hyCadConverters = new();

    public EntityConverterFactory(
        ILogger<EntityConverterFactory> logger,
        IEnumerable<IEntityConverter> converters)
    {
        _logger = logger;

        foreach (var converter in converters)
        {
            RegisterConverter(converter);
        }
    }

    private void RegisterConverter(IEntityConverter converter)
    {
        // 获取转换器支持的类型
        var converterType = converter.GetType();
        var interfaces = converterType.GetInterfaces()
            .Where(i => i.IsGenericType && i.GetGenericTypeDefinition() == typeof(IEntityConverter<,>))
            .ToList();

        foreach (var iface in interfaces)
        {
            var typeArgs = iface.GetGenericArguments();
            var acadType = typeArgs[0];
            var hyCadType = typeArgs[1];

            _acadConverters[acadType] = converter;
            _hyCadConverters[hyCadType] = converter;

            _logger.LogDebug("Registered converter {ConverterType} for {AcadType} <-> {HyCadType}",
                converterType.Name, acadType.Name, hyCadType.Name);
        }
    }

    /// <summary>
    /// 将 ACadSharp 实体转换为 HyCad 实体
    /// </summary>
    public HyCadEntity? ConvertToHyCad(ACadSharp.Entities.Entity acadEntity, ConversionContext context)
    {
        var entityType = acadEntity.GetType();

        if (_acadConverters.TryGetValue(entityType, out var converter))
        {
            return converter.ToHyCad(acadEntity, context);
        }

        // 尝试查找基类转换器
        foreach (var (type, conv) in _acadConverters)
        {
            if (type.IsAssignableFrom(entityType))
            {
                return conv.ToHyCad(acadEntity, context);
            }
        }

        _logger.LogWarning("No converter found for ACadSharp entity type: {EntityType}", entityType.Name);
        context.Warnings.Add(new ConversionWarning(
            "UNSUPPORTED_ENTITY",
            $"No converter for entity type: {entityType.Name}",
            acadEntity.Handle.ToString()));

        return null;
    }

    /// <summary>
    /// 将 HyCad 实体转换为 ACadSharp 实体
    /// </summary>
    public ACadSharp.Entities.Entity? ConvertToAcad(HyCadEntity hyCadEntity, ConversionContext context, CadDocument document)
    {
        var entityType = hyCadEntity.GetType();

        if (_hyCadConverters.TryGetValue(entityType, out var converter))
        {
            return converter.ToAcad(hyCadEntity, context, document);
        }

        _logger.LogWarning("No converter found for HyCad entity type: {EntityType}", entityType.Name);
        context.Warnings.Add(new ConversionWarning(
            "UNSUPPORTED_ENTITY",
            $"No converter for entity type: {entityType.Name}",
            hyCadEntity.Id.ToString()));

        return null;
    }
}
