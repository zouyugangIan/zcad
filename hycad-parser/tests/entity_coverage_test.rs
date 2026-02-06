//! Entity Coverage Diagnostic Test
//!
//! This test analyzes DXF files to identify:
//! 1. Which entity types are present
//! 2. Which entity types are parsed vs skipped
//! 3. Block references (INSERT) and their expansion status
//!
//! Run with: cargo test --package hycad-parser entity_coverage -- --nocapture

use hycad_core_types::Entity;
use std::collections::HashMap;

/// Analyze entity type distribution in parsed geometry
pub fn analyze_entity_distribution(entities: &[Entity]) -> HashMap<String, usize> {
    let mut counts: HashMap<String, usize> = HashMap::new();

    for entity in entities {
        let type_name = match entity {
            Entity::Line { .. } => "Line",
            Entity::Circle { .. } => "Circle",
            Entity::Arc { .. } => "Arc",
            Entity::Polyline { .. } => "Polyline",
            Entity::Ellipse { .. } => "Ellipse",
            Entity::Text { .. } => "Text",
            Entity::Point { .. } => "Point",
            Entity::Spline { .. } => "Spline",
            Entity::Hatch { .. } => "Hatch",
            Entity::Dimension { .. } => "Dimension",
            Entity::Insert { .. } => "Insert",
            Entity::ConstructionLine { .. } => "ConstructionLine",
            Entity::Ray { .. } => "Ray",
            Entity::Solid { .. } => "Solid",
            Entity::Leader { .. } => "Leader",
        };
        *counts.entry(type_name.to_string()).or_insert(0) += 1;
    }

    counts
}

/// Analyze block references and their target blocks
pub fn analyze_block_references(entities: &[Entity]) -> Vec<(String, usize)> {
    let mut block_refs: HashMap<String, usize> = HashMap::new();

    for entity in entities {
        if let Entity::Insert { block_name, .. } = entity {
            *block_refs.entry(block_name.clone()).or_insert(0) += 1;
        }
    }

    let mut sorted: Vec<_> = block_refs.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1));
    sorted
}

/// Print entity distribution summary
pub fn print_entity_summary(counts: &HashMap<String, usize>) {
    println!("\n=== Entity Type Distribution ===");
    let mut sorted: Vec<_> = counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1));

    let total: usize = counts.values().sum();
    println!("Total entities: {}", total);
    println!();

    // Categorize by render support
    let rendered = [
        "Line",
        "Circle",
        "Arc",
        "Polyline",
        "Text",
        "Dimension",
        "Hatch",
    ];
    let not_rendered = [
        "Insert",
        "Ellipse",
        "Spline",
        "Point",
        "Solid",
        "Leader",
        "ConstructionLine",
        "Ray",
    ];

    println!("RENDERED (supported in batch_manager):");
    for (name, count) in &sorted {
        if rendered.contains(&name.as_str()) {
            let pct = (**count as f64 / total as f64) * 100.0;
            println!("  {:20} {:6} ({:.1}%)", name, count, pct);
        }
    }

    println!("\nNOT RENDERED (skipped in batch_manager):");
    for (name, count) in &sorted {
        if not_rendered.contains(&name.as_str()) {
            let pct = (**count as f64 / total as f64) * 100.0;
            println!("  {:20} {:6} ({:.1}%) ⚠️", name, count, pct);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_parser::{DxfParser, FileParser};
    use std::path::Path;

    /// Test: Analyze a real DXF file for entity coverage
    ///
    /// Usage: Place your DXF file at the project root and update the path
    #[test]
    fn test_entity_coverage_analysis() {
        // Try to find test DXF files
        let test_files = [
            "test_colors.dxf",
            "test_true_color.dxf",
            "test_view_fit.dxf",
            "hycad-app-cloud/test_simple_color.dxf",
            "hycad-app-cloud/test_chinese_text.dxf",
        ];

        let parser = DxfParser::new();

        for file_path in &test_files {
            let path = Path::new(file_path);
            if !path.exists() {
                continue;
            }

            println!("\n{}", "=".repeat(60));
            println!("Analyzing: {}", file_path);
            println!("{}", "=".repeat(60));

            match parser.parse_file(path) {
                Ok(geometry) => {
                    let counts = analyze_entity_distribution(&geometry.entities);
                    print_entity_summary(&counts);

                    // Analyze block references
                    let block_refs = analyze_block_references(&geometry.entities);
                    if !block_refs.is_empty() {
                        println!("\n=== Block References (INSERT) ===");
                        for (block_name, count) in &block_refs {
                            let block_def = geometry.blocks.get(block_name);
                            let entity_count = block_def.map(|b| b.entities.len()).unwrap_or(0);
                            println!(
                                "  {} x{} -> {} entities in definition",
                                block_name, count, entity_count
                            );
                        }

                        // Calculate potential missing entities from unexpanded blocks
                        let mut potential_missing = 0usize;
                        for (block_name, ref_count) in &block_refs {
                            if let Some(block_def) = geometry.blocks.get(block_name) {
                                potential_missing += block_def.entities.len() * ref_count;
                            }
                        }
                        if potential_missing > 0 {
                            println!(
                                "\n⚠️  POTENTIAL MISSING: {} entities from unexpanded blocks!",
                                potential_missing
                            );
                        }
                    }

                    // Summary of blocks
                    println!("\n=== Block Definitions ===");
                    println!("Total blocks: {}", geometry.blocks.len());
                    for (name, block) in &geometry.blocks {
                        if !name.starts_with('*') {
                            // Skip anonymous blocks
                            println!("  {}: {} entities", name, block.entities.len());
                        }
                    }
                }
                Err(e) => {
                    println!("Failed to parse {}: {}", file_path, e);
                }
            }
        }
    }

    /// Test: Verify INSERT entities are being parsed
    #[test]
    fn test_insert_entities_parsed() {
        let parser = DxfParser::new();

        // Create a simple DXF with INSERT
        let dxf_content = r#"0
SECTION
2
BLOCKS
0
BLOCK
8
0
2
TEST_BLOCK
70
0
10
0.0
20
0.0
30
0.0
0
LINE
8
0
10
0.0
20
0.0
11
100.0
21
100.0
0
ENDBLK
0
ENDSEC
0
SECTION
2
ENTITIES
0
INSERT
8
0
2
TEST_BLOCK
10
50.0
20
50.0
41
1.0
42
1.0
50
0.0
0
INSERT
8
0
2
TEST_BLOCK
10
200.0
20
200.0
41
2.0
42
2.0
50
45.0
0
ENDSEC
0
EOF
"#;

        match parser.parse_bytes(dxf_content.as_bytes()) {
            Ok(geometry) => {
                let counts = analyze_entity_distribution(&geometry.entities);

                println!("\n=== INSERT Test Results ===");
                print_entity_summary(&counts);

                let insert_count = counts.get("Insert").copied().unwrap_or(0);
                assert!(
                    insert_count >= 2,
                    "Expected at least 2 INSERT entities, got {}",
                    insert_count
                );

                // Check block definition exists
                assert!(
                    geometry.blocks.contains_key("TEST_BLOCK"),
                    "Block TEST_BLOCK should be defined"
                );

                let block = geometry.blocks.get("TEST_BLOCK").unwrap();
                assert_eq!(block.entities.len(), 1, "Block should have 1 entity");

                println!("\n✓ INSERT entities parsed correctly");
                println!("  - {} INSERT references found", insert_count);
                println!("  - Block TEST_BLOCK has {} entities", block.entities.len());
            }
            Err(e) => {
                panic!("Failed to parse test DXF: {}", e);
            }
        }
    }
}
