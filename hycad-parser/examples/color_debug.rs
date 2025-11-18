/// 颜色调试工具
/// 
/// 用于验证DXF文件的颜色解析是否正确
/// 
/// 使用方法：
/// ```bash
/// cargo run --example color_debug -- path/to/file.dxf
/// ```

use hycad_parser::{DxfParser, FileParser};
use hycad_core_types::{Color, Entity};
use std::env;
use std::path::Path;

fn main() {
    // 获取命令行参数
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 2 {
        eprintln!("用法: {} <dxf文件路径>", args[0]);
        eprintln!("示例: {} drawing.dxf", args[0]);
        std::process::exit(1);
    }
    
    let file_path = &args[1];
    
    println!("===========================================");
    println!("DXF颜色调试工具");
    println!("===========================================");
    println!("文件: {}", file_path);
    println!();
    
    // 解析DXF文件
    let parser = DxfParser::new();
    let geometry = match parser.parse_file(Path::new(file_path)) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("错误: 无法解析DXF文件: {:?}", e);
            std::process::exit(1);
        }
    };
    
    println!("✓ 文件解析成功");
    println!("  - 图层数量: {}", geometry.layers.len());
    println!("  - 实体数量: {}", geometry.entities.len());
    println!();
    
    // 显示图层颜色
    println!("=== 图层颜色信息 ===");
    println!();
    
    for (name, layer) in &geometry.layers {
        let (r, g, b, a) = layer.color.resolve(None);
        let color_desc = describe_color(&layer.color);
        
        println!("图层: '{}'", name);
        println!("  可见: {}", if layer.visible { "是" } else { "否" });
        println!("  锁定: {}", if layer.locked { "是" } else { "否" });
        println!("  颜色类型: {}", color_desc);
        println!("  RGB值: ({}, {}, {})", r, g, b);
        println!("  Alpha: {}", a);
        println!("  十六进制: #{:02X}{:02X}{:02X}", r, g, b);
        println!("  颜色预览: {}", color_block(r, g, b));
        println!();
    }
    
    // 显示实体颜色（前20个）
    println!("=== 实体颜色信息（前20个）===");
    println!();
    
    let mut entity_count = 0;
    for (i, entity) in geometry.entities.iter().enumerate() {
        if entity_count >= 20 {
            println!("... 还有 {} 个实体未显示", geometry.entities.len() - 20);
            break;
        }
        
        let (entity_type, style, layer_name) = match entity {
            Entity::Line { style, layer, .. } => ("直线", style, layer),
            Entity::Circle { style, layer, .. } => ("圆", style, layer),
            Entity::Arc { style, layer, .. } => ("圆弧", style, layer),
            Entity::Polyline { style, layer, .. } => ("多段线", style, layer),
            Entity::Ellipse { style, layer, .. } => ("椭圆", style, layer),
            Entity::Text { style, layer, .. } => ("文字", style, layer),
            Entity::Point { style, layer, .. } => ("点", style, layer),
            _ => continue,
        };
        
        let layer_obj = geometry.layers.get(layer_name);
        let (r, g, b, _a) = style.color.resolve(layer_obj);
        let color_desc = describe_color(&style.color);
        
        println!("实体 #{}: {}", i + 1, entity_type);
        println!("  图层: '{}'", layer_name);
        println!("  颜色类型: {}", color_desc);
        
        if style.color.is_by_layer() {
            if let Some(layer) = layer_obj {
                let layer_color_desc = describe_color(&layer.color);
                println!("  继承自图层: {}", layer_color_desc);
            }
        }
        
        println!("  RGB值: ({}, {}, {})", r, g, b);
        println!("  十六进制: #{:02X}{:02X}{:02X}", r, g, b);
        println!("  颜色预览: {}", color_block(r, g, b));
        println!("  线宽: {}", style.width);
        println!();
        
        entity_count += 1;
    }
    
    // 统计颜色使用情况
    println!("=== 颜色使用统计 ===");
    println!();
    
    let mut color_counts = std::collections::HashMap::new();
    
    for entity in &geometry.entities {
        let style = match entity {
            Entity::Line { style, .. } => style,
            Entity::Circle { style, .. } => style,
            Entity::Arc { style, .. } => style,
            Entity::Polyline { style, .. } => style,
            Entity::Ellipse { style, .. } => style,
            Entity::Text { style, .. } => style,
            Entity::Point { style, .. } => style,
            _ => continue,
        };
        
        let color_key = format!("{:?}", style.color);
        *color_counts.entry(color_key).or_insert(0) += 1;
    }
    
    let mut sorted_colors: Vec<_> = color_counts.iter().collect();
    sorted_colors.sort_by(|a, b| b.1.cmp(a.1));
    
    for (color, count) in sorted_colors.iter().take(10) {
        println!("  {}: {} 个实体", color, count);
    }
    
    if sorted_colors.len() > 10 {
        println!("  ... 还有 {} 种颜色", sorted_colors.len() - 10);
    }
    
    println!();
    println!("===========================================");
    println!("调试完成");
    println!("===========================================");
}

/// 描述颜色类型
fn describe_color(color: &Color) -> String {
    match color {
        Color::Index(idx) => {
            let (r, g, b) = Color::aci_to_rgb(*idx);
            format!("ACI索引 {} (RGB: {}, {}, {})", idx, r, g, b)
        }
        Color::Rgb(r, g, b) => format!("真彩色 RGB({}, {}, {})", r, g, b),
        Color::Rgba(r, g, b, a) => format!("真彩色 RGBA({}, {}, {}, {})", r, g, b, a),
        Color::ByLayer => "ByLayer (继承图层颜色)".to_string(),
        Color::ByBlock => "ByBlock (继承块颜色)".to_string(),
    }
}

/// 生成颜色块的ANSI转义序列（用于终端显示）
fn color_block(r: u8, g: u8, b: u8) -> String {
    // 使用ANSI 24位真彩色
    format!("\x1b[48;2;{};{};{}m    \x1b[0m", r, g, b)
}
