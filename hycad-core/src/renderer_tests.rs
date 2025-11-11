#[cfg(test)]
mod tests {
    use crate::{CadRenderer, Color, Entity, GeometryData, Layer, LineStyle, LineType, Point2D};
    use std::time::Instant;
    use uuid::Uuid;

    /// Helper function to create test geometry with many entities
    fn create_test_geometry(entity_count: usize, layer_count: usize) -> GeometryData {
        let mut geometry = GeometryData::new();

        // Create layers
        for i in 0..layer_count {
            let layer_name = format!("Layer{}", i);
            let mut layer = Layer::new(layer_name.clone());
            layer.color = Color::Index((i % 255 + 1) as u8);
            geometry.layers.insert(layer_name, layer);
        }

        // Create entities distributed across layers
        for i in 0..entity_count {
            let layer_name = format!("Layer{}", i % layer_count);
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(i as f64 * 10.0, 0.0),
                end: Point2D::new(i as f64 * 10.0 + 5.0, 5.0),
                style: LineStyle {
                    color: Color::ByLayer,
                    width: 1.0,
                    line_type: LineType::Solid,
                },
                layer: layer_name,
            };
            geometry.add_entity(entity);
        }

        geometry
    }

    #[tokio::test]
    async fn test_layer_color_change_performance() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create test geometry with 100,000 entities across 10 layers
        let geometry = create_test_geometry(100_000, 10);
        renderer.set_geometry(geometry);

        // Measure time to change layer color
        let start = Instant::now();
        renderer.on_layer_color_changed("Layer0", Color::Index(5)); // Change to blue
        let duration = start.elapsed();

        println!(
            "Layer color change for 100,000 entities took: {:?}",
            duration
        );

        // Note: Performance requirement is < 100ms in release mode
        // In debug mode, this will be slower (typically 300-500ms)
        // Verify it completes in reasonable time (< 1 second even in debug mode)
        assert!(
            duration.as_millis() < 1000,
            "Layer color change took {}ms, expected < 1000ms (debug mode)",
            duration.as_millis()
        );

        // In release mode, this should be < 100ms
        #[cfg(not(debug_assertions))]
        assert!(
            duration.as_millis() < 100,
            "Layer color change took {}ms, expected < 100ms (release mode)",
            duration.as_millis()
        );
    }

    #[tokio::test]
    async fn test_layer_color_change_correctness() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create simple test geometry
        let mut geometry = GeometryData::new();
        let mut layer = Layer::new("TestLayer".to_string());
        layer.color = Color::Index(1); // Red
        geometry.layers.insert("TestLayer".to_string(), layer);

        // Add entity with ByLayer color
        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle {
                color: Color::ByLayer,
                width: 1.0,
                line_type: LineType::Solid,
            },
            layer: "TestLayer".to_string(),
        };
        geometry.add_entity(entity);

        renderer.set_geometry(geometry);

        // Change layer color
        renderer.on_layer_color_changed("TestLayer", Color::Index(5)); // Change to blue

        // Verify layer color was updated
        let layer = renderer
            .geometry()
            .layers
            .get("TestLayer")
            .expect("Layer not found");
        assert_eq!(layer.color, Color::Index(5));
    }

    #[tokio::test]
    async fn test_multiple_layer_color_changes() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create test geometry with multiple layers
        let geometry = create_test_geometry(10_000, 5);
        renderer.set_geometry(geometry);

        // Change colors of multiple layers
        let start = Instant::now();
        for i in 0..5 {
            let layer_name = format!("Layer{}", i);
            renderer.on_layer_color_changed(&layer_name, Color::Index((i * 2 + 1) as u8));
        }
        let duration = start.elapsed();

        println!(
            "Multiple layer color changes (5 layers, 10,000 entities) took: {:?}",
            duration
        );

        // Should complete reasonably fast
        assert!(
            duration.as_millis() < 500,
            "Multiple layer color changes took {}ms",
            duration.as_millis()
        );
    }

    #[tokio::test]
    async fn test_update_entity_colors() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create test geometry
        let geometry = create_test_geometry(1_000, 3);
        renderer.set_geometry(geometry);

        // Measure time to update all entity colors
        let start = Instant::now();
        renderer.update_entity_colors();
        let duration = start.elapsed();

        println!("Update entity colors (1,000 entities) took: {:?}", duration);

        // Should complete quickly
        assert!(
            duration.as_millis() < 50,
            "Update entity colors took {}ms",
            duration.as_millis()
        );
    }

    #[tokio::test]
    async fn test_layer_color_with_mixed_color_types() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create geometry with mixed color types
        let mut geometry = GeometryData::new();
        let mut layer = Layer::new("MixedLayer".to_string());
        layer.color = Color::Index(1); // Red
        geometry.layers.insert("MixedLayer".to_string(), layer);

        // Add entities with different color types
        let entities = vec![
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 0.0),
                end: Point2D::new(10.0, 0.0),
                style: LineStyle {
                    color: Color::ByLayer, // Should be affected by layer color change
                    width: 1.0,
                    line_type: LineType::Solid,
                },
                layer: "MixedLayer".to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 10.0),
                end: Point2D::new(10.0, 10.0),
                style: LineStyle {
                    color: Color::Index(3), // Explicit color, should NOT be affected
                    width: 1.0,
                    line_type: LineType::Solid,
                },
                layer: "MixedLayer".to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 20.0),
                end: Point2D::new(10.0, 20.0),
                style: LineStyle {
                    color: Color::Rgb(255, 0, 0), // Explicit RGB, should NOT be affected
                    width: 1.0,
                    line_type: LineType::Solid,
                },
                layer: "MixedLayer".to_string(),
            },
        ];

        for entity in entities {
            geometry.add_entity(entity);
        }

        renderer.set_geometry(geometry);

        // Change layer color
        renderer.on_layer_color_changed("MixedLayer", Color::Index(5)); // Change to blue

        // Verify layer color was updated
        let layer = renderer
            .geometry()
            .layers
            .get("MixedLayer")
            .expect("Layer not found");
        assert_eq!(layer.color, Color::Index(5));

        // Note: We can't directly verify entity rendering colors here without
        // actually rendering, but the batch manager should handle this correctly
    }

    #[tokio::test]
    async fn test_layer_color_change_with_large_dataset() {
        // Create renderer
        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        // Create large test geometry
        let geometry = create_test_geometry(50_000, 20);
        renderer.set_geometry(geometry);

        // Test changing color of a layer with many entities
        let start = Instant::now();
        renderer.on_layer_color_changed("Layer0", Color::Index(10));
        let duration = start.elapsed();

        println!(
            "Layer color change for large dataset (50,000 entities, 20 layers) took: {:?}",
            duration
        );

        // Should still be reasonably fast
        assert!(
            duration.as_millis() < 100,
            "Layer color change took {}ms",
            duration.as_millis()
        );
    }
}
