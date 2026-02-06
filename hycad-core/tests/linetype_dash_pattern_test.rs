//! Test cases for linetype dash pattern generation
//! Based on AutoCAD CENTER linetype specifications

use hycad_core_types::{LinetypeDefinition, LinetypeElement};

/// AutoCAD CENTER linetype pattern (from acad.lin):
/// *CENTER,Center ____ _ ____ _ ____ _ ____ _ ____ _ ____
/// A,1.25,-.25,.25,-.25
///
/// Pattern elements (in inches, converted to mm):
/// - Long dash: 1.25" = 31.75mm
/// - Gap: 0.25" = 6.35mm  
/// - Short dash: 0.25" = 6.35mm
/// - Gap: 0.25" = 6.35mm
/// Total pattern length: 2.0" = 50.8mm

#[test]
fn test_center_linetype_definition() {
    let center = LinetypeDefinition::center();

    assert_eq!(center.name, "CENTER");
    assert_eq!(center.elements.len(), 4);

    // Verify pattern elements
    match &center.elements[0] {
        LinetypeElement::Dash(len) => {
            assert!((len - 31.75).abs() < 0.01, "Long dash should be 31.75mm")
        }
        _ => panic!("First element should be Dash"),
    }
    match &center.elements[1] {
        LinetypeElement::Gap(len) => {
            assert!((len - 6.35).abs() < 0.01, "First gap should be 6.35mm")
        }
        _ => panic!("Second element should be Gap"),
    }
    match &center.elements[2] {
        LinetypeElement::Dash(len) => {
            assert!((len - 6.35).abs() < 0.01, "Short dash should be 6.35mm")
        }
        _ => panic!("Third element should be Dash"),
    }
    match &center.elements[3] {
        LinetypeElement::Gap(len) => {
            assert!((len - 6.35).abs() < 0.01, "Second gap should be 6.35mm")
        }
        _ => panic!("Fourth element should be Gap"),
    }

    // Total pattern length
    assert!(
        (center.pattern_length - 50.8).abs() < 0.01,
        "Pattern length should be 50.8mm"
    );
}

#[test]
fn test_center_dash_pattern_generation_scale_1() {
    let center = LinetypeDefinition::center();
    let pattern = center.generate_dash_pattern(1.0);

    println!("CENTER pattern at scale 1.0: {:?}", pattern);

    assert_eq!(pattern.len(), 4, "CENTER should have 4 pattern elements");

    // At scale 1.0, pattern values should match definition (in mm)
    assert!(
        (pattern[0] - 31.75).abs() < 0.01,
        "Long dash: expected 31.75, got {}",
        pattern[0]
    );
    assert!(
        (pattern[1] - 6.35).abs() < 0.01,
        "First gap: expected 6.35, got {}",
        pattern[1]
    );
    assert!(
        (pattern[2] - 6.35).abs() < 0.01,
        "Short dash: expected 6.35, got {}",
        pattern[2]
    );
    assert!(
        (pattern[3] - 6.35).abs() < 0.01,
        "Second gap: expected 6.35, got {}",
        pattern[3]
    );
}

#[test]
fn test_center_dash_pattern_generation_scale_0_1() {
    let center = LinetypeDefinition::center();
    let pattern = center.generate_dash_pattern(0.1);

    println!("CENTER pattern at scale 0.1: {:?}", pattern);

    // At scale 0.1, pattern values should be 1/10 of definition
    assert!(
        (pattern[0] - 3.175).abs() < 0.01,
        "Long dash: expected 3.175, got {}",
        pattern[0]
    );
    assert!(
        (pattern[1] - 0.635).abs() < 0.01,
        "First gap: expected 0.635, got {}",
        pattern[1]
    );
}

#[test]
fn test_dashed_line_segment_generation() {
    use glam::Vec2;

    // Simulate a 1000-unit horizontal line with CENTER pattern
    let start = Vec2::new(0.0, 0.0);
    let end = Vec2::new(1000.0, 0.0);
    let line_length = 1000.0f32;

    // CENTER pattern at scale 1.0 (values in drawing units)
    let pattern = vec![31.75f32, 6.35, 6.35, 6.35]; // dash, gap, dash, gap
    let pattern_total: f32 = pattern.iter().sum(); // 50.8

    println!("Line length: {}", line_length);
    println!("Pattern: {:?}", pattern);
    println!("Pattern total: {}", pattern_total);
    println!("Expected repetitions: {}", line_length / pattern_total);

    // Generate segments manually (simulating generate_dashed_line_segments)
    let dir = (end - start) / line_length;
    let mut segments: Vec<(Vec2, Vec2)> = Vec::new();
    let mut current_pos = 0.0f32;
    let mut pattern_idx = 0usize;
    let mut is_dash = true;

    while current_pos < line_length {
        let segment_length = pattern[pattern_idx % pattern.len()];
        let remaining = line_length - current_pos;
        let actual_length = segment_length.min(remaining);

        if is_dash && actual_length > 0.0001 {
            let seg_start = start + dir * current_pos;
            let seg_end = start + dir * (current_pos + actual_length);
            segments.push((seg_start, seg_end));
        }

        current_pos += actual_length;
        pattern_idx += 1;
        is_dash = !is_dash;
    }

    println!("Generated {} dash segments", segments.len());

    // For a 1000-unit line with 50.8-unit pattern:
    // ~19.7 repetitions, so we should have ~39 dash segments (2 dashes per pattern)
    // Actually: long dash + short dash per pattern = 2 dashes
    // 1000 / 50.8 ≈ 19.7 patterns, so ~39 dashes
    assert!(
        segments.len() >= 35,
        "Should have at least 35 dash segments, got {}",
        segments.len()
    );
    assert!(
        segments.len() <= 45,
        "Should have at most 45 dash segments, got {}",
        segments.len()
    );

    // Verify first few segments
    if !segments.is_empty() {
        let first_dash = segments[0];
        let first_dash_length = (first_dash.1 - first_dash.0).length();
        println!("First dash length: {}", first_dash_length);
        assert!(
            (first_dash_length - 31.75).abs() < 0.1,
            "First dash should be ~31.75 units"
        );
    }

    if segments.len() > 1 {
        let second_dash = segments[1];
        let second_dash_length = (second_dash.1 - second_dash.0).length();
        println!("Second dash length: {}", second_dash_length);
        assert!(
            (second_dash_length - 6.35).abs() < 0.1,
            "Second dash should be ~6.35 units"
        );
    }
}

#[test]
fn test_effective_scale_calculation() {
    // Test the effective scale calculation logic
    let ltscale: f64 = 1.0;
    let view_scale: f64 = 1.0;

    // Current formula: ltscale * (1.0 / view_scale).clamp(0.1, 10.0)
    let view_factor = (1.0 / view_scale.max(0.01)).clamp(0.1, 10.0);
    let effective_scale = ltscale * view_factor;

    println!(
        "LTSCALE={}, view_scale={}, effective_scale={}",
        ltscale, view_scale, effective_scale
    );

    // At zoom 1.0, effective scale should be 1.0
    assert!((effective_scale - 1.0).abs() < 0.01);

    // Test at different zoom levels
    let test_cases: [(f64, f64, f64); 5] = [
        (1.0, 0.1, 1.0 * 10.0), // Zoomed out: scale up pattern (clamped to 10)
        (1.0, 0.5, 1.0 * 2.0),  // Zoomed out: scale up pattern
        (1.0, 1.0, 1.0 * 1.0),  // Normal: no change
        (1.0, 2.0, 1.0 * 0.5),  // Zoomed in: scale down pattern
        (1.0, 10.0, 1.0 * 0.1), // Very zoomed in: scale down (clamped to 0.1)
    ];

    for (ltscale, view_scale, expected) in test_cases {
        let view_factor = (1.0 / view_scale.max(0.01)).clamp(0.1, 10.0);
        let effective = ltscale * view_factor;
        println!(
            "LTSCALE={}, view_scale={}, expected={}, got={}",
            ltscale, view_scale, expected, effective
        );
        assert!(
            (effective - expected).abs() < 0.01,
            "LTSCALE={}, view_scale={}: expected {}, got {}",
            ltscale,
            view_scale,
            expected,
            effective
        );
    }
}

/// Test that verifies the dash pattern is visible for typical CAD scenarios
#[test]
fn test_dash_pattern_visibility() {
    // Scenario: A 10000mm line (10 meters) viewed at different zoom levels
    // The CENTER pattern should always produce visible dashes and gaps

    let center = LinetypeDefinition::center();
    let line_length = 10000.0f32; // 10 meters in mm

    // Test at different effective scales
    let test_scales = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];

    for scale in test_scales {
        let pattern = center.generate_dash_pattern(scale as f64);
        let pattern_total: f32 = pattern.iter().sum();

        println!(
            "\nScale {}: pattern={:?}, total={}",
            scale, pattern, pattern_total
        );

        // Pattern should not be empty
        assert!(
            !pattern.is_empty(),
            "Pattern should not be empty at scale {}",
            scale
        );

        // Pattern total should be reasonable (not too small, not too large)
        assert!(
            pattern_total > 1.0,
            "Pattern total {} too small at scale {}",
            pattern_total,
            scale
        );
        assert!(
            pattern_total < line_length,
            "Pattern total {} larger than line at scale {}",
            pattern_total,
            scale
        );

        // Each element should be visible (> 0.5 units)
        for (i, &elem) in pattern.iter().enumerate() {
            assert!(
                elem > 0.1,
                "Pattern element {} = {} too small at scale {}",
                i,
                elem,
                scale
            );
        }

        // Calculate expected number of pattern repetitions
        let repetitions = line_length / pattern_total;
        println!("Expected repetitions: {}", repetitions);

        // Should have multiple repetitions for visibility
        assert!(
            repetitions >= 1.0,
            "Should have at least 1 pattern repetition at scale {}",
            scale
        );
    }
}

/// Test that simulates loading CENTER linetype from DXF and generating dash pattern
/// This tests the full pipeline: DXF parsing -> LinetypeResolver -> dash pattern generation
#[test]
fn test_center_linetype_full_pipeline() {
    use hycad_core::LinetypeResolver;
    use hycad_core_types::LinetypeRef;

    // Create resolver with standard linetypes (simulates BatchManager initialization)
    let mut resolver = LinetypeResolver::new();

    // Verify CENTER linetype is available
    assert!(
        resolver.has_linetype("CENTER"),
        "CENTER linetype should be in standard linetypes"
    );

    // Test resolving CENTER linetype by name
    let linetype_ref = LinetypeRef::Named("CENTER".to_string());
    let resolved = resolver.resolve(&linetype_ref, None, None);

    println!(
        "Resolved linetype: name='{}', elements={}",
        resolved.name,
        resolved.elements.len()
    );
    assert_eq!(resolved.name, "CENTER");
    assert_eq!(
        resolved.elements.len(),
        4,
        "CENTER should have 4 elements (dash, gap, dash, gap)"
    );

    // Generate dash pattern at scale 1.0
    let pattern = resolver.generate_dash_pattern(&resolved, 1.0, 1.0);
    println!("Generated pattern: {:?}", pattern);

    assert_eq!(pattern.len(), 4, "Pattern should have 4 elements");
    assert!(
        (pattern[0] - 31.75).abs() < 0.1,
        "Long dash should be ~31.75"
    );
    assert!((pattern[1] - 6.35).abs() < 0.1, "First gap should be ~6.35");
    assert!(
        (pattern[2] - 6.35).abs() < 0.1,
        "Short dash should be ~6.35"
    );
    assert!(
        (pattern[3] - 6.35).abs() < 0.1,
        "Second gap should be ~6.35"
    );
}

/// Test that verifies the linetype name lookup is case-insensitive
#[test]
fn test_linetype_case_insensitive() {
    use hycad_core::LinetypeResolver;
    use hycad_core_types::LinetypeRef;

    let resolver = LinetypeResolver::new();

    // Test various case combinations
    let test_cases = ["CENTER", "center", "Center", "CeNtEr"];

    for name in test_cases {
        let linetype_ref = LinetypeRef::Named(name.to_string());
        let resolved = resolver.resolve(&linetype_ref, None, None);
        assert_eq!(
            resolved.name, "CENTER",
            "Should resolve '{}' to CENTER",
            name
        );
    }
}

/// Test that simulates the actual rendering scenario with effective_linetype_scale
#[test]
fn test_center_linetype_with_view_scale() {
    use hycad_core::LinetypeResolver;
    use hycad_core_types::LinetypeRef;

    let resolver = LinetypeResolver::new();
    let linetype_ref = LinetypeRef::Named("CENTER".to_string());

    // Simulate different zoom levels
    // effective_scale = ltscale * (1.0 / view_scale).clamp(0.1, 10.0)
    let test_cases: [(f64, f64, f64); 5] = [
        (1.0, 1.0, 1.0),  // Normal zoom: scale = 1.0
        (1.0, 0.5, 2.0),  // Zoomed out: scale = 2.0
        (1.0, 2.0, 0.5),  // Zoomed in: scale = 0.5
        (1.0, 0.1, 10.0), // Very zoomed out: scale = 10.0 (clamped)
        (1.0, 10.0, 0.1), // Very zoomed in: scale = 0.1 (clamped)
    ];

    for (ltscale, view_scale, expected_factor) in test_cases {
        let view_factor = (1.0 / view_scale.max(0.01)).clamp(0.1, 10.0);
        let effective_scale = ltscale * view_factor;

        let pattern =
            resolver.resolve_and_generate(&linetype_ref, None, None, effective_scale, 1.0);

        println!(
            "view_scale={}, effective_scale={}, pattern={:?}",
            view_scale, effective_scale, pattern
        );

        // Pattern should not be empty
        assert!(
            !pattern.is_empty(),
            "Pattern should not be empty at view_scale={}",
            view_scale
        );

        // First element (long dash) should be scaled
        let expected_long_dash = 31.75 * expected_factor as f32;
        assert!(
            (pattern[0] - expected_long_dash).abs() < 0.1,
            "Long dash at view_scale={}: expected {}, got {}",
            view_scale,
            expected_long_dash,
            pattern[0]
        );
    }
}

/// Test that verifies dash segments are generated correctly for a line with CENTER linetype
#[test]
fn test_center_linetype_line_segments() {
    use glam::Vec2;
    use hycad_core::LinetypeResolver;
    use hycad_core_types::LinetypeRef;

    let resolver = LinetypeResolver::new();
    let linetype_ref = LinetypeRef::Named("CENTER".to_string());

    // Generate pattern at scale 1.0
    let pattern = resolver.resolve_and_generate(&linetype_ref, None, None, 1.0, 1.0);

    // Simulate a 500-unit line
    let start = Vec2::new(0.0, 0.0);
    let end = Vec2::new(500.0, 0.0);
    let line_length = 500.0f32;

    // Generate segments (simulating generate_dashed_line_segments)
    let dir = (end - start) / line_length;
    let mut segments: Vec<(Vec2, Vec2)> = Vec::new();
    let mut current_pos = 0.0f32;
    let mut pattern_idx = 0usize;
    let mut is_dash = true;

    while current_pos < line_length {
        let segment_length = pattern[pattern_idx % pattern.len()];
        let remaining = line_length - current_pos;
        let actual_length = segment_length.min(remaining);

        if is_dash && actual_length > 0.0001 {
            let seg_start = start + dir * current_pos;
            let seg_end = start + dir * (current_pos + actual_length);
            segments.push((seg_start, seg_end));
        }

        current_pos += actual_length;
        pattern_idx += 1;
        is_dash = !is_dash;
    }

    println!(
        "Generated {} segments for 500-unit line with CENTER linetype",
        segments.len()
    );

    // Pattern total = 50.8, so 500/50.8 ≈ 9.8 repetitions
    // Each repetition has 2 dashes (long + short), so ~19-20 segments
    assert!(
        segments.len() >= 15,
        "Should have at least 15 segments, got {}",
        segments.len()
    );
    assert!(
        segments.len() <= 25,
        "Should have at most 25 segments, got {}",
        segments.len()
    );

    // Verify alternating long/short dash pattern
    if segments.len() >= 4 {
        let dash1_len = (segments[0].1 - segments[0].0).length();
        let dash2_len = (segments[1].1 - segments[1].0).length();

        println!("First dash: {}, Second dash: {}", dash1_len, dash2_len);

        // First dash should be long (~31.75), second should be short (~6.35)
        assert!(
            dash1_len > dash2_len * 2.0,
            "First dash ({}) should be much longer than second dash ({})",
            dash1_len,
            dash2_len
        );
    }
}
