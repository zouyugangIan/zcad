//! Property-based tests for pre-computed entity counts
//!
//! **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
//! **Validates: Requirements 2.3**

use hycad_core_types::{Entity, GeometryData, Layer, LineStyle, Point2D};
use proptest::prelude::*;
use uuid::Uuid;

/// Create a test geometry with specified layers and entity distribution
fn create_test_geometry_with_distribution(
    layer_entity_counts: &[(String, usize)],
) -> GeometryData {
    let mut geometry = GeometryData::new();

    for (layer_name, count) in layer_entity_counts {
        geometry
            .layers
            .insert(layer_name.clone(), Layer::new(layer_name.clone()));

        for i in 0..*count {
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(i as f64, 0.0),
                end: Point2D::new((i + 1) as f64, 1.0),
                style: LineStyle::default(),
                layer: layer_name.clone(),
            };
            geometry.entities.push(entity);
        }
    }

    geometry
}

proptest! {
    /// **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
    ///
    /// *For any* geometry data, the pre-computed entity counts per layer SHALL
    /// exactly match the actual count of entities on each layer.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_entity_counts_match_actual(
        layer_count in 1usize..=10,
        max_entities_per_layer in 1usize..=50
    ) {
        // Generate random entity counts for each layer
        let layer_entity_counts: Vec<(String, usize)> = (0..layer_count)
            .map(|i| {
                let count = (i * 7 + 3) % max_entities_per_layer + 1;
                (format!("Layer_{}", i), count)
            })
            .collect();

        let geometry = create_test_geometry_with_distribution(&layer_entity_counts);

        // Get pre-computed counts
        let computed_counts = geometry.count_entities_per_layer();

        // Verify counts match
        for (layer_name, expected_count) in &layer_entity_counts {
            let actual_count = computed_counts.get(layer_name).copied().unwrap_or(0);
            prop_assert_eq!(
                actual_count as usize,
                *expected_count,
                "Entity count mismatch for layer '{}': expected {}, got {}",
                layer_name,
                expected_count,
                actual_count
            );
        }
    }

    /// **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
    ///
    /// *For any* LayerIndex built from geometry, the entity counts SHALL be
    /// correctly populated for all layers.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_layer_index_entity_counts(
        layer_count in 1usize..=10,
        entities_per_layer in 1usize..=30
    ) {
        let layer_entity_counts: Vec<(String, usize)> = (0..layer_count)
            .map(|i| (format!("Layer_{}", i), entities_per_layer))
            .collect();

        let geometry = create_test_geometry_with_distribution(&layer_entity_counts);
        let layer_index = geometry.build_layer_index();

        // Verify each layer has correct entity count in LayerIndex
        for (layer_name, expected_count) in &layer_entity_counts {
            if let Some(layer_data) = layer_index.get_layer_by_name(layer_name) {
                prop_assert_eq!(
                    layer_data.entity_count as usize,
                    *expected_count,
                    "LayerIndex entity count mismatch for '{}': expected {}, got {}",
                    layer_name,
                    expected_count,
                    layer_data.entity_count
                );
            } else {
                prop_assert!(false, "Layer '{}' not found in LayerIndex", layer_name);
            }
        }
    }

    /// **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
    ///
    /// *For any* geometry modification, updating entity counts SHALL reflect
    /// the new entity distribution.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_entity_counts_update_after_modification(
        initial_count in 5usize..=20,
        add_count in 1usize..=10
    ) {
        let layer_entity_counts = vec![("TestLayer".to_string(), initial_count)];
        let mut geometry = create_test_geometry_with_distribution(&layer_entity_counts);

        // Build initial LayerIndex
        let mut layer_index = geometry.build_layer_index();

        // Verify initial count
        let initial_layer_count = layer_index
            .get_layer_by_name("TestLayer")
            .map(|l| l.entity_count)
            .unwrap_or(0);
        prop_assert_eq!(initial_layer_count as usize, initial_count);

        // Add more entities
        for i in 0..add_count {
            let entity = Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(i as f64 * 10.0, 0.0),
                radius: 5.0,
                style: LineStyle::default(),
                layer: "TestLayer".to_string(),
            };
            geometry.entities.push(entity);
        }

        // Update entity counts
        geometry.update_layer_entity_counts(&mut layer_index);

        // Verify updated count
        let updated_count = layer_index
            .get_layer_by_name("TestLayer")
            .map(|l| l.entity_count)
            .unwrap_or(0);
        prop_assert_eq!(
            updated_count as usize,
            initial_count + add_count,
            "Updated count should be {} but got {}",
            initial_count + add_count,
            updated_count
        );
    }

    /// **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
    ///
    /// *For any* empty layer, the entity count SHALL be zero.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_empty_layer_has_zero_count(layer_count in 1usize..=5) {
        let mut geometry = GeometryData::new();

        // Add layers without entities
        for i in 0..layer_count {
            let layer_name = format!("EmptyLayer_{}", i);
            geometry.layers.insert(layer_name.clone(), Layer::new(layer_name));
        }

        let layer_index = geometry.build_layer_index();

        // Verify all layers have zero entity count
        for i in 0..layer_count {
            let layer_name = format!("EmptyLayer_{}", i);
            if let Some(layer_data) = layer_index.get_layer_by_name(&layer_name) {
                prop_assert_eq!(
                    layer_data.entity_count,
                    0,
                    "Empty layer '{}' should have 0 entities, got {}",
                    layer_name,
                    layer_data.entity_count
                );
            }
        }
    }

    /// **Feature: performance-optimization, Property 5: Pre-computed Entity Counts**
    ///
    /// *For any* geometry, the sum of all layer entity counts SHALL equal
    /// the total number of entities.
    ///
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_total_entity_count_consistency(
        layer_count in 1usize..=8,
        max_entities in 1usize..=25
    ) {
        let layer_entity_counts: Vec<(String, usize)> = (0..layer_count)
            .map(|i| {
                let count = ((i + 1) * 3) % max_entities + 1;
                (format!("Layer_{}", i), count)
            })
            .collect();

        let geometry = create_test_geometry_with_distribution(&layer_entity_counts);
        let layer_index = geometry.build_layer_index();

        // Sum all entity counts from LayerIndex
        let sum_from_index: u32 = layer_index.iter().map(|l| l.entity_count).sum();

        // Compare with actual entity count
        prop_assert_eq!(
            sum_from_index as usize,
            geometry.entities.len(),
            "Sum of layer entity counts ({}) should equal total entities ({})",
            sum_from_index,
            geometry.entities.len()
        );
    }
}

#[test]
fn test_count_entities_per_layer_basic() {
    let mut geometry = GeometryData::new();

    // Add layers
    geometry
        .layers
        .insert("Layer1".to_string(), Layer::new("Layer1".to_string()));
    geometry
        .layers
        .insert("Layer2".to_string(), Layer::new("Layer2".to_string()));

    // Add entities
    for i in 0..5 {
        geometry.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(i as f64, 0.0),
            end: Point2D::new((i + 1) as f64, 1.0),
            style: LineStyle::default(),
            layer: "Layer1".to_string(),
        });
    }

    for i in 0..3 {
        geometry.entities.push(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(i as f64 * 10.0, 0.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "Layer2".to_string(),
        });
    }

    let counts = geometry.count_entities_per_layer();

    assert_eq!(counts.get("Layer1"), Some(&5));
    assert_eq!(counts.get("Layer2"), Some(&3));
}

#[test]
fn test_build_layer_index_with_counts() {
    let mut geometry = GeometryData::new();

    geometry
        .layers
        .insert("TestLayer".to_string(), Layer::new("TestLayer".to_string()));

    for i in 0..10 {
        geometry.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(i as f64, 0.0),
            end: Point2D::new((i + 1) as f64, 1.0),
            style: LineStyle::default(),
            layer: "TestLayer".to_string(),
        });
    }

    let layer_index = geometry.build_layer_index();

    let layer_data = layer_index.get_layer_by_name("TestLayer").unwrap();
    assert_eq!(layer_data.entity_count, 10);
}

#[test]
fn test_update_layer_entity_counts() {
    let mut geometry = GeometryData::new();

    geometry
        .layers
        .insert("Layer1".to_string(), Layer::new("Layer1".to_string()));

    // Initial entities
    for i in 0..5 {
        geometry.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(i as f64, 0.0),
            end: Point2D::new((i + 1) as f64, 1.0),
            style: LineStyle::default(),
            layer: "Layer1".to_string(),
        });
    }

    let mut layer_index = geometry.build_layer_index();
    assert_eq!(
        layer_index
            .get_layer_by_name("Layer1")
            .unwrap()
            .entity_count,
        5
    );

    // Add more entities
    for i in 0..3 {
        geometry.entities.push(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(i as f64 * 10.0, 0.0),
            radius: 5.0,
            style: LineStyle::default(),
            layer: "Layer1".to_string(),
        });
    }

    // Update counts
    geometry.update_layer_entity_counts(&mut layer_index);

    assert_eq!(
        layer_index
            .get_layer_by_name("Layer1")
            .unwrap()
            .entity_count,
        8
    );
}
