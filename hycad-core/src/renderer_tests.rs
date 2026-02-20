#[cfg(test)]
mod tests {
    use crate::{CadRenderer, Color, Entity, GeometryData, Layer, LineStyle, Point2D};
    use hycad_core_types::geometry_store::GeometryStore;
    use std::time::Instant;
    use uuid::Uuid;

    fn gpu_renderer_tests_enabled() -> bool {
        std::env::var("HYCAD_ENABLE_GPU_RENDERER_TESTS")
            .map(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false)
    }

    fn skip_if_gpu_renderer_tests_disabled(test_name: &str) -> bool {
        if gpu_renderer_tests_enabled() {
            return false;
        }

        eprintln!(
            "[SKIP] {} requires a stable native GPU backend. Set HYCAD_ENABLE_GPU_RENDERER_TESTS=1 to run it.",
            test_name
        );
        true
    }

    /// Helper function to create test geometry with many entities
    /// Optimized for fast creation using deterministic UUIDs
    fn create_test_geometry(entity_count: usize, layer_count: usize) -> GeometryData {
        let mut geometry = GeometryData::new();

        // Pre-create layer names
        let layer_names: Vec<String> = (0..layer_count).map(|i| format!("Layer{}", i)).collect();

        // Create layers
        for (i, layer_name) in layer_names.iter().enumerate() {
            let mut layer = Layer::new(layer_name.clone());
            layer.color = Color::Index((i % 255 + 1) as u8);
            geometry.layers.insert(layer_name.clone(), layer);
        }

        // Pre-allocate capacity
        geometry.entities.reserve(entity_count);

        // Reuse style
        let default_style = LineStyle::default();

        // Create entities distributed across layers
        for i in 0..entity_count {
            let layer_name = layer_names[i % layer_count].clone();
            // Use deterministic UUID (much faster than random)
            let id = Uuid::from_u128(i as u128);
            geometry.entities.push(Entity::Line {
                id,
                start: Point2D::new(i as f64 * 10.0, 0.0),
                end: Point2D::new(i as f64 * 10.0 + 5.0, 5.0),
                style: default_style.clone(),
                layer: layer_name,
            });
        }

        geometry
    }

    #[tokio::test]
    async fn test_layer_color_change_performance() {
        if skip_if_gpu_renderer_tests_disabled("test_layer_color_change_performance") {
            return;
        }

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
        if skip_if_gpu_renderer_tests_disabled("test_layer_color_change_correctness") {
            return;
        }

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
            style: LineStyle::default(),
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
        if skip_if_gpu_renderer_tests_disabled("test_multiple_layer_color_changes") {
            return;
        }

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
        if skip_if_gpu_renderer_tests_disabled("test_update_entity_colors") {
            return;
        }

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
        if skip_if_gpu_renderer_tests_disabled("test_layer_color_with_mixed_color_types") {
            return;
        }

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
                style: LineStyle::default(), // ByLayer - should be affected by layer color change
                layer: "MixedLayer".to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 10.0),
                end: Point2D::new(10.0, 10.0),
                style: LineStyle {
                    color: Color::Index(3), // Explicit color, should NOT be affected
                    ..Default::default()
                },
                layer: "MixedLayer".to_string(),
            },
            Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(0.0, 20.0),
                end: Point2D::new(10.0, 20.0),
                style: LineStyle {
                    color: Color::Rgb(255, 0, 0), // Explicit RGB, should NOT be affected
                    ..Default::default()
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
        if skip_if_gpu_renderer_tests_disabled("test_layer_color_change_with_large_dataset") {
            return;
        }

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

        // Should still be reasonably fast (relaxed for CI/debug builds)
        assert!(
            duration.as_millis() < 200,
            "Layer color change took {}ms",
            duration.as_millis()
        );
    }

    #[tokio::test]
    async fn test_set_geometry_store_with_archived_snapshot() {
        if skip_if_gpu_renderer_tests_disabled("test_set_geometry_store_with_archived_snapshot") {
            return;
        }

        let mut renderer = CadRenderer::new().await.expect("Failed to create renderer");

        let mut geometry = GeometryData::new();
        geometry
            .layers
            .insert("A".to_string(), Layer::new("A".to_string()));
        geometry.add_entity(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(5.0, 0.0),
            style: LineStyle::default(),
            layer: "A".to_string(),
        });

        let bytes = geometry.serialize_snapshot().expect("serialize snapshot");
        let store = GeometryStore::from_snapshot_bytes(&bytes).expect("create store");

        renderer
            .set_geometry_store(store)
            .expect("set geometry from store");

        let stats = renderer.get_render_stats();
        assert_eq!(stats.batch_stats.total_lines, 1);
    }
}
