//! Property-based tests for LayerIndex
//!
//! **Feature: performance-optimization, Property 4: Layer Index O(1) Lookup**
//! **Feature: performance-optimization, Property 6: Single Layer Visibility Toggle Performance**
//! **Validates: Requirements 2.1, 3.1**

use hycad_core_types::{Layer, LayerIndex};
use proptest::prelude::*;
use std::collections::HashMap;
use std::time::Instant;

/// Generate a random layer name
fn layer_name_strategy() -> impl Strategy<Value = String> {
    "[a-zA-Z][a-zA-Z0-9_]{0,20}".prop_map(|s| s)
}

// Test to use layer_name_strategy and avoid dead_code warning
#[test]
fn test_layer_name_strategy_generates_valid_names() {
    use proptest::test_runner::TestRunner;
    use proptest::strategy::ValueTree;
    let mut runner = TestRunner::default();
    let strategy = layer_name_strategy();
    for _ in 0..5 {
        let name = strategy.new_tree(&mut runner).unwrap().current();
        assert!(!name.is_empty());
        assert!(name.chars().next().unwrap().is_alphabetic());
    }
}

/// Generate a random number of layers (1-100)
fn layer_count_strategy() -> impl Strategy<Value = usize> {
    1usize..=100
}

proptest! {
    /// **Feature: performance-optimization, Property 4: Layer Index O(1) Lookup**
    /// 
    /// *For any* geometry with N layers, layer lookup by name SHALL complete 
    /// in constant time regardless of N.
    /// 
    /// **Validates: Requirements 2.1, 2.4**
    #[test]
    fn prop_layer_lookup_is_o1(layer_count in layer_count_strategy()) {
        let mut index = LayerIndex::new();
        let mut layer_names = Vec::new();
        
        // Add layers
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let layer = Layer::new(name.clone());
            index.add_layer(name.clone(), &layer);
            layer_names.push(name);
        }
        
        // Measure lookup time for first layer
        let first_name = &layer_names[0];
        let start = Instant::now();
        for _ in 0..1000 {
            let _ = index.get_index(first_name);
        }
        let first_lookup_time = start.elapsed();
        
        // Measure lookup time for last layer
        let last_name = &layer_names[layer_count - 1];
        let start = Instant::now();
        for _ in 0..1000 {
            let _ = index.get_index(last_name);
        }
        let last_lookup_time = start.elapsed();
        
        // O(1) means lookup time should be similar regardless of position
        // Allow 5x variance for noise
        let ratio = if first_lookup_time > last_lookup_time {
            first_lookup_time.as_nanos() as f64 / last_lookup_time.as_nanos().max(1) as f64
        } else {
            last_lookup_time.as_nanos() as f64 / first_lookup_time.as_nanos().max(1) as f64
        };
        
        prop_assert!(ratio < 5.0, "Lookup time ratio {} exceeds O(1) threshold", ratio);
    }

    /// **Feature: performance-optimization, Property 6: Single Layer Visibility Toggle Performance**
    /// 
    /// *For any* geometry with up to 100,000 entities, toggling a single layer's 
    /// visibility SHALL complete within 16 milliseconds (one frame at 60fps).
    /// 
    /// Note: This test focuses on the LayerIndex toggle operation itself,
    /// not the full rendering pipeline.
    /// 
    /// **Validates: Requirements 3.1**
    #[test]
    fn prop_visibility_toggle_is_fast(layer_count in 1usize..=64) {
        let mut index = LayerIndex::new();
        
        // Add layers
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let layer = Layer::new(name.clone());
            index.add_layer(name.clone(), &layer);
        }
        
        // Measure toggle time
        let start = Instant::now();
        for i in 0..layer_count {
            index.toggle_visibility(i as u16);
        }
        let toggle_time = start.elapsed();
        
        // Each toggle should be sub-microsecond, total should be well under 1ms
        // for up to 64 layers
        prop_assert!(
            toggle_time.as_micros() < 1000,
            "Toggle time {}us exceeds 1ms threshold for {} layers",
            toggle_time.as_micros(),
            layer_count
        );
    }

    /// Property: Visibility toggle is idempotent (toggle twice = original state)
    #[test]
    fn prop_toggle_twice_restores_state(layer_count in 1usize..=64) {
        let mut index = LayerIndex::new();
        
        // Add layers with random initial visibility
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let mut layer = Layer::new(name.clone());
            layer.visible = i % 2 == 0; // Alternate visibility
            index.add_layer(name.clone(), &layer);
        }
        
        // Record initial state
        let initial_mask = index.visibility_mask();
        
        // Toggle all twice
        for i in 0..layer_count {
            index.toggle_visibility(i as u16);
        }
        for i in 0..layer_count {
            index.toggle_visibility(i as u16);
        }
        
        // State should be restored
        prop_assert_eq!(
            index.visibility_mask(),
            initial_mask,
            "Visibility mask not restored after double toggle"
        );
    }

    /// Property: show_all makes all layers visible
    #[test]
    fn prop_show_all_makes_all_visible(layer_count in 1usize..=64) {
        let mut index = LayerIndex::new();
        
        // Add layers with some hidden
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let mut layer = Layer::new(name.clone());
            layer.visible = i % 3 == 0; // Only every 3rd visible
            index.add_layer(name.clone(), &layer);
        }
        
        // Show all
        index.show_all();
        
        // All should be visible
        for i in 0..layer_count {
            prop_assert!(
                index.is_visible(i as u16),
                "Layer {} not visible after show_all",
                i
            );
        }
    }

    /// Property: hide_all makes all layers hidden
    #[test]
    fn prop_hide_all_makes_all_hidden(layer_count in 1usize..=64) {
        let mut index = LayerIndex::new();
        
        // Add layers (all visible by default)
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let layer = Layer::new(name.clone());
            index.add_layer(name.clone(), &layer);
        }
        
        // Hide all
        index.hide_all();
        
        // All should be hidden
        for i in 0..layer_count {
            prop_assert!(
                !index.is_visible(i as u16),
                "Layer {} still visible after hide_all",
                i
            );
        }
    }

    /// Property: Visibility mask correctly reflects individual layer states
    #[test]
    fn prop_visibility_mask_reflects_state(
        visible_pattern in prop::collection::vec(any::<bool>(), 1..=64)
    ) {
        let mut index = LayerIndex::new();
        
        // Add layers with specified visibility
        for (i, &visible) in visible_pattern.iter().enumerate() {
            let name = format!("Layer_{}", i);
            let mut layer = Layer::new(name.clone());
            layer.visible = visible;
            index.add_layer(name.clone(), &layer);
        }
        
        // Check mask matches individual states
        for (i, &expected_visible) in visible_pattern.iter().enumerate() {
            let mask_bit = (index.visibility_mask() & (1u64 << i)) != 0;
            prop_assert_eq!(
                mask_bit,
                expected_visible,
                "Mask bit {} doesn't match expected visibility {}",
                i,
                expected_visible
            );
        }
    }

    /// Property: Layer lookup by name returns correct index
    #[test]
    fn prop_name_lookup_returns_correct_index(layer_count in 1usize..=100) {
        let mut index = LayerIndex::new();
        let mut expected_indices: HashMap<String, u16> = HashMap::new();
        
        // Add layers
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let layer = Layer::new(name.clone());
            index.add_layer(name.clone(), &layer);
            expected_indices.insert(name, i as u16);
        }
        
        // Verify all lookups
        for (name, expected_idx) in &expected_indices {
            let actual_idx = index.get_index(name);
            prop_assert_eq!(
                actual_idx,
                Some(*expected_idx),
                "Lookup for '{}' returned {:?}, expected {}",
                name,
                actual_idx,
                expected_idx
            );
        }
    }

    /// Property: Non-existent layer lookup returns None
    #[test]
    fn prop_nonexistent_lookup_returns_none(layer_count in 1usize..=50) {
        let mut index = LayerIndex::new();
        
        // Add layers
        for i in 0..layer_count {
            let name = format!("Layer_{}", i);
            let layer = Layer::new(name.clone());
            index.add_layer(name.clone(), &layer);
        }
        
        // Lookup non-existent layer
        let result = index.get_index("NonExistentLayer");
        prop_assert_eq!(result, None, "Non-existent layer lookup should return None");
    }
}

#[test]
fn test_layer_index_sync_with_hashmap() {
    let mut layers: HashMap<String, Layer> = HashMap::new();
    layers.insert("Layer1".to_string(), Layer::new("Layer1".to_string()));
    layers.insert("Layer2".to_string(), Layer::new("Layer2".to_string()));
    
    let mut index = LayerIndex::from_layers(&layers);
    
    // Toggle visibility in index
    index.toggle_visibility_by_name("Layer1");
    
    // Sync back to layers
    index.sync_to_layers(&mut layers);
    
    // Verify sync
    assert!(!layers.get("Layer1").unwrap().visible);
    assert!(layers.get("Layer2").unwrap().visible);
}

#[test]
fn test_extended_visibility_beyond_64_layers() {
    let mut index = LayerIndex::new();
    
    // Add 100 layers
    for i in 0..100 {
        let name = format!("Layer_{}", i);
        let layer = Layer::new(name.clone());
        index.add_layer(name, &layer);
    }
    
    // All should be visible initially
    for i in 0..100 {
        assert!(index.is_visible(i), "Layer {} should be visible", i);
    }
    
    // Toggle layer 70 (beyond bitmask)
    index.toggle_visibility(70);
    assert!(!index.is_visible(70), "Layer 70 should be hidden after toggle");
    
    // Other layers should still be visible
    assert!(index.is_visible(69), "Layer 69 should still be visible");
    assert!(index.is_visible(71), "Layer 71 should still be visible");
}
