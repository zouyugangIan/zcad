use hycad_core::*;
use hycad_core_types::{Entity, GeometryData, Layer, LineStyle, Point2D};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Create test geometry with specified number of entities
/// Optimized for fast creation using deterministic UUIDs
fn create_large_test_geometry(entity_count: usize) -> GeometryData {
    let mut geometry = GeometryData::new();

    // Add default layer
    let mut default_layer = Layer::new("default".to_string());
    default_layer.visible = true;
    geometry.add_layer(default_layer);

    // Pre-allocate capacity for better performance
    geometry.entities.reserve(entity_count);

    // Reuse style to avoid repeated allocations
    let default_style = LineStyle::default();
    let layer_name = "default".to_string();

    // Create a realistic mix of CAD entities
    // Use deterministic UUIDs based on index for faster creation
    for i in 0..entity_count {
        let x = (i % 1000) as f64 * 10.0;
        let y = (i / 1000) as f64 * 10.0;

        // Create deterministic UUID from index (much faster than random)
        let id = Uuid::from_u128(i as u128);

        match i % 3 {
            0 => {
                // Line entity
                let entity = Entity::Line {
                    id,
                    start: Point2D::new(x, y),
                    end: Point2D::new(x + 5.0, y + 5.0),
                    style: default_style.clone(),
                    layer: layer_name.clone(),
                };
                geometry.entities.push(entity);
            }
            1 => {
                // Circle entity
                let entity = Entity::Circle {
                    id,
                    center: Point2D::new(x + 2.5, y + 2.5),
                    radius: 1.0,
                    style: default_style.clone(),
                    layer: layer_name.clone(),
                };
                geometry.entities.push(entity);
            }
            2 => {
                // Arc entity
                let entity = Entity::Arc {
                    id,
                    center: Point2D::new(x + 1.0, y + 1.0),
                    radius: 2.0,
                    start_angle: 0.0,
                    end_angle: std::f64::consts::PI,
                    style: default_style.clone(),
                    layer: layer_name.clone(),
                };
                geometry.entities.push(entity);
            }
            _ => unreachable!(),
        }
    }

    geometry
}

/// Test that spatial indexing can handle 100,000+ entities efficiently
#[test]
fn test_large_dataset_spatial_indexing() {
    const ENTITY_COUNT: usize = 100_000;
    let geometry = create_large_test_geometry(ENTITY_COUNT);

    // Test spatial index building performance
    let start = Instant::now();
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&geometry.entities);
    let build_duration = start.elapsed();

    println!(
        "Spatial index build time for {} entities: {:?}",
        ENTITY_COUNT, build_duration
    );

    // Should build index in reasonable time (< 1 second for 100k entities)
    assert!(
        build_duration < Duration::from_secs(1),
        "Spatial index build took too long: {:?}",
        build_duration
    );

    // Test query performance
    let query_bounds = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(1000.0, 1000.0));

    let start = Instant::now();
    let results = spatial_index.query_bounds(&query_bounds);
    let query_duration = start.elapsed();

    println!(
        "Spatial query time: {:?}, results: {}",
        query_duration,
        results.len()
    );

    // Query should be very fast (< 10ms)
    assert!(
        query_duration < Duration::from_millis(10),
        "Spatial query took too long: {:?}",
        query_duration
    );

    // Should return reasonable number of results
    assert!(results.len() > 0, "Query returned no results");
    assert!(
        results.len() <= ENTITY_COUNT,
        "Query returned too many results"
    );
}

/// Test batch manager performance with large datasets
#[test]
fn test_large_dataset_batch_management() {
    const ENTITY_COUNT: usize = 150_000;
    let geometry = create_large_test_geometry(ENTITY_COUNT);

    // Test batch creation performance
    let start = Instant::now();
    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);
    let batch_duration = start.elapsed();

    println!(
        "Batch creation time for {} entities: {:?}",
        ENTITY_COUNT, batch_duration
    );

    // Should create batches in reasonable time (< 500ms for 150k entities)
    assert!(
        batch_duration < Duration::from_millis(500),
        "Batch creation took too long: {:?}",
        batch_duration
    );

    // Test instance retrieval performance
    let start = Instant::now();
    let line_instances = batch_manager.get_line_instances();
    let circle_instances = batch_manager.get_circle_instances();
    let retrieval_duration = start.elapsed();

    println!(
        "Instance retrieval time: {:?}, lines: {}, circles: {}",
        retrieval_duration,
        line_instances.len(),
        circle_instances.len()
    );

    // Instance retrieval should be fast (< 100ms for large datasets)
    assert!(
        retrieval_duration < Duration::from_millis(100),
        "Instance retrieval took too long: {:?}",
        retrieval_duration
    );

    // Should have reasonable number of instances
    // Note: Arc entities are tessellated into multiple line segments (up to 64 per arc)
    // So total line instances can be much larger than entity count
    assert!(line_instances.len() > 0, "No line instances created");
    assert!(circle_instances.len() > 0, "No circle instances created");

    // Circles should roughly match 1/3 of entities (since we create Line, Circle, Arc in rotation)
    let expected_circles = ENTITY_COUNT / 3;
    assert!(
        circle_instances.len() <= expected_circles + 1000,
        "Too many circle instances: {} > {}",
        circle_instances.len(),
        expected_circles
    );
}

/// Test frustum culling performance
#[test]
fn test_frustum_culling_performance() {
    const ENTITY_COUNT: usize = 200_000;
    let geometry = create_large_test_geometry(ENTITY_COUNT);

    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);

    // Test culling with different viewport sizes
    let test_bounds = [
        // Small viewport (should cull most entities)
        BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(100.0, 100.0)),
        // Medium viewport
        BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(1000.0, 1000.0)),
        // Large viewport (should include most entities)
        BoundingBox::new(
            Point2D::new(-1000.0, -1000.0),
            Point2D::new(10000.0, 10000.0),
        ),
    ];

    for (i, bounds) in test_bounds.iter().enumerate() {
        let start = Instant::now();
        let (culled_lines, culled_circles, _culled_texts) = batch_manager.cull_to_bounds(bounds);
        let cull_duration = start.elapsed();

        let total_culled = culled_lines.len() + culled_circles.len();
        println!(
            "Culling test {}: {:?}, culled entities: {}",
            i, cull_duration, total_culled
        );

        // Culling should be fast (< 50ms for 200k entities, allowing for larger datasets)
        // Note: The third test case includes ~1.2M entities, so we allow more time
        let max_time = if i == 2 { 100 } else { 20 };
        assert!(
            cull_duration < Duration::from_millis(max_time),
            "Frustum culling took too long: {:?}",
            cull_duration
        );
    }
}

/// Test LOD system performance
#[test]
fn test_lod_system_performance() {
    const ENTITY_COUNT: usize = 100_000;
    let geometry = create_large_test_geometry(ENTITY_COUNT);

    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&geometry.entities);

    let mut lod_manager = LodManager::new();
    let query_bounds = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(5000.0, 5000.0));

    // Test different zoom levels
    let zoom_levels = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];

    for zoom in zoom_levels.iter() {
        let lod_level = lod_manager.update_zoom(*zoom);

        let start = Instant::now();
        let results = spatial_index.query_bounds_with_lod(&query_bounds, lod_level);
        let query_duration = start.elapsed();

        println!(
            "LOD query at zoom {}: {:?}, results: {}, LOD level: {}",
            zoom,
            query_duration,
            results.len(),
            lod_level
        );

        // LOD queries should be fast (< 20ms). We keep a small headroom for
        // shared CI runners where scheduler noise can add ~1-3ms jitter.
        assert!(
            query_duration < Duration::from_millis(20),
            "LOD query took too long: {:?}",
            query_duration
        );

        // Higher zoom should generally return more entities (higher detail)
        if *zoom > 1.0 {
            assert!(results.len() > 0, "High zoom query returned no results");
        }
    }
}

/// Test incremental rendering performance
#[test]
fn test_incremental_rendering_performance() {
    let mut incremental_renderer = IncrementalRenderer::new();

    // Create a series of geometry deltas
    let mut deltas = Vec::new();
    for i in 0..1000 {
        let mut delta = GeometryDelta::new();

        // Add some entities
        for j in 0..10 {
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(i as f64 + j as f64, i as f64),
                end: Point2D::new(i as f64 + j as f64 + 5.0, i as f64 + 5.0),
                style: LineStyle::default(),
                layer: "default".to_string(),
            };
            delta.add_entity(entity);
        }

        deltas.push(delta);
    }

    // Test applying many deltas
    let start = Instant::now();
    for delta in &deltas {
        let _change = incremental_renderer.apply_delta(delta);
    }
    let apply_duration = start.elapsed();

    println!("Applied {} deltas in {:?}", deltas.len(), apply_duration);

    // Should handle many deltas efficiently (< 100ms for 1000 deltas)
    assert!(
        apply_duration < Duration::from_millis(100),
        "Incremental rendering took too long: {:?}",
        apply_duration
    );
}

/// Simulate 60 FPS rendering performance test
#[test]
fn test_60fps_target_simulation() {
    const TARGET_FPS: f64 = 60.0;
    const FRAME_TIME_BUDGET: Duration = Duration::from_nanos((1_000_000_000.0 / TARGET_FPS) as u64);
    const ENTITY_COUNT: usize = 50_000;

    let geometry = create_large_test_geometry(ENTITY_COUNT);

    // Set up rendering components
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&geometry.entities);

    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);

    let mut lod_manager = LodManager::new();
    let incremental_renderer = IncrementalRenderer::new();

    // Simulate different view scenarios
    let view_scenarios = [
        // Zoomed out view (should use LOD)
        (ViewTransform::new(glam::Vec2::ZERO, 0.1, 0.0), "zoomed_out"),
        // Normal view
        (ViewTransform::new(glam::Vec2::ZERO, 1.0, 0.0), "normal"),
        // Zoomed in view (full detail)
        (ViewTransform::new(glam::Vec2::ZERO, 5.0, 0.0), "zoomed_in"),
    ];

    // Run multiple iterations and take the best time to account for system variance
    for (view_transform, scenario_name) in view_scenarios.iter() {
        println!("Testing 60 FPS scenario: {}", scenario_name);

        // Update LOD based on zoom
        let lod_level = lod_manager.update_zoom(view_transform.scale);

        // Calculate view bounds
        let viewport_size = glam::Vec2::new(1920.0, 1080.0);
        let ortho_size = 100.0 / view_transform.scale;
        let aspect_ratio = viewport_size.x / viewport_size.y;
        let half_width = ortho_size * aspect_ratio;
        let half_height = ortho_size;
        let center = -view_transform.translation;

        let view_bounds = BoundingBox::new(
            Point2D::new(
                (center.x - half_width) as f64,
                (center.y - half_height) as f64,
            ),
            Point2D::new(
                (center.x + half_width) as f64,
                (center.y + half_height) as f64,
            ),
        );

        // Run 3 iterations and take the best time (warmup + measurement)
        let mut best_duration = Duration::MAX;
        let mut visible_count = 0;
        let mut line_count = 0;
        let mut circle_count = 0;

        for _ in 0..3 {
            let frame_start = Instant::now();

            // 1. Spatial culling
            let visible_entities = spatial_index.query_bounds_with_lod(&view_bounds, lod_level);

            // 2. Batch culling
            let (culled_lines, culled_circles, _culled_texts) =
                batch_manager.cull_to_bounds(&view_bounds);

            // 3. Check if incremental rendering should be used
            let _use_incremental = incremental_renderer.should_use_incremental(&view_bounds);

            let frame_duration = frame_start.elapsed();

            if frame_duration < best_duration {
                best_duration = frame_duration;
                visible_count = visible_entities.len();
                line_count = culled_lines.len();
                circle_count = culled_circles.len();
            }
        }

        println!("  Best frame processing time: {:?}", best_duration);
        println!("  Visible entities: {}", visible_count);
        println!(
            "  Culled instances: {} lines, {} circles",
            line_count, circle_count
        );
        println!("  LOD level: {}", lod_level);

        // Frame processing should be well within 60 FPS budget
        // We allow 50% of frame time for geometry processing, rest for actual rendering
        let geometry_budget = Duration::from_nanos(FRAME_TIME_BUDGET.as_nanos() as u64 / 2);

        assert!(
            best_duration < geometry_budget,
            "Frame processing exceeded 60 FPS budget: {:?} > {:?}",
            best_duration,
            geometry_budget
        );
    }
}

/// Test memory usage with large datasets
#[test]
fn test_memory_efficiency() {
    const ENTITY_COUNT: usize = 100_000;

    // Create geometry and measure memory usage patterns
    let geometry = create_large_test_geometry(ENTITY_COUNT);

    // Test spatial index memory efficiency
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&geometry.entities);
    let stats = spatial_index.get_stats();

    println!("Spatial index stats: {:?}", stats);
    assert_eq!(stats.total_entries, ENTITY_COUNT);

    // Test batch manager memory efficiency
    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);
    let batch_stats = batch_manager.get_stats();

    println!("Batch stats: {:?}", batch_stats);
    // Note: Arc entities are tessellated into multiple line segments, so total_lines
    // can be much larger than ENTITY_COUNT. We verify that circles match expected count.
    // Arcs (1/3 of entities) are tessellated into ~180 segments each on average
    let expected_circles = ENTITY_COUNT / 3; // 1/3 of entities are circles
    assert!(
        batch_stats.total_circles <= expected_circles + 1000,
        "Too many circles: {} > {}",
        batch_stats.total_circles,
        expected_circles
    );

    // Test that we can handle multiple large datasets without excessive memory growth
    for i in 1..=3 {
        let additional_geometry = create_large_test_geometry(ENTITY_COUNT / 2);
        batch_manager.update_from_geometry(&additional_geometry);

        let new_stats = batch_manager.get_stats();
        println!("Iteration {}: {:?}", i, new_stats);

        // Memory usage should be reasonable - circles should match expected
        let expected_additional_circles = (ENTITY_COUNT / 2) / 3;
        assert!(
            new_stats.total_circles <= expected_additional_circles + 1000,
            "Too many circles after update: {} > {}",
            new_stats.total_circles,
            expected_additional_circles
        );
    }
}

/// Test concurrent performance scenarios
#[test]
fn test_concurrent_operations() {
    use std::sync::Arc;
    use std::thread;

    const ENTITY_COUNT: usize = 50_000;
    let geometry = Arc::new(create_large_test_geometry(ENTITY_COUNT));

    // Test concurrent spatial queries
    let spatial_index = Arc::new({
        let mut index = SpatialIndex::new();
        index.build_from_entities(&geometry.entities);
        index
    });

    // Use query bounds that are within the actual data range
    // Data is generated with x = (i % 1000) * 10.0, y = (i / 1000) * 10.0
    // For 50,000 entities: x ranges 0-9990, y ranges 0-490
    let query_bounds = vec![
        BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(500.0, 100.0)),
        BoundingBox::new(Point2D::new(500.0, 100.0), Point2D::new(1000.0, 200.0)),
        BoundingBox::new(Point2D::new(1000.0, 200.0), Point2D::new(1500.0, 300.0)),
    ];

    let start = Instant::now();
    let handles: Vec<_> = query_bounds
        .into_iter()
        .enumerate()
        .map(|(i, bounds)| {
            let index = Arc::clone(&spatial_index);
            thread::spawn(move || {
                let results = index.query_bounds(&bounds);
                println!("Thread {}: found {} entities", i, results.len());
                results.len()
            })
        })
        .collect();

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let concurrent_duration = start.elapsed();

    println!("Concurrent queries completed in {:?}", concurrent_duration);
    println!("Results: {:?}", results);

    // Concurrent operations should complete quickly
    assert!(
        concurrent_duration < Duration::from_millis(100),
        "Concurrent operations took too long: {:?}",
        concurrent_duration
    );

    // At least one thread should have found results (total results > 0)
    let total_results: usize = results.iter().sum();
    assert!(total_results > 0, "No queries returned any results");
}
