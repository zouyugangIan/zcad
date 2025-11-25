//! Property-based tests for zero-copy visibility toggle
//!
//! **Feature: performance-optimization, Property 8: Zero-Copy Visibility Toggle**
//! **Validates: Requirements 3.4, 4.1**

use hycad_core_types::{Layer, Scene, GeometryData, Entity, Point2D, LineStyle};
use proptest::prelude::*;
use uuid::Uuid;

/// Create a test geometry with specified number of layers and entities
fn create_test_geometry(layer_count: usize, entities_per_layer: usize) -> GeometryData {
    let mut geometry = GeometryData::new();
    
    for i in 0..layer_count {
        let layer_name = format!("Layer_{}", i);
        geometry.layers.insert(layer_name.clone(), Layer::new(layer_name.clone()));
        
        // Add entities to this layer
        for j in 0..entities_per_layer {
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(j as f64, i as f64),
                end: Point2D::new((j + 1) as f64, (i + 1) as f64),
                style: LineStyle::default(),
                layer: layer_name.clone(),
            };
            geometry.entities.push(entity);
        }
    }
    
    geometry
}

proptest! {
    /// **Feature: performance-optimization, Property 8: Zero-Copy Visibility Toggle**
    /// 
    /// *For any* visibility toggle operation, the Geometry_Data structure SHALL NOT 
    /// be cloned, verified by checking that no new allocations occur during toggle.
    /// 
    /// Note: We verify this by checking that the entity vector pointer remains the same
    /// before and after toggle operations.
    /// 
    /// **Validates: Requirements 3.4, 4.1**
    #[test]
    fn prop_zero_copy_visibility_toggle(
        layer_count in 1usize..=20,
        entities_per_layer in 1usize..=100
    ) {
        let geometry = create_test_geometry(layer_count, entities_per_layer);
        let mut scene = Scene::new();
        scene.update_geometry(geometry);
        
        // Get pointer to entities before toggle
        let entities_ptr_before = scene.geometry().entities.as_ptr();
        let layers_len_before = scene.geometry().layers.len();
        let entities_len_before = scene.geometry().entities.len();
        
        // Toggle visibility for all layers
        for i in 0..layer_count {
            let layer_name = format!("Layer_{}", i);
            scene.toggle_layer_visibility(&layer_name);
        }
        
        // Get pointer after toggle
        let entities_ptr_after = scene.geometry().entities.as_ptr();
        let layers_len_after = scene.geometry().layers.len();
        let entities_len_after = scene.geometry().entities.len();
        
        // Verify no reallocation occurred (same pointer)
        prop_assert_eq!(
            entities_ptr_before, 
            entities_ptr_after,
            "Entity vector was reallocated during visibility toggle"
        );
        
        // Verify data integrity
        prop_assert_eq!(layers_len_before, layers_len_after);
        prop_assert_eq!(entities_len_before, entities_len_after);
    }

    /// Property: Visibility toggle preserves all entity data
    #[test]
    fn prop_toggle_preserves_entity_data(
        layer_count in 1usize..=10,
        entities_per_layer in 1usize..=50
    ) {
        let geometry = create_test_geometry(layer_count, entities_per_layer);
        let mut scene = Scene::new();
        scene.update_geometry(geometry);
        
        // Collect entity IDs before toggle
        let entity_ids_before: Vec<Uuid> = scene.geometry().entities.iter()
            .map(|e| e.id().clone())
            .collect();
        
        // Toggle all layers twice (should restore original state)
        for i in 0..layer_count {
            let layer_name = format!("Layer_{}", i);
            scene.toggle_layer_visibility(&layer_name);
            scene.toggle_layer_visibility(&layer_name);
        }
        
        // Collect entity IDs after toggle
        let entity_ids_after: Vec<Uuid> = scene.geometry().entities.iter()
            .map(|e| e.id().clone())
            .collect();
        
        // Verify all entities preserved
        prop_assert_eq!(entity_ids_before, entity_ids_after);
    }

    /// Property: Toggle returns correct new visibility state
    #[test]
    fn prop_toggle_returns_correct_state(layer_count in 1usize..=20) {
        let geometry = create_test_geometry(layer_count, 1);
        let mut scene = Scene::new();
        scene.update_geometry(geometry);
        
        for i in 0..layer_count {
            let layer_name = format!("Layer_{}", i);
            
            // Initial state should be visible
            let initial_visible = scene.geometry().layers.get(&layer_name)
                .map(|l| l.visible)
                .unwrap_or(false);
            prop_assert!(initial_visible, "Layer should be visible initially");
            
            // First toggle should return false (now hidden)
            let result1 = scene.toggle_layer_visibility(&layer_name);
            prop_assert_eq!(result1, Some(false));
            
            // Second toggle should return true (now visible)
            let result2 = scene.toggle_layer_visibility(&layer_name);
            prop_assert_eq!(result2, Some(true));
        }
    }

    /// Property: Non-existent layer toggle returns None
    #[test]
    fn prop_nonexistent_layer_toggle_returns_none(layer_count in 1usize..=10) {
        let geometry = create_test_geometry(layer_count, 1);
        let mut scene = Scene::new();
        scene.update_geometry(geometry);
        
        let result = scene.toggle_layer_visibility("NonExistentLayer");
        prop_assert_eq!(result, None);
    }
}

#[test]
fn test_scene_geometry_mut_access() {
    let geometry = create_test_geometry(5, 10);
    let mut scene = Scene::new();
    scene.update_geometry(geometry);
    
    // Verify mutable access works
    {
        let geom_mut = scene.geometry_mut();
        if let Some(layer) = geom_mut.layers.get_mut("Layer_0") {
            layer.visible = false;
        }
    }
    
    // Verify change persisted
    assert!(!scene.geometry().layers.get("Layer_0").unwrap().visible);
}

#[test]
fn test_set_layer_visibility() {
    let geometry = create_test_geometry(3, 5);
    let mut scene = Scene::new();
    scene.update_geometry(geometry);
    
    // Set visibility to false
    let result = scene.set_layer_visibility("Layer_1", false);
    assert!(result);
    assert!(!scene.geometry().layers.get("Layer_1").unwrap().visible);
    
    // Set visibility to true
    let result = scene.set_layer_visibility("Layer_1", true);
    assert!(result);
    assert!(scene.geometry().layers.get("Layer_1").unwrap().visible);
    
    // Non-existent layer
    let result = scene.set_layer_visibility("NonExistent", false);
    assert!(!result);
}

#[test]
fn test_toggle_layer_lock() {
    let geometry = create_test_geometry(3, 5);
    let mut scene = Scene::new();
    scene.update_geometry(geometry);
    
    // Initial state should be unlocked
    assert!(!scene.geometry().layers.get("Layer_0").unwrap().locked);
    
    // Toggle lock
    let result = scene.toggle_layer_lock("Layer_0");
    assert_eq!(result, Some(true));
    assert!(scene.geometry().layers.get("Layer_0").unwrap().locked);
    
    // Toggle again
    let result = scene.toggle_layer_lock("Layer_0");
    assert_eq!(result, Some(false));
    assert!(!scene.geometry().layers.get("Layer_0").unwrap().locked);
}
