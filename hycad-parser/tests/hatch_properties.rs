//! Property-based tests for HATCH parsing
//!
//! **Feature: autocad-compatibility-fixes, Property 1: Hatch Parsing Completeness**
//! **Validates: Requirements 1.1, 1.2, 1.3**

use hycad_core_types::{Entity, HatchBoundaryPath, HatchPatternType, Point2D};
use hycad_parser::HatchParser;
use proptest::prelude::*;

fn points_approx_equal(left: &Point2D, right: &Point2D, epsilon: f64) -> bool {
    (left.x - right.x).abs() <= epsilon && (left.y - right.y).abs() <= epsilon
}

fn polyline_vertices_match_cyclic(parsed: &[Point2D], expected: &[Point2D], epsilon: f64) -> bool {
    if parsed.len() != expected.len() {
        return false;
    }
    if parsed.is_empty() {
        return true;
    }

    let len = parsed.len();
    for start in 0..len {
        let forward_match = (0..len).all(|index| {
            points_approx_equal(&parsed[(start + index) % len], &expected[index], epsilon)
        });
        if forward_match {
            return true;
        }

        let reverse_match = (0..len).all(|index| {
            let parsed_index = (start + len - index) % len;
            points_approx_equal(&parsed[parsed_index], &expected[index], epsilon)
        });
        if reverse_match {
            return true;
        }
    }

    false
}

/// Generate a valid DXF HATCH entity string for testing
fn generate_hatch_dxf(
    pattern_name: &str,
    solid_fill: bool,
    pattern_type: i32,
    pattern_angle: f64,
    pattern_scale: f64,
    vertices: &[Point2D],
    layer: &str,
) -> String {
    let solid_flag = if solid_fill { 1 } else { 0 };

    let mut dxf = format!(
        r#"0
HATCH
8
{layer}
2
{pattern_name}
70
{solid_flag}
71
0
91
1
92
7
72
0
73
1
93
{num_vertices}
"#,
        layer = layer,
        pattern_name = pattern_name,
        solid_flag = solid_flag,
        num_vertices = vertices.len()
    );

    // Add vertices
    for v in vertices {
        dxf.push_str(&format!("10\n{:.6}\n20\n{:.6}\n", v.x, v.y));
    }

    // Add pattern properties
    dxf.push_str(&format!(
        r#"97
0
75
0
76
{pattern_type}
52
{pattern_angle}
41
{pattern_scale}
"#,
        pattern_type = pattern_type,
        pattern_angle = pattern_angle.to_degrees(),
        pattern_scale = pattern_scale
    ));

    dxf
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: autocad-compatibility-fixes, Property 1: Hatch Parsing Completeness**
    ///
    /// *For any* valid HATCH entity in a DXF file, the parser SHALL extract all
    /// boundary paths with correct vertex coordinates and the pattern definition
    /// with correct type, angle, and scale.
    ///
    /// **Validates: Requirements 1.1, 1.2, 1.3**
    #[test]
    fn prop_hatch_parsing_completeness(
        // Generate random pattern name
        pattern_name in "[A-Z]{1,10}",
        // Solid fill flag
        solid_fill in any::<bool>(),
        // Pattern type (0=user, 1=predefined)
        pattern_type in 0i32..=1,
        // Pattern angle in degrees
        pattern_angle in 0.0f64..360.0,
        // Pattern scale
        pattern_scale in 0.1f64..10.0,
        // Generate 3-8 vertices for a polygon
        num_vertices in 3usize..=8,
        // Vertex coordinates
        x_coords in prop::collection::vec(-1000.0f64..1000.0, 3..=8),
        y_coords in prop::collection::vec(-1000.0f64..1000.0, 3..=8),
        // Layer name
        layer in "[A-Za-z0-9_]{1,10}",
    ) {
        // Create vertices from coordinates
        let vertices: Vec<Point2D> = x_coords.iter()
            .zip(y_coords.iter())
            .take(num_vertices)
            .map(|(&x, &y)| Point2D::new(x, y))
            .collect();

        if vertices.len() < 3 {
            return Ok(());
        }

        // Generate DXF content
        let dxf_content = generate_hatch_dxf(
            &pattern_name,
            solid_fill,
            pattern_type,
            pattern_angle.to_radians(),
            pattern_scale,
            &vertices,
            &layer,
        );

        // Parse the HATCH
        let hatches = HatchParser::parse_from_dxf_content(&dxf_content);

        // Verify we got exactly one hatch
        prop_assert_eq!(hatches.len(), 1, "Expected exactly one HATCH entity");

        // Verify the parsed hatch properties
        if let Entity::Hatch {
            pattern_name: parsed_name,
            solid_fill: parsed_solid,
            pattern_type: parsed_type,
            pattern_angle: parsed_angle,
            pattern_scale: parsed_scale,
            boundary_paths,
            layer: parsed_layer,
            ..
        } = &hatches[0] {
            // Verify pattern name
            prop_assert_eq!(parsed_name, &pattern_name, "Pattern name mismatch");

            // Verify solid fill flag
            prop_assert_eq!(*parsed_solid, solid_fill, "Solid fill flag mismatch");

            // Verify pattern type
            let expected_type = match pattern_type {
                0 => HatchPatternType::UserDefined,
                1 => HatchPatternType::Predefined,
                _ => HatchPatternType::Solid,
            };
            prop_assert_eq!(*parsed_type, expected_type, "Pattern type mismatch");

            // Verify pattern angle (with tolerance for floating point)
            let angle_diff = (parsed_angle - pattern_angle.to_radians()).abs();
            prop_assert!(angle_diff < 0.001, "Pattern angle mismatch: {} vs {}", parsed_angle, pattern_angle.to_radians());

            // Verify pattern scale (with tolerance)
            let scale_diff = (parsed_scale - pattern_scale).abs();
            prop_assert!(scale_diff < 0.001, "Pattern scale mismatch: {} vs {}", parsed_scale, pattern_scale);

            // Verify layer
            prop_assert_eq!(parsed_layer, &layer, "Layer mismatch");

            // Verify boundary paths
            prop_assert_eq!(boundary_paths.len(), 1, "Expected exactly one boundary path");

            // Verify vertices in boundary path
            if let HatchBoundaryPath::Polyline { vertices: parsed_vertices, .. } = &boundary_paths[0] {
                prop_assert_eq!(parsed_vertices.len(), vertices.len(), "Vertex count mismatch");
                prop_assert!(
                    polyline_vertices_match_cyclic(parsed_vertices, &vertices, 0.0001),
                    "Boundary vertices mismatch (allowing cyclic/reverse order). parsed={:?}, expected={:?}",
                    parsed_vertices,
                    vertices
                );
            } else {
                prop_assert!(false, "Expected Polyline boundary path");
            }
        } else {
            prop_assert!(false, "Expected Hatch entity");
        }
    }

    /// **Feature: autocad-compatibility-fixes, Property 1: Hatch Solid Fill Detection**
    ///
    /// *For any* HATCH with solid_fill=true, the parser SHALL correctly identify it as a solid fill.
    ///
    /// **Validates: Requirements 1.2**
    #[test]
    fn prop_hatch_solid_fill_detection(
        // Generate vertices for a simple rectangle
        x in -1000.0f64..1000.0,
        y in -1000.0f64..1000.0,
        width in 10.0f64..500.0,
        height in 10.0f64..500.0,
    ) {
        let vertices = vec![
            Point2D::new(x, y),
            Point2D::new(x + width, y),
            Point2D::new(x + width, y + height),
            Point2D::new(x, y + height),
        ];

        // Generate solid fill HATCH
        let dxf_content = generate_hatch_dxf(
            "SOLID",
            true,
            1,
            0.0,
            1.0,
            &vertices,
            "0",
        );

        let hatches = HatchParser::parse_from_dxf_content(&dxf_content);

        prop_assert_eq!(hatches.len(), 1);

        if let Entity::Hatch { solid_fill, pattern_name, .. } = &hatches[0] {
            prop_assert!(*solid_fill, "Expected solid fill to be true");
            prop_assert_eq!(pattern_name, "SOLID", "Expected pattern name to be SOLID");
        } else {
            prop_assert!(false, "Expected Hatch entity");
        }
    }

    /// **Feature: autocad-compatibility-fixes, Property 1: Hatch Pattern Detection**
    ///
    /// *For any* HATCH with solid_fill=false, the parser SHALL correctly identify it as a pattern hatch.
    ///
    /// **Validates: Requirements 1.3**
    #[test]
    fn prop_hatch_pattern_detection(
        pattern_name in "ANSI[0-9]{2}",
        pattern_angle in 0.0f64..360.0,
        pattern_scale in 0.5f64..5.0,
    ) {
        let vertices = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
            Point2D::new(100.0, 100.0),
            Point2D::new(0.0, 100.0),
        ];

        // Generate pattern HATCH
        let dxf_content = generate_hatch_dxf(
            &pattern_name,
            false,
            1, // Predefined pattern
            pattern_angle.to_radians(),
            pattern_scale,
            &vertices,
            "0",
        );

        let hatches = HatchParser::parse_from_dxf_content(&dxf_content);

        prop_assert_eq!(hatches.len(), 1);

        if let Entity::Hatch {
            solid_fill,
            pattern_name: parsed_name,
            pattern_type,
            pattern_angle: parsed_angle,
            pattern_scale: parsed_scale,
            ..
        } = &hatches[0] {
            prop_assert!(!*solid_fill, "Expected solid fill to be false for pattern hatch");
            prop_assert_eq!(parsed_name, &pattern_name, "Pattern name mismatch");
            prop_assert_eq!(*pattern_type, HatchPatternType::Predefined, "Expected predefined pattern type");

            // Verify angle and scale with tolerance
            let angle_diff = (parsed_angle - pattern_angle.to_radians()).abs();
            prop_assert!(angle_diff < 0.001, "Pattern angle mismatch");

            let scale_diff = (parsed_scale - pattern_scale).abs();
            prop_assert!(scale_diff < 0.001, "Pattern scale mismatch");
        } else {
            prop_assert!(false, "Expected Hatch entity");
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_empty_content_returns_no_hatches() {
        let hatches = HatchParser::parse_from_dxf_content("");
        assert!(hatches.is_empty());
    }

    #[test]
    fn test_content_without_hatch_returns_empty() {
        let dxf_content = r#"
0
SECTION
2
ENTITIES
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
ENDSEC
"#;
        let hatches = HatchParser::parse_from_dxf_content(dxf_content);
        assert!(hatches.is_empty());
    }

    #[test]
    fn test_simple_solid_hatch() {
        let vertices = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
            Point2D::new(100.0, 100.0),
            Point2D::new(0.0, 100.0),
        ];

        let dxf_content = generate_hatch_dxf("SOLID", true, 1, 0.0, 1.0, &vertices, "0");

        let hatches = HatchParser::parse_from_dxf_content(&dxf_content);
        assert_eq!(hatches.len(), 1);

        if let Entity::Hatch {
            solid_fill,
            pattern_name,
            boundary_paths,
            ..
        } = &hatches[0]
        {
            assert!(solid_fill);
            assert_eq!(pattern_name, "SOLID");
            assert_eq!(boundary_paths.len(), 1);

            if let HatchBoundaryPath::Polyline {
                vertices: parsed_vertices,
                ..
            } = &boundary_paths[0]
            {
                assert_eq!(parsed_vertices.len(), 4);
            } else {
                panic!("Expected Polyline boundary");
            }
        } else {
            panic!("Expected Hatch entity");
        }
    }
}
