using AcadSharpService.Converters;

namespace AcadSharpService.Infrastructure;

/// <summary>
/// 服务注册扩展方法
/// </summary>
public static class ServiceCollectionExtensions
{
    /// <summary>
    /// 注册所有实体转换器
    /// </summary>
    public static IServiceCollection AddEntityConverters(this IServiceCollection services)
    {
        // 注册转换器工厂
        services.AddSingleton<EntityConverterFactory>();

        // 基础几何实体转换器
        services.AddSingleton<IEntityConverter, LineConverter>();
        services.AddSingleton<IEntityConverter, CircleConverter>();
        services.AddSingleton<IEntityConverter, ArcConverter>();
        services.AddSingleton<IEntityConverter, PointConverter>();
        services.AddSingleton<IEntityConverter, EllipseConverter>();
        
        // 多段线转换器
        services.AddSingleton<IEntityConverter, LwPolylineConverter>();
        services.AddSingleton<IEntityConverter, Polyline2DConverter>();
        
        // 复杂几何实体转换器
        services.AddSingleton<IEntityConverter, SplineConverter>();
        services.AddSingleton<IEntityConverter, HatchConverter>();
        
        // 文本转换器
        services.AddSingleton<IEntityConverter, TextConverter>();
        services.AddSingleton<IEntityConverter, MTextConverter>();
        
        // 标注转换器
        services.AddSingleton<IEntityConverter, DimensionConverter>();
        
        // 块引用转换器
        services.AddSingleton<IEntityConverter, InsertConverter>();

        return services;
    }
}
