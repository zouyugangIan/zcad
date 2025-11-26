//! Property-based tests for linetype resolution
//!
//! **Feature: autocad-compatibility-fixes**
//! **Property 2: Linetype Resolution Chain**
//! **Property 3: Linetype Pattern Scaling**
//! **Validates: Requirements 2.1, 2.2, 2.3, 2.4**

use proptest::prelude::*;
use hycad_core_types::{LinetypeDefinition, LinetypeElement, LinetypeTable, LinetypeRef};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]
    
    /// **Feature: autocad-compatibility-fixes, Property 2: Linetype Resolution Chain**
    ///
    /// *For any* linetype name lookup, the resolver SHALL return the correct linetype
    /// definition if it exists, or CONTINUOUS as fallback.
    ///
    /// **Validates: Requirements 2.1, 2.2, 2.4**
    #[test]
    fn prop_linetype_resolution_fallback(
        name in "[A-Z]{3,10}",
    ) {
        let table = LinetypeTable::with_standard_linetypes();
        
        // get_or_continuous should always return a valid linetype
        let linetype = table.get_or_continuous(&name);
        
        // If the name exists, should return that linetype
        if table.contains(&name) {
            prop_assert_eq!(linetype.name.to_uppercase(), name.to_uppercase());
        } else {
            // Otherwise should return CONTINUOUS
            prop_assert_eq!(linetype.name, "CONTINUOUS");
        }
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 2: Linetype Resolution Chain**
    ///
    /// *For any* standard linetype name, the table SHALL contain the definition.
    ///
    /// **Validates: Requirements 2.1**
    #[test]
    fn prop_standard_linetypes_exist(
        idx in 0usize..7,
    ) {
        let standard_names = ["CONTINUOUS", "DASHED", "DOTTED", "DASHDOT", "CENTER", "HIDDEN", "PHANTOM"];
        let name = standard_names[idx];
        
        let table = LinetypeTable::with_standard_linetypes();
        
        prop_assert!(table.contains(name), "Standard linetype {} should exist", name);
        
        let linetype = table.get(name).unwrap();
        prop_assert_eq!(linetype.name.to_uppercase(), name.to_uppercase());
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 3: Linetype Pattern Scaling**
    ///
    /// *For any* linetype definition and scale factor, the generated dash pattern
    /// lengths SHALL equal the definition lengths multiplied by the scale factor.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_pattern_scaling(
        scale in 0.1f64..10.0,
    ) {
        let dashed = LinetypeDefinition::dashed();
        
        let pattern_1x = dashed.generate_dash_pattern(1.0);
        let pattern_scaled = dashed.generate_dash_pattern(scale);
        
        // Scaled pattern should have same number of elements
        prop_assert_eq!(pattern_1x.len(), pattern_scaled.len());
        
        // Each element should be scaled
        for (i, (p1, ps)) in pattern_1x.iter().zip(pattern_scaled.iter()).enumerate() {
            let expected = *p1 * scale as f32;
            let diff = (*ps - expected).abs();
            prop_assert!(
                diff < 0.01,
                "Element {} should be scaled: expected {:.3}, got {:.3}",
                i, expected, ps
            );
        }
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 3: Linetype Pattern Scaling**
    ///
    /// *For any* linetype, the pattern length should be non-negative and consistent
    /// with having elements (non-zero for non-continuous linetypes).
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_pattern_length_consistency(
        idx in 0usize..7,
    ) {
        let standard_names = ["CONTINUOUS", "DASHED", "DOTTED", "DASHDOT", "CENTER", "HIDDEN", "PHANTOM"];
        let name = standard_names[idx];
        
        let table = LinetypeTable::with_standard_linetypes();
        let linetype = table.get(name).unwrap();
        
        // For CONTINUOUS, pattern length should be 0
        if linetype.is_continuous() {
            prop_assert_eq!(linetype.pattern_length, 0.0);
            prop_assert!(linetype.elements.is_empty());
            return Ok(());
        }
        
        // For non-continuous linetypes:
        // - Pattern length should be positive
        // - Should have at least one element
        prop_assert!(
            linetype.pattern_length > 0.0,
            "Non-continuous linetype {} should have positive pattern length",
            name
        );
        
        prop_assert!(
            !linetype.elements.is_empty(),
            "Non-continuous linetype {} should have elements",
            name
        );
    }
    
    /// **Feature: autocad-compatibility-fixes, Property 2: Linetype Resolution Chain**
    ///
    /// *For any* case variation of a linetype name, the lookup SHALL be case-insensitive.
    ///
    /// **Validates: Requirements 2.1**
    #[test]
    fn prop_case_insensitive_lookup(
        upper in prop::bool::ANY,
    ) {
        let table = LinetypeTable::with_standard_linetypes();
        
        let name = if upper { "DASHED" } else { "dashed" };
        
        prop_assert!(table.contains(name), "Lookup should be case-insensitive");
        
        let linetype = table.get(name).unwrap();
        prop_assert_eq!(linetype.name.to_uppercase(), "DASHED");
    }
}

// Unit tests for specific behaviors

#[test]
fn test_continuous_is_continuous() {
    let continuous = LinetypeDefinition::continuous();
    assert!(continuous.is_continuous());
    assert!(continuous.elements.is_empty());
    assert_eq!(continuous.pattern_length, 0.0);
}

#[test]
fn test_dashed_pattern_structure() {
    let dashed = LinetypeDefinition::dashed();
    assert!(!dashed.is_continuous());
    assert_eq!(dashed.elements.len(), 2);
    
    // First element should be a dash
    assert!(matches!(dashed.elements[0], LinetypeElement::Dash(_)));
    // Second element should be a gap
    assert!(matches!(dashed.elements[1], LinetypeElement::Gap(_)));
}

#[test]
fn test_linetype_ref_variants() {
    let by_layer = LinetypeRef::ByLayer;
    assert!(by_layer.is_by_layer());
    assert!(!by_layer.is_by_block());
    
    let by_block = LinetypeRef::ByBlock;
    assert!(!by_block.is_by_layer());
    assert!(by_block.is_by_block());
    
    let named = LinetypeRef::Named("DASHED".to_string());
    assert!(!named.is_by_layer());
    assert!(!named.is_by_block());
    assert_eq!(named.name(), Some("DASHED"));
}

#[test]
fn test_add_custom_linetype() {
    let mut table = LinetypeTable::new();
    
    let custom = LinetypeDefinition {
        name: "CUSTOM".to_string(),
        description: "Custom linetype".to_string(),
        pattern_length: 10.0,
        elements: vec![
            LinetypeElement::Dash(5.0),
            LinetypeElement::Gap(5.0),
        ],
    };
    
    table.add(custom);
    
    assert!(table.contains("CUSTOM"));
    assert!(table.contains("custom")); // Case insensitive
    
    let retrieved = table.get("CUSTOM").unwrap();
    assert_eq!(retrieved.pattern_length, 10.0);
}
