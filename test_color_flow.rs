use hycad_parser::{DxfParser, FileParser};
use hycad_core::BatchManager;
use std::path::Path;

fn main() {
    // 解析测试DXF
    let parser = DxfParser::new();
    let geometry = parser.parse_file(Path::new("test_colors.dxf")).unwrap();
    
    println!("=== 解析结果 ===");
    println!("图层数: {}", geometry.layers.len());
    println!("实体数: {}", geometry.entities.len());
    
    // 创建BatchManager并更新
    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);
    
    // 获取实例
    let line_instances = batch_manager.get_line_instances();
    let circle_instances = batch_manager.get_circle_instances();
    
    println!("\n=== 渲染实例 ===");
    println!("线实例数: {}", line_instances.len());
    println!("圆实例数: {}", circle_instances.len());
    
    println!("\n=== 线颜色 ===");
    for (i, instance) in line_instances.iter().take(10).enumerate() {
        println!("线 {}: RGBA({:.3}, {:.3}, {:.3}, {:.3})", 
            i, instance.color[0], instance.color[1], instance.color[2], instance.color[3]);
    }
    
    println!("\n=== 圆颜色 ===");
    for (i, instance) in circle_instances.iter().take(10).enumerate() {
        println!("圆 {}: RGBA({:.3}, {:.3}, {:.3}, {:.3})", 
            i, instance.color[0], instance.color[1], instance.color[2], instance.color[3]);
    }
}
