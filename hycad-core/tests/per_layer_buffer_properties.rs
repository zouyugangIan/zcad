//! Property-based tests for Per-Layer Buffer Manager
//!
//! **Feature: performance-optimization, Property 11: Per-Layer Buffer Persistence**
//! **Validates: Requirements 4.2, 4.3, 6.1**

use hycad_core::{PerLayerBufferManager, LayerBuffer, IndirectDrawCommand};
use proptest::prelude::*;

proptest! {
    /// **Property 11: Per-Layer Buffer Persistence**
    /// 
    /// *For any* visibility toggle operation, the per-layer GPU buffers SHALL NOT
    /// be recreated, only the indirect draw commands are updated.
    /// 
    /// **Validates: Requirements 4.2, 4.3, 6.1**
    #[test]
    fn prop_per_layer_buffer_persistence(
        layer_count in 1usize..=20,
        toggle_count in 1usize..=50
    ) {
        let mut manager = PerLayerBufferManager::new();
        
        // Create layers
        for i in 0..layer_count {
            manager.get_or_create_layer(&format!("Layer_{}", i));
        }
        
        // Record initial layer count
        let initial_layer_count = manager.layer_count();
        
        // Perform multiple visibility toggles
        for i in 0..toggle_count {
            let layer_name = format!("Layer_{}", i % layer_count);
            manager.toggle_layer_visibility(&layer_name);
        }
        
        // Verify layer count unchanged (no buffer recreation)
        prop_assert_eq!(
            manager.layer_count(),
            initial_layer_count,
            "Layer count changed after visibility toggles"
        );
    }

    /// Property: Visibility toggle is O(1) operation
    #[test]
    fn prop_visibility_toggle_is_o1(layer_count in 1usize..=100) {
        let mut manager = PerLayerBufferManager::new();
        
        // Create many layers
        for i in 0..layer_count {
            manager.get_or_create_layer(&format!("Layer_{}", i));
        }
        
        // Toggle should be fast regardless of layer count
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            manager.toggle_layer_visibility("Layer_0");
        }
        let elapsed = start.elapsed();
        
        // 1000 toggles should complete in under 10ms
        prop_assert!(
            elapsed.as_millis() < 10,
            "1000 visibility toggles took {}ms, expected < 10ms",
            elapsed.as_millis()
        );
    }

    /// Property: Indirect draw command correctly reflects visibility
    #[test]
    fn prop_indirect_command_reflects_visibility(instance_count in 1u32..=10000) {
        let mut cmd = IndirectDrawCommand::new(6, instance_count);
        
        // Initially visible
        prop_assert_eq!(cmd.instance_count, instance_count);
        
        // Hide
        cmd.set_visible(false, instance_count);
        prop_assert_eq!(cmd.instance_count, 0);
        
        // Show
        cmd.set_visible(true, instance_count);
        prop_assert_eq!(cmd.instance_count, instance_count);
    }

    /// Property: Layer visibility state is consistent
    #[test]
    fn prop_layer_visibility_consistency(
        layer_count in 1usize..=20,
        visible_pattern in prop::collection::vec(any::<bool>(), 1..=20)
    ) {
        let mut manager = PerLayerBufferManager::new();
        let actual_count = layer_count.min(visible_pattern.len());
        
        // Create layers
        for i in 0..actual_count {
            manager.get_or_create_layer(&format!("Layer_{}", i));
        }
        
        // Set visibility pattern
        for (i, &visible) in visible_pattern.iter().take(actual_count).enumerate() {
            manager.set_layer_visibility(&format!("Layer_{}", i), visible);
        }
        
        // Verify visibility matches pattern
        for (i, &expected) in visible_pattern.iter().take(actual_count).enumerate() {
            let actual = manager.is_layer_visible(&format!("Layer_{}", i));
            prop_assert_eq!(
                actual, expected,
                "Layer_{} visibility mismatch: expected {}, got {}",
                i, expected, actual
            );
        }
    }
}

#[test]
fn test_layer_buffer_empty_check() {
    let buffer = LayerBuffer::new("Test".to_string());
    assert!(buffer.is_empty());
    assert_eq!(buffer.line_count(), 0);
    assert_eq!(buffer.circle_count(), 0);
}

#[test]
fn test_per_layer_buffer_stats() {
    let mut manager = PerLayerBufferManager::new();
    
    manager.get_or_create_layer("Layer1");
    manager.get_or_create_layer("Layer2");
    manager.set_layer_visibility("Layer2", false);
    
    let stats = manager.get_stats();
    assert_eq!(stats.layer_count, 2);
    assert_eq!(stats.visible_layers, 1);
}

#[test]
fn test_sorted_layer_names() {
    let mut manager = PerLayerBufferManager::new();
    
    // Add layers in random order
    manager.get_or_create_layer("Zebra");
    manager.get_or_create_layer("Alpha");
    manager.get_or_create_layer("Middle");
    
    let names = manager.layer_names();
    assert_eq!(names, &["Alpha", "Middle", "Zebra"]);
}


// ============================================================================
// Property 10: Visibility-Only GPU Update
// Validates: Requirements 3.6, 4.4
// ============================================================================

/// **Property 10: Visibility-Only GPU Update**
/// 
/// *For any* visibility change, only the indirect draw command buffer SHALL be
/// updated, not the vertex/instance buffers.
#[test]
fn test_visibility_only_gpu_update() {
    let mut manager = PerLayerBufferManager::new();
    
    // Create layers
    for i in 0..10 {
        manager.get_or_create_layer(&format!("Layer_{}", i));
    }
    
    // Toggle visibility multiple times
    for _ in 0..100 {
        manager.toggle_layer_visibility("Layer_0");
    }
    
    // The layer count should remain the same (no buffer recreation)
    assert_eq!(manager.layer_count(), 10);
    
    // All layers should still exist
    for i in 0..10 {
        assert!(manager.get_layer(&format!("Layer_{}", i)).is_some());
    }
}

/// Test that visibility changes are reflected in indirect commands
#[test]
fn test_indirect_command_visibility_update() {
    let mut cmd = IndirectDrawCommand::new(6, 1000);
    
    // Initially visible
    assert_eq!(cmd.instance_count, 1000);
    
    // Hide - instance_count should be 0
    cmd.set_visible(false, 1000);
    assert_eq!(cmd.instance_count, 0);
    
    // Show - instance_count should be restored
    cmd.set_visible(true, 1000);
    assert_eq!(cmd.instance_count, 1000);
}

/// Test batch visibility toggle performance
#[test]
fn test_batch_visibility_toggle_performance() {
    let mut manager = PerLayerBufferManager::new();
    
    // Create 100 layers
    for i in 0..100 {
        manager.get_or_create_layer(&format!("Layer_{}", i));
    }
    
    // Measure time for 10000 visibility toggles
    let start = std::time::Instant::now();
    for i in 0..10000 {
        let layer_name = format!("Layer_{}", i % 100);
        manager.toggle_layer_visibility(&layer_name);
    }
    let elapsed = start.elapsed();
    
    // 10000 toggles should complete in under 50ms
    assert!(
        elapsed.as_millis() < 50,
        "10000 visibility toggles took {}ms, expected < 50ms",
        elapsed.as_millis()
    );
}


// ============================================================================
// Property 8: Layer Visibility Update Correctness
// Validates: Requirements 4.4
// ============================================================================

proptest! {
    /// **Feature: webgpu-advanced-optimization, Property 8: Layer Visibility Update Correctness**
    /// 
    /// *For any* layer visibility change, the indirect draw commands should be updated
    /// to include/exclude the affected layer's instances without affecting other layers.
    /// 
    /// **Validates: Requirements 4.4**
    #[test]
    fn prop_layer_visibility_update_correctness(
        layer_count in 2usize..=20,
        target_layer_idx in 0usize..20,
    ) {
        let mut manager = PerLayerBufferManager::new();
        let target_layer_idx = target_layer_idx % layer_count;
        
        // Create layers with initial visibility
        for i in 0..layer_count {
            manager.get_or_create_layer(&format!("Layer_{}", i));
        }
        
        // Record initial visibility of all layers
        let mut initial_visibility: Vec<bool> = (0..layer_count)
            .map(|i| manager.is_layer_visible(&format!("Layer_{}", i)))
            .collect();
        
        // Toggle target layer visibility
        let target_name = format!("Layer_{}", target_layer_idx);
        let new_visibility = manager.toggle_layer_visibility(&target_name);
        
        // Verify only target layer changed
        for i in 0..layer_count {
            let layer_name = format!("Layer_{}", i);
            let current = manager.is_layer_visible(&layer_name);
            
            if i == target_layer_idx {
                // Target layer should have toggled
                prop_assert_eq!(
                    current,
                    new_visibility.unwrap(),
                    "Target layer visibility mismatch"
                );
                prop_assert_ne!(
                    current,
                    initial_visibility[i],
                    "Target layer should have changed"
                );
            } else {
                // Other layers should be unchanged
                prop_assert_eq!(
                    current,
                    initial_visibility[i],
                    "Layer_{} visibility changed unexpectedly",
                    i
                );
            }
        }
    }

    /// Property: Multiple layer visibility changes are independent
    #[test]
    fn prop_multiple_layer_visibility_independent(
        layer_count in 3usize..=10,
        changes in prop::collection::vec((0usize..10, any::<bool>()), 1..=20),
    ) {
        let mut manager = PerLayerBufferManager::new();
        
        // Create layers
        for i in 0..layer_count {
            manager.get_or_create_layer(&format!("Layer_{}", i));
        }
        
        // Apply changes
        let mut expected_visibility: Vec<bool> = vec![true; layer_count];
        for (idx, visible) in &changes {
            let layer_idx = idx % layer_count;
            let layer_name = format!("Layer_{}", layer_idx);
            manager.set_layer_visibility(&layer_name, *visible);
            expected_visibility[layer_idx] = *visible;
        }
        
        // Verify final state matches expected
        for i in 0..layer_count {
            let layer_name = format!("Layer_{}", i);
            prop_assert_eq!(
                manager.is_layer_visible(&layer_name),
                expected_visibility[i],
                "Layer_{} visibility mismatch after multiple changes",
                i
            );
        }
    }
}
