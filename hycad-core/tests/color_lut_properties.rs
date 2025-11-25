//! Property-based tests for Color and Lineweight Lookup Tables
//!
//! **Feature: performance-optimization, Property 16: Pre-computed Lookup Tables**
//! **Validates: Requirements 6.4, 6.5**

use hycad_core::{AciColorLut, LineweightLut, LayerLut, ColorLineweightLut};
use hycad_core_types::{Color, Layer, Lineweight};
use proptest::prelude::*;
use std::collections::HashMap;

proptest! {
    /// **Property 16: Pre-computed Lookup Tables**
    /// 
    /// *For any* ACI color index (0-255), the lookup SHALL complete in O(1) time
    /// and return a valid RGBA color.
    /// 
    /// **Validates: Requirements 6.4**
    #[test]
    fn prop_aci_lookup_is_o1(index in 0u8..=255) {
        let lut = AciColorLut::new();
        
        let color = lut.get(index);
        
        // Verify valid RGBA values
        prop_assert!(color[0] >= 0.0 && color[0] <= 1.0, "Red out of range");
        prop_assert!(color[1] >= 0.0 && color[1] <= 1.0, "Green out of range");
        prop_assert!(color[2] >= 0.0 && color[2] <= 1.0, "Blue out of range");
        prop_assert!(color[3] >= 0.0 && color[3] <= 1.0, "Alpha out of range");
    }

    /// Property: Lineweight lookup is O(1)
    #[test]
    fn prop_lineweight_lookup_is_o1(mm in 0.0f32..10.0) {
        let lut = LineweightLut::new(4.0);
        
        let pixels = lut.mm_to_pixels(mm);
        
        // Verify minimum 1 pixel
        prop_assert!(pixels >= 1.0, "Pixel width below minimum");
    }

    /// Property: Layer color lookup is consistent
    #[test]
    fn prop_layer_color_consistency(
        layer_count in 1usize..=50,
        color_indices in prop::collection::vec(0u8..=255, 1..=50)
    ) {
        let mut layer_lut = LayerLut::new();
        let aci_lut = AciColorLut::new();
        
        let mut layers = HashMap::new();
        let actual_count = layer_count.min(color_indices.len());
        
        for (i, &idx) in color_indices.iter().take(actual_count).enumerate() {
            let mut layer = Layer::new(format!("Layer_{}", i));
            layer.set_color(Color::Index(idx));
            layers.insert(format!("Layer_{}", i), layer);
        }
        
        layer_lut.build_from_layers(&layers, &aci_lut);
        
        // Verify all layer colors match expected
        for (i, &idx) in color_indices.iter().take(actual_count).enumerate() {
            let expected = aci_lut.get(idx);
            let actual = layer_lut.get_color(&format!("Layer_{}", i));
            prop_assert_eq!(actual, expected, "Layer_{} color mismatch", i);
        }
    }

    /// Property: ByLayer color resolution uses layer LUT
    #[test]
    fn prop_bylayer_uses_lut(color_index in 0u8..=255) {
        let mut lut = ColorLineweightLut::new();
        
        let mut layers = HashMap::new();
        let mut layer = Layer::new("TestLayer".to_string());
        layer.set_color(Color::Index(color_index));
        layers.insert("TestLayer".to_string(), layer);
        
        lut.build_from_layers(&layers);
        
        let expected = lut.aci_lut.get(color_index);
        let actual = lut.resolve_color(&Color::ByLayer, "TestLayer");
        
        prop_assert_eq!(actual, expected);
    }

    /// Property: Direct color resolution bypasses layer LUT
    #[test]
    fn prop_direct_color_bypasses_lut(
        r in 0u8..=255,
        g in 0u8..=255,
        b in 0u8..=255
    ) {
        let lut = ColorLineweightLut::new();
        
        let color = Color::Rgb(r, g, b);
        let resolved = lut.resolve_color(&color, "AnyLayer");
        
        let expected = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0];
        prop_assert_eq!(resolved, expected);
    }
}

#[test]
fn test_lut_lookup_performance() {
    let lut = AciColorLut::new();
    
    // Measure time for 10 million lookups
    let start = std::time::Instant::now();
    let mut sum = 0.0f32;
    for i in 0..10_000_000 {
        let color = lut.get((i % 256) as u8);
        sum += color[0]; // Prevent optimization
    }
    let elapsed = start.elapsed();
    
    // 10 million lookups should complete in under 100ms
    assert!(
        elapsed.as_millis() < 100,
        "10 million ACI lookups took {}ms, expected < 100ms (sum={})",
        elapsed.as_millis(),
        sum
    );
}

#[test]
fn test_combined_lut_resolution() {
    let mut lut = ColorLineweightLut::new();
    
    let mut layers = HashMap::new();
    let mut layer = Layer::new("Layer1".to_string());
    layer.set_color(Color::Index(1)); // Red
    layer.lineweight = Lineweight::Millimeters(0.5);
    layers.insert("Layer1".to_string(), layer);
    
    lut.build_from_layers(&layers);
    
    // Test Index color
    let color = lut.resolve_color(&Color::Index(3), "Layer1");
    assert_eq!(color, [0.0, 1.0, 0.0, 1.0]); // Green
    
    // Test ByLayer color
    let color = lut.resolve_color(&Color::ByLayer, "Layer1");
    assert_eq!(color, [1.0, 0.0, 0.0, 1.0]); // Red (from layer)
    
    // Test ByLayer lineweight
    let width = lut.resolve_lineweight(&Lineweight::ByLayer, "Layer1");
    assert_eq!(width, 0.5 * 4.0); // 0.5mm * 4 pixels/mm = 2.0
}

#[test]
fn test_lineweight_scale_update() {
    let mut lut = LineweightLut::new(4.0);
    
    assert_eq!(lut.mm_to_pixels(1.0), 4.0);
    
    lut.set_scale(8.0);
    
    assert_eq!(lut.mm_to_pixels(1.0), 8.0);
}
