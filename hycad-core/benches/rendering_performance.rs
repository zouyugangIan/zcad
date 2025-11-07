use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use hycad_core::*;
use hycad_core_types::{GeometryData, Layer, Entity, Point2D, LineStyle};
use uuid::Uuid;

/// Create test geometry with specified number of entities
fn create_test_geometry(entity_count: usize) -> GeometryData {
    let mut geometry = GeometryData::new();
    
    // Add default layer
    let mut default_layer = Layer::new("default".to_string());
    default_layer.visible = true;
    geometry.add_layer(default_layer);
    
    // Create a mix of lines and circles for realistic CAD data
    for i in 0..entity_count {
        let x = (i % 1000) as f64;
        let y = (i / 1000) as f64;
        
        if i % 2 == 0 {
            // Create line
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(x, y),
                end: Point2D::new(x + 10.0, y + 10.0),
                style: LineStyle::default(),
                layer: "default".to_string(),
            };
            geometry.add_entity(entity);
        } else {
            // Create circle
            let entity = Entity::Circle {
                id: Uuid::new_v4(),
                center: Point2D::new(x + 5.0, y + 5.0),
                radius: 2.0,
                style: LineStyle::default(),
                layer: "default".to_string(),
            };
            geometry.add_entity(entity);
        }
    }
    
    geometry
}

/// Create complex test geometry with multiple layers and varying entity sizes
fn create_complex_geometry(entity_count: usize) -> GeometryData {
    let mut geometry = GeometryData::new();
    
    // Add multiple layers
    for layer_idx in 0..10 {
        let layer_name = format!("layer_{}", layer_idx);
        let mut layer = Layer::new(layer_name.clone());
        layer.visible = true;
        geometry.add_layer(layer);
    }
    
    // Create entities with varying complexity
    for i in 0..entity_count {
        let layer_idx = i % 10;
        let layer_name = format!("layer_{}", layer_idx);
        
        let x = (i as f64 * 0.1) % 1000.0;
        let y = (i as f64 * 0.1) / 1000.0;
        
        match i % 4 {
            0 => {
                // Small line
                let entity = Entity::Line {
                    id: Uuid::new_v4(),
                    start: Point2D::new(x, y),
                    end: Point2D::new(x + 1.0, y + 1.0),
                    style: LineStyle::default(),
                    layer: layer_name,
                };
                geometry.add_entity(entity);
            }
            1 => {
                // Large line
                let entity = Entity::Line {
                    id: Uuid::new_v4(),
                    start: Point2D::new(x, y),
                    end: Point2D::new(x + 100.0, y + 100.0),
                    style: LineStyle::default(),
                    layer: layer_name,
                };
                geometry.add_entity(entity);
            }
            2 => {
                // Small circle
                let entity = Entity::Circle {
                    id: Uuid::new_v4(),
                    center: Point2D::new(x, y),
                    radius: 0.5,
                    style: LineStyle::default(),
                    layer: layer_name,
                };
                geometry.add_entity(entity);
            }
            3 => {
                // Large circle
                let entity = Entity::Circle {
                    id: Uuid::new_v4(),
                    center: Point2D::new(x, y),
                    radius: 50.0,
                    style: LineStyle::default(),
                    layer: layer_name,
                };
                geometry.add_entity(entity);
            }
            _ => unreachable!(),
        }
    }
    
    geometry
}

/// Benchmark geometry data creation and management
fn bench_geometry_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("geometry_creation");
    
    for size in [1_000, 10_000, 50_000, 100_000].iter() {
        group.bench_with_input(BenchmarkId::new("simple", size), size, |b, &size| {
            b.iter(|| {
                let geometry = create_test_geometry(size);
                black_box(geometry);
            });
        });
        
        group.bench_with_input(BenchmarkId::new("complex", size), size, |b, &size| {
            b.iter(|| {
                let geometry = create_complex_geometry(size);
                black_box(geometry);
            });
        });
    }
    
    group.finish();
}

/// Benchmark spatial indexing performance
fn bench_spatial_indexing(c: &mut Criterion) {
    let mut group = c.benchmark_group("spatial_indexing");
    
    for size in [10_000, 50_000, 100_000, 200_000].iter() {
        let geometry = create_test_geometry(*size);
        
        group.bench_with_input(BenchmarkId::new("build_index", size), size, |b, _| {
            b.iter(|| {
                let mut spatial_index = SpatialIndex::new();
                spatial_index.build_from_entities(&geometry.entities);
                black_box(spatial_index);
            });
        });
        
        // Benchmark spatial queries
        let mut spatial_index = SpatialIndex::new();
        spatial_index.build_from_entities(&geometry.entities);
        
        let query_bounds = BoundingBox::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 100.0),
        );
        
        group.bench_with_input(BenchmarkId::new("query_bounds", size), size, |b, _| {
            b.iter(|| {
                let results = spatial_index.query_bounds(&query_bounds);
                black_box(results);
            });
        });
        
        group.bench_with_input(BenchmarkId::new("query_bounds_lod", size), size, |b, _| {
            b.iter(|| {
                let results = spatial_index.query_bounds_with_lod(&query_bounds, 2);
                black_box(results);
            });
        });
    }
    
    group.finish();
}

/// Benchmark batch manager performance
fn bench_batch_management(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_management");
    
    for size in [10_000, 50_000, 100_000, 200_000].iter() {
        let geometry = create_complex_geometry(*size);
        
        group.bench_with_input(BenchmarkId::new("update_batches", size), size, |b, _| {
            b.iter(|| {
                let mut batch_manager = BatchManager::new();
                batch_manager.update_from_geometry(&geometry);
                black_box(batch_manager);
            });
        });
        
        // Benchmark batch retrieval
        let mut batch_manager = BatchManager::new();
        batch_manager.update_from_geometry(&geometry);
        
        group.bench_with_input(BenchmarkId::new("get_instances", size), size, |b, _| {
            b.iter(|| {
                let lines = batch_manager.get_line_instances();
                let circles = batch_manager.get_circle_instances();
                black_box((lines, circles));
            });
        });
        
        // Benchmark frustum culling
        let view_bounds = BoundingBox::new(
            Point2D::new(0.0, 0.0),
            Point2D::new(500.0, 500.0),
        );
        
        group.bench_with_input(BenchmarkId::new("frustum_culling", size), size, |b, _| {
            b.iter(|| {
                let culled = batch_manager.cull_to_bounds(&view_bounds);
                black_box(culled);
            });
        });
    }
    
    group.finish();
}

/// Benchmark incremental rendering performance
fn bench_incremental_rendering(c: &mut Criterion) {
    let mut group = c.benchmark_group("incremental_rendering");
    
    for size in [10_000, 50_000, 100_000].iter() {
        let _geometry = create_test_geometry(*size);
        let mut incremental_renderer = IncrementalRenderer::new();
        
        // Create some deltas for testing
        let mut deltas = Vec::new();
        for i in 0..100 {
            let mut delta = GeometryDelta::new();
            let entity = Entity::Line {
                id: Uuid::new_v4(),
                start: Point2D::new(i as f64, i as f64),
                end: Point2D::new(i as f64 + 10.0, i as f64 + 10.0),
                style: LineStyle::default(),
                layer: "default".to_string(),
            };
            delta.add_entity(entity);
            deltas.push(delta);
        }
        
        group.bench_with_input(BenchmarkId::new("apply_deltas", size), size, |b, _| {
            b.iter(|| {
                for delta in &deltas {
                    let _change = incremental_renderer.apply_delta(delta);
                }
                black_box(&incremental_renderer);
            });
        });
    }
    
    group.finish();
}

/// Benchmark LOD manager performance
fn bench_lod_management(c: &mut Criterion) {
    let mut group = c.benchmark_group("lod_management");
    
    let geometry = create_complex_geometry(100_000);
    let mut spatial_index = SpatialIndex::new();
    spatial_index.build_from_entities(&geometry.entities);
    
    let zoom_levels = [0.1, 0.5, 1.0, 2.0, 5.0, 10.0];
    let query_bounds = BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(1000.0, 1000.0),
    );
    
    for &zoom in &zoom_levels {
        let mut lod_manager = LodManager::new();
        let lod_level = lod_manager.update_zoom(zoom);
        
        group.bench_with_input(
            BenchmarkId::new("lod_query", format!("zoom_{}", zoom)),
            &zoom,
            |b, _| {
                b.iter(|| {
                    let results = spatial_index.query_bounds_with_lod(&query_bounds, lod_level);
                    black_box(results);
                });
            },
        );
    }
    
    group.finish();
}

criterion_group!(
    benches,
    bench_geometry_creation,
    bench_spatial_indexing,
    bench_batch_management,
    bench_incremental_rendering,
    bench_lod_management
);
criterion_main!(benches);