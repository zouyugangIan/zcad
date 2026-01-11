using ACadSharp;
using ACadSharp.IO;
using ACadSharp.Entities;

Console.WriteLine("=== ACadSharp 测试程序 ===\n");

// 检查命令行参数
if (args.Length == 0)
{
    Console.WriteLine("用法: dotnet run <dwg或dxf文件路径>");
    Console.WriteLine("示例: dotnet run test.dwg");
    Console.WriteLine("      dotnet run drawing.dxf");
    return;
}

string filePath = args[0];

if (!File.Exists(filePath))
{
    Console.WriteLine($"错误: 文件不存在 - {filePath}");
    return;
}

try
{
    CadDocument? doc = null;
    string ext = Path.GetExtension(filePath).ToLower();

    Console.WriteLine($"正在读取文件: {filePath}");
    Console.WriteLine($"文件大小: {new FileInfo(filePath).Length / 1024.0:F2} KB\n");

    // 根据扩展名选择读取方式
    if (ext == ".dwg")
    {
        using var reader = new DwgReader(filePath);
        doc = reader.Read();
        Console.WriteLine("✓ DWG 文件读取成功!\n");
    }
    else if (ext == ".dxf")
    {
        using var reader = new DxfReader(filePath);
        doc = reader.Read();
        Console.WriteLine("✓ DXF 文件读取成功!\n");
    }
    else
    {
        Console.WriteLine($"错误: 不支持的文件格式 - {ext}");
        return;
    }

    // 显示文档信息
    Console.WriteLine("=== 文档信息 ===");
    Console.WriteLine($"AutoCAD 版本: {doc.Header.Version}");
    Console.WriteLine($"创建时间: {doc.Header.CreateDateTime}");
    Console.WriteLine($"修改时间: {doc.Header.UpdateDateTime}");
    Console.WriteLine();

    // 统计图层
    Console.WriteLine("=== 图层列表 ===");
    foreach (var layer in doc.Layers)
    {
        Console.WriteLine($"  - {layer.Name} (颜色: {layer.Color})");
    }
    Console.WriteLine($"共 {doc.Layers.Count()} 个图层\n");

    // 统计实体
    Console.WriteLine("=== 实体统计 ===");
    var entities = doc.Entities.ToList();
    var entityGroups = entities.GroupBy(e => e.GetType().Name)
                               .OrderByDescending(g => g.Count());

    foreach (var group in entityGroups)
    {
        Console.WriteLine($"  {group.Key}: {group.Count()}");
    }
    Console.WriteLine($"共 {entities.Count} 个实体\n");

    // 显示前 10 个实体的详细信息
    Console.WriteLine("=== 前 10 个实体详情 ===");
    int count = 0;
    foreach (var entity in entities.Take(10))
    {
        count++;
        Console.WriteLine($"\n[{count}] {entity.GetType().Name}");
        Console.WriteLine($"    图层: {entity.Layer?.Name ?? "无"}");
        Console.WriteLine($"    颜色: {entity.Color}");

        // 根据实体类型显示特定信息
        if (entity is Line line)
        {
            Console.WriteLine($"    起点: ({line.StartPoint.X:F2}, {line.StartPoint.Y:F2})");
            Console.WriteLine($"    终点: ({line.EndPoint.X:F2}, {line.EndPoint.Y:F2})");
        }
        else if (entity is Circle circle)
        {
            Console.WriteLine($"    圆心: ({circle.Center.X:F2}, {circle.Center.Y:F2})");
            Console.WriteLine($"    半径: {circle.Radius:F2}");
        }
        else if (entity is Arc arc)
        {
            Console.WriteLine($"    圆心: ({arc.Center.X:F2}, {arc.Center.Y:F2})");
            Console.WriteLine($"    半径: {arc.Radius:F2}");
            Console.WriteLine($"    起始角: {arc.StartAngle * 180 / Math.PI:F2}°");
            Console.WriteLine($"    终止角: {arc.EndAngle * 180 / Math.PI:F2}°");
        }
        else if (entity is MText mtext)
        {
            var content = mtext.Value ?? "";
            if (content.Length > 50) content = content.Substring(0, 50) + "...";
            Console.WriteLine($"    内容: {content}");
            Console.WriteLine($"    位置: ({mtext.InsertPoint.X:F2}, {mtext.InsertPoint.Y:F2})");
        }
        else if (entity is TextEntity text)
        {
            Console.WriteLine($"    内容: {text.Value}");
            Console.WriteLine($"    位置: ({text.InsertPoint.X:F2}, {text.InsertPoint.Y:F2})");
            Console.WriteLine($"    高度: {text.Height:F2}");
        }
        else if (entity is LwPolyline lwpolyline)
        {
            Console.WriteLine($"    顶点数: {lwpolyline.Vertices.Count}");
            Console.WriteLine($"    闭合: {lwpolyline.IsClosed}");
        }
    }

    // 导出为 DXF 测试
    string outputPath = Path.ChangeExtension(filePath, "_output.dxf");
    Console.WriteLine($"\n=== 导出测试 ===");
    Console.WriteLine($"正在导出到: {outputPath}");

    using (var writer = new DxfWriter(outputPath, doc, false))
    {
        writer.OnNotification += (sender, e) => Console.WriteLine($"  通知: {e.Message}");
        writer.Write();
    }
    Console.WriteLine("✓ DXF 导出成功!");

    Console.WriteLine("\n=== 测试完成 ===");
}
catch (Exception ex)
{
    Console.WriteLine($"\n错误: {ex.Message}");
    Console.WriteLine($"详情: {ex.StackTrace}");
}
