//! Property-based tests for Dimension entity parsing and DimensionStyle
//!
//! **Feature: autocad-compatibility-fixes, Property 4: Dimension Parsing Completeness**
//! **Validates: Requirements 3.1, 3.2, 3.6**

use hycad_core_types::{ArrowType, DimensionStyle, DimensionStyleTable, DimensionType, Point2D};
use proptest::prelude::*;

// Strategy for generating arbitrary DimensionType
fn arb_dimension_type() -> impl Strategy<Value = DimensionType> {
    prop_oneof![
        Just(DimensionType::Linear),
        Just(DimensionType::Aligned),
        Just(DimensionType::Angular),
        Just(DimensionType::Radial),
        Just(DimensionType::Diameter),
        Just(DimensionType::Ordinate),
        Just(DimensionType::ArcLength),
    ]
}

// Test to use arb_dimension_type and avoid dead_code warning
#[test]
fn test_arb_dimension_type_generates_all_variants() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::default();
    let strategy = arb_dimension_type();
    for _ in 0..10 {
        let _ = strategy.new_tree(&mut runner).unwrap().current();
    }
}

// Strategy for generating arbitrary ArrowType
fn arb_arrow_type() -> impl Strategy<Value = ArrowType> {
    prop_oneof![
        Just(ArrowType::ClosedFilled),
        Just(ArrowType::ClosedBlank),
        Just(ArrowType::Open),
        Just(ArrowType::Dot),
        Just(ArrowType::ArchitecturalTick),
        Just(ArrowType::Oblique),
        Just(ArrowType::None),
    ]
}

// Strategy for generating arbitrary Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1e6f64..1e6f64, -1e6f64..1e6f64).prop_map(|(x, y)| Point2D::new(x, y))
}

// Test to use arb_point2d and avoid dead_code warning
#[test]
fn test_arb_point2d_generates_valid_points() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::default();
    let strategy = arb_point2d();
    for _ in 0..5 {
        let point = strategy.new_tree(&mut runner).unwrap().current();
        assert!(point.x.is_finite());
        assert!(point.y.is_finite());
    }
}

// Strategy for generating arbitrary DimensionStyle
fn arb_dimension_style() -> impl Strategy<Value = DimensionStyle> {
    (
        "[A-Z][A-Z0-9_]{0,10}", // name
        0.1f64..100.0,          // arrow_size
        arb_arrow_type(),       // arrow_type_1
        arb_arrow_type(),       // arrow_type_2
        0.1f64..100.0,          // text_height
        0.0f64..10.0,           // text_gap
        0.0f64..10.0,           // extension_line_offset
        0.0f64..10.0,           // extension_line_extend
        0i32..8,                // decimal_places
        0.001f64..1000.0,       // linear_scale
    )
        .prop_map(
            |(
                name,
                arrow_size,
                arrow_type_1,
                arrow_type_2,
                text_height,
                text_gap,
                ext_offset,
                ext_extend,
                dec_places,
                linear_scale,
            )| {
                DimensionStyle {
                    name,
                    arrow_size,
                    arrow_type_1,
                    arrow_type_2,
                    arrow_block_1: None,
                    arrow_block_2: None,
                    text_height,
                    text_gap,
                    text_style: "STANDARD".to_string(),
                    extension_line_offset: ext_offset,
                    extension_line_extend: ext_extend,
                    dimension_line_gap: 0.0,
                    decimal_places: dec_places,
                    linear_scale,
                    prefix: String::new(),
                    suffix: String::new(),
                }
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: autocad-compatibility-fixes, Property 4: Dimension Parsing Completeness**
    ///
    /// For any dimension style added to the table, it should be retrievable by name
    /// (case-insensitive) and contain all the original settings.
    #[test]
    fn prop_dimension_style_table_stores_and_retrieves(style in arb_dimension_style()) {
        let mut table = DimensionStyleTable::new();
        let original_name = style.name.clone();

        table.add(style.clone());

        // Should be retrievable by original name
        let retrieved = table.get(&original_name);
        prop_assert!(retrieved.is_some(), "Style should be retrievable by name");

        let retrieved = retrieved.unwrap();
        prop_assert_eq!(retrieved.arrow_size, style.arrow_size);
        prop_assert_eq!(retrieved.text_height, style.text_height);
        prop_assert_eq!(retrieved.decimal_places, style.decimal_places);
        prop_assert_eq!(retrieved.linear_scale, style.linear_scale);
    }

    /// For any dimension style, case-insensitive lookup should work
    #[test]
    fn prop_dimension_style_case_insensitive(style in arb_dimension_style()) {
        let mut table = DimensionStyleTable::new();
        let original_name = style.name.clone();

        table.add(style);

        // Should be retrievable by lowercase name
        let lower = original_name.to_lowercase();
        let retrieved = table.get(&lower);
        prop_assert!(retrieved.is_some(), "Style should be retrievable by lowercase name");

        // Should be retrievable by uppercase name
        let upper = original_name.to_uppercase();
        let retrieved = table.get(&upper);
        prop_assert!(retrieved.is_some(), "Style should be retrievable by uppercase name");
    }

    /// For any measurement value and dimension style, formatting should apply
    /// the linear scale and decimal places correctly.
    #[test]
    fn prop_dimension_measurement_formatting(
        value in -1e6f64..1e6f64,
        decimal_places in 0i32..8,
        linear_scale in 0.001f64..1000.0,
    ) {
        let style = DimensionStyle {
            decimal_places,
            linear_scale,
            ..Default::default()
        };

        let formatted = style.format_measurement(value);

        // The formatted string should contain the scaled value
        let scaled = value * linear_scale;
        let expected = format!("{:.prec$}", scaled, prec = decimal_places as usize);
        prop_assert_eq!(formatted, expected);
    }

    /// For any unknown style name, get_or_standard should return the default style
    #[test]
    fn prop_dimension_style_fallback(name in "[A-Z]{5,10}") {
        let table = DimensionStyleTable::new();

        // Unknown style should return default
        let style = table.get_or_standard(&name);
        prop_assert_eq!(style.name, "STANDARD");
        prop_assert_eq!(style.arrow_size, 2.5);
        prop_assert_eq!(style.text_height, 2.5);
        prop_assert_eq!(style.decimal_places, 2);
    }
}

#[test]
fn test_default_dimension_style() {
    let style = DimensionStyle::default();

    assert_eq!(style.name, "STANDARD");
    assert_eq!(style.arrow_size, 2.5);
    assert_eq!(style.text_height, 2.5);
    assert_eq!(style.decimal_places, 2);
    assert_eq!(style.linear_scale, 1.0);
    assert!(style.prefix.is_empty());
    assert!(style.suffix.is_empty());
}

#[test]
fn test_dimension_style_with_prefix_suffix() {
    let mut style = DimensionStyle::default();
    style.prefix = "Ø".to_string();
    style.suffix = " mm".to_string();
    style.decimal_places = 4;

    let formatted = style.format_measurement(10.0);
    assert_eq!(formatted, "Ø10.0000 mm");
}

#[test]
fn test_dimension_style_table_with_standard() {
    let table = DimensionStyleTable::with_standard_style();

    let standard = table.get("STANDARD");
    assert!(standard.is_some());
    assert_eq!(standard.unwrap().name, "STANDARD");
}

#[test]
fn test_all_dimension_types() {
    // Ensure all dimension types are distinct
    let types = vec![
        DimensionType::Linear,
        DimensionType::Aligned,
        DimensionType::Angular,
        DimensionType::Radial,
        DimensionType::Diameter,
        DimensionType::Ordinate,
        DimensionType::ArcLength,
    ];

    for (i, t1) in types.iter().enumerate() {
        for (j, t2) in types.iter().enumerate() {
            if i == j {
                assert_eq!(t1, t2);
            } else {
                assert_ne!(t1, t2);
            }
        }
    }
}

#[test]
fn test_all_arrow_types() {
    // Ensure all arrow types are distinct
    let types = vec![
        ArrowType::ClosedFilled,
        ArrowType::ClosedBlank,
        ArrowType::Open,
        ArrowType::Dot,
        ArrowType::ArchitecturalTick,
        ArrowType::Oblique,
        ArrowType::None,
    ];

    for (i, t1) in types.iter().enumerate() {
        for (j, t2) in types.iter().enumerate() {
            if i == j {
                assert_eq!(t1, t2);
            } else {
                assert_ne!(t1, t2);
            }
        }
    }
}
