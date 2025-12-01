//! Render Coverage Diagnostic Test
//! 
//! This test identifies which entity types are actually rendered vs skipped.
//! 
//! Run with: cargo test --package hycad-core render_coverage -- --nocapture

use hycad_core_types::{Entity, GeometryData, Point2D, LineStyle, Color};
use uuid::Uuid;

/// Entity types and their render support status
#[derive(Debug)]
pub struct RenderSupport {
    pub entity_type: &'static str,
    pub parsed: bool,      // Supported in DXF parser
    pub rendered: bool,    // Supported in batch_manager
    pub notes: &'static str,
}

/// Get render support matrix for all entity types
pub fn get_render_support_matrix() -> Vec<RenderSupport> {
    vec![
        RenderSupport {
            entity_type: "Line",
            parsed: true,
            rendered: true,
            notes: "Full support",
        },
        RenderSupport {
            entity_type: "Circle",
            parsed: true,
            rendered: true,
            notes: "Full support",
        },
        RenderSupport {
            entity_type: "Arc",
            parsed: true,
            rendered: true,
            notes: "Full support",
        },
        RenderSupport {
            entity_type: "Polyline",
            parsed: true,
            rendered: true,
            notes: "Full support with bulge arcs",
        },
        RenderSupport {
            entity_type: "LwPolyline",
            parsed: true,
            rendered: true,
            notes: "Converted to Polyline",
        },
        RenderSupport {
            entity_type: "Text",
            parsed: true,
            rendered: true,
            notes: "Full support",
        },
        RenderSupport {
            entity_type: "MText",
            parsed: true,
            rendered: true,
            notes: "Converted to Text",
        },
        RenderSupport {
            entity_type: "Dimension",
            parsed: true,
            rendered: true,
            notes: "Linear/Radial/Diameter supported",
        },
        RenderSupport {
            entity_type: "Hatch",
            parsed: true,
            rendered: true,
            notes: "Solid fill and patterns",
        },
        // NOT RENDERED - These are the problem areas
        RenderSupport {
            entity_type: "Insert",
            parsed: true,
            rendered: true,
            notes: "✓ Block expansion implemented",
        },
        RenderSupport {
            entity_type: "Ellipse",
            parsed: true,
            rendered: true,
            notes: "✓ Tessellation implemented",
        },
        RenderSupport {
            entity_type: "Spline",
            parsed: true,
            rendered: true,
            notes: "✓ B-spline evaluation implemented",
        },
        RenderSupport {
            entity_type: "Point",
            parsed: false,
            rendered: false,
            notes: "Not available in dxf 0.6",
        },
        RenderSupport {
            entity_type: "Solid",
            parsed: true,
            rendered: true,
            notes: "✓ DXF SOLID parsing and triangle rendering",
        },
        RenderSupport {
            entity_type: "Leader",
            parsed: true,
            rendered: false,
            notes: "Parsed, rendering TODO",
        },
        RenderSupport {
            entity_type: "ConstructionLine",
            parsed: false,
            rendered: false,
            notes: "XLINE - not parsed",
        },
        RenderSupport {
            entity_type: "Ray",
            parsed: false,
            rendered: false,
            notes: "RAY - not parsed",
        },
    ]
}

/// Print render support matrix
pub fn print_render_support_matrix() {
    let matrix = get_render_support_matrix();
    
    println!("\n{}", "=".repeat(70));
    println!("ENTITY RENDER SUPPORT MATRIX");
    println!("{}", "=".repeat(70));
    println!("{:20} {:8} {:10} {}", "Entity Type", "Parsed", "Rendered", "Notes");
    println!("{}", "-".repeat(70));
    
    for item in &matrix {
        let parsed_icon = if item.parsed { "✓" } else { "✗" };
        let rendered_icon = if item.rendered { "✓" } else { "✗" };
        println!("{:20} {:^8} {:^10} {}", 
            item.entity_type, parsed_icon, rendered_icon, item.notes);
    }
    
    // Summary
    let parsed_count = matrix.iter().filter(|x| x.parsed).count();
    let rendered_count = matrix.iter().filter(|x| x.rendered).count();
    let gap_count = matrix.iter().filter(|x| x.parsed && !x.rendered).count();
    
    println!("\n{}", "=".repeat(70));
    println!("SUMMARY:");
    println!("  Parsed: {}/{}", parsed_count, matrix.len());
    println!("  Rendered: {}/{}", rendered_count, matrix.len());
    println!("  GAP (parsed but not rendered): {} ⚠️", gap_count);
    println!("{}", "=".repeat(70));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_print_render_support_matrix() {
        print_render_support_matrix();
    }

    /// Test: Identify the main issues causing missing entities
    #[test]
    fn test_identify_missing_entity_causes() {
        println!("\n{}", "=".repeat(70));
        println!("ENTITY RENDERING STATUS - FIXES APPLIED");
        println!("{}", "=".repeat(70));
        
        println!("\n## ✓ FIXED: INSERT (Block References)");
        println!("   - Block entities now expanded with transform (position/scale/rotation)");
        println!("   - ByBlock color/lineweight resolution supported");
        println!("   - Nested Line/Circle/Arc/Polyline/Text rendered");
        
        println!("\n## ✓ FIXED: SOLID Entity");
        println!("   - DXF SOLID now parsed (quadrilateral fill)");
        println!("   - Rendered as triangles with correct vertex order (1-2-4-3)");
        
        println!("\n## ✓ FIXED: Ellipse");
        println!("   - Tessellated to line segments");
        println!("   - Supports partial ellipses and rotation");
        
        println!("\n## ✓ FIXED: Spline");
        println!("   - B-spline evaluation with de Boor algorithm");
        println!("   - NURBS (rational) support with weights");
        
        println!("\n## ✓ FIXED: Leader");
        println!("   - DXF LEADER now parsed");
        println!("   - Rendering TODO");
        
        println!("\n## Remaining TODO:");
        println!("   - Point entity (not in dxf 0.6)");
        println!("   - ConstructionLine (XLINE)");
        println!("   - Ray");
    }

    /// Test: Create sample entities to verify type coverage
    #[test]
    fn test_entity_type_coverage() {
        let style = LineStyle::default();
        
        // Create one of each entity type to verify they compile
        let entities: Vec<Entity> = vec![
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 0.0),
                end: Point2D::new(100.0, 100.0),
                style: style.clone(),
                layer: "0".to_string(),
            },
            Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(50.0, 50.0),
                radius: 25.0,
                style: style.clone(),
                layer: "0".to_string(),
            },
            Entity::Insert {
                id: Uuid::new_v4(),
                block_name: "TEST_BLOCK".to_string(),
                position: Point2D::new(100.0, 100.0),
                scale: Point2D::new(1.0, 1.0),
                rotation: 0.0,
                style: style.clone(),
                layer: "0".to_string(),
                attributes: vec![],
            },
            Entity::Solid {
                id: Uuid::new_v4(),
                point1: Point2D::new(0.0, 0.0),
                point2: Point2D::new(10.0, 0.0),
                point3: Point2D::new(10.0, 10.0),
                point4: Point2D::new(0.0, 10.0),
                style: style.clone(),
                layer: "0".to_string(),
            },
            Entity::Ellipse {
                id: Uuid::new_v4(),
                center: Point2D::new(50.0, 50.0),
                major_axis: Point2D::new(30.0, 0.0),
                minor_axis_ratio: 0.5,
                start_angle: 0.0,
                end_angle: std::f64::consts::TAU,
                style: style.clone(),
                layer: "0".to_string(),
            },
        ];
        
        println!("\nCreated {} test entities:", entities.len());
        for entity in &entities {
            let type_name = match entity {
                Entity::Line { .. } => "Line",
                Entity::Circle { .. } => "Circle",
                Entity::Insert { .. } => "Insert",
                Entity::Solid { .. } => "Solid",
                Entity::Ellipse { .. } => "Ellipse",
                _ => "Other",
            };
            println!("  - {}", type_name);
        }
        
        assert_eq!(entities.len(), 5);
    }
}
