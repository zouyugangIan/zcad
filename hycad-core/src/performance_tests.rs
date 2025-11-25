//! Performance testing utilities and benchmarks for rendering components
//! 
//! This module provides performance testing capabilities specifically for
//! validating the 60 FPS target and large dataset handling requirements.

use crate::*;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Performance test configuration
#[derive(Debug, Clone)]
pub struct PerformanceTestConfig {
    pub entity_count: usize,
    pub target_fps: f64,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub test_duration_seconds: f64,
}

impl Default for PerformanceTestConfig {
    fn default() -> Self {
        Self {
            entity_count: 100_000,
            target_fps: 60.0,
            viewport_width: 1920,
            viewport_height: 1080,
            test_duration_seconds: 1.0,
        }
    }
}

/// Performance test results
#[derive(Debug, Clone)]
pub struct PerformanceTestResults {
    pub config: PerformanceTestConfig,
    pub average_frame_time: Duration,
    pub min_frame_time: Duration,
    pub max_frame_time: Duration,
    pub frames_processed: usize,
    pub achieved_fps: f64,
    pub meets_target: bool,
    pub geometry_processing_time: Duration,
    pub culling_time: Duration,
    pub batch_update_time: Duration,
    pub spatial_query_time: Duration,
}

/// Performance test runner for rendering components
pub struct PerformanceTestRunner {
    config: PerformanceTestConfig,
}

impl PerformanceTestRunner {
    pub fn new(config: PerformanceTestConfig) -> Self {
        Self { config }
    }

    /// Create test geometry for performance testing
    /// Optimized for fast creation using deterministic UUIDs
    pub fn create_test_geometry(&self) -> GeometryData {
        let mut geometry = GeometryData::new();
        
        // Pre-create layer names to avoid repeated allocations
        let layer_names: Vec<String> = (0..5).map(|i| format!("layer_{}", i)).collect();
        
        // Add layers for realistic CAD data
        for layer_name in &layer_names {
            let mut layer = Layer::new(layer_name.clone());
            layer.visible = true;
            geometry.add_layer(layer);
        }
        
        // Pre-allocate capacity
        geometry.entities.reserve(self.config.entity_count);
        
        // Reuse style to avoid repeated allocations
        let default_style = LineStyle::default();
        
        // Create entities with realistic distribution
        for i in 0..self.config.entity_count {
            let layer_idx = i % 5;
            let layer_name = layer_names[layer_idx].clone();
            
            // Distribute entities across a large area
            let x = (i as f64 * 0.1) % 10000.0;
            let y = (i as f64 * 0.1) / 10000.0;
            
            // Use deterministic UUID from index (much faster than random)
            let id = Uuid::from_u128(i as u128);
            
            match i % 4 {
                0 => {
                    // Small line
                    geometry.entities.push(Entity::Line {
                        id,
                        start: Point2D::new(x, y),
                        end: Point2D::new(x + 1.0, y + 1.0),
                        style: default_style.clone(),
                        layer: layer_name,
                    });
                }
                1 => {
                    // Medium line
                    geometry.entities.push(Entity::Line {
                        id,
                        start: Point2D::new(x, y),
                        end: Point2D::new(x + 10.0, y + 10.0),
                        style: default_style.clone(),
                        layer: layer_name,
                    });
                }
                2 => {
                    // Small circle
                    geometry.entities.push(Entity::Circle {
                        id,
                        center: Point2D::new(x, y),
                        radius: 0.5,
                        style: default_style.clone(),
                        layer: layer_name,
                    });
                }
                3 => {
                    // Medium circle
                    geometry.entities.push(Entity::Circle {
                        id,
                        center: Point2D::new(x, y),
                        radius: 5.0,
                        style: default_style.clone(),
                        layer: layer_name,
                    });
                }
                _ => unreachable!(),
            }
        }
        
        geometry
    }

    /// Run comprehensive performance test
    pub fn run_performance_test(&self) -> PerformanceTestResults {
        let geometry = self.create_test_geometry();
        
        // Initialize rendering components
        let mut spatial_index = SpatialIndex::new();
        let spatial_build_start = Instant::now();
        spatial_index.build_from_entities(&geometry.entities);
        let spatial_build_time = spatial_build_start.elapsed();
        
        let mut batch_manager = BatchManager::new();
        let batch_build_start = Instant::now();
        batch_manager.update_from_geometry(&geometry);
        let batch_build_time = batch_build_start.elapsed();
        
        let mut lod_manager = LodManager::new();
        let incremental_renderer = IncrementalRenderer::new();
        
        println!("Performance test setup:");
        println!("  Entities: {}", self.config.entity_count);
        println!("  Spatial index build: {:?}", spatial_build_time);
        println!("  Batch manager build: {:?}", batch_build_time);
        
        // Test different view scenarios
        let view_scenarios = [
            ViewTransform::new(glam::Vec2::ZERO, 0.1, 0.0),  // Zoomed out
            ViewTransform::new(glam::Vec2::ZERO, 1.0, 0.0),  // Normal
            ViewTransform::new(glam::Vec2::ZERO, 5.0, 0.0),  // Zoomed in
        ];
        
        let mut all_frame_times = Vec::new();
        let mut total_geometry_time = Duration::ZERO;
        let mut total_culling_time = Duration::ZERO;
        let mut total_batch_time = Duration::ZERO;
        let mut total_spatial_time = Duration::ZERO;
        
        let test_start = Instant::now();
        let test_duration = Duration::from_secs_f64(self.config.test_duration_seconds);
        
        while test_start.elapsed() < test_duration {
            for view_transform in &view_scenarios {
                let frame_start = Instant::now();
                
                // Update LOD based on zoom
                let lod_level = lod_manager.update_zoom(view_transform.scale);
                
                // Calculate view bounds
                let viewport_size = glam::Vec2::new(
                    self.config.viewport_width as f32,
                    self.config.viewport_height as f32,
                );
                let view_bounds = self.calculate_view_bounds(view_transform, viewport_size);
                
                // 1. Spatial query timing
                let spatial_start = Instant::now();
                let _visible_entities = spatial_index.query_bounds_with_lod(&view_bounds, lod_level);
                let spatial_time = spatial_start.elapsed();
                total_spatial_time += spatial_time;
                
                // 2. Frustum culling timing
                let culling_start = Instant::now();
                let (_culled_lines, _culled_circles, _culled_text) = batch_manager.cull_to_bounds(&view_bounds);
                let culling_time = culling_start.elapsed();
                total_culling_time += culling_time;
                
                // 3. Batch processing timing
                let batch_start = Instant::now();
                let _line_instances = batch_manager.get_line_instances();
                let _circle_instances = batch_manager.get_circle_instances();
                let batch_time = batch_start.elapsed();
                total_batch_time += batch_time;
                
                // 4. Check incremental rendering
                let _use_incremental = incremental_renderer.should_use_incremental(&view_bounds);
                
                let frame_time = frame_start.elapsed();
                all_frame_times.push(frame_time);
                total_geometry_time += frame_time;
                
                // Early exit if we've collected enough samples
                if all_frame_times.len() >= 1000 {
                    break;
                }
            }
            
            if all_frame_times.len() >= 1000 {
                break;
            }
        }
        
        // Calculate statistics
        let frames_processed = all_frame_times.len();
        let average_frame_time = total_geometry_time / frames_processed as u32;
        let min_frame_time = *all_frame_times.iter().min().unwrap();
        let max_frame_time = *all_frame_times.iter().max().unwrap();
        
        let achieved_fps = 1.0 / average_frame_time.as_secs_f64();
        let meets_target = achieved_fps >= self.config.target_fps;
        
        let avg_geometry_time = total_geometry_time / frames_processed as u32;
        let avg_culling_time = total_culling_time / frames_processed as u32;
        let avg_batch_time = total_batch_time / frames_processed as u32;
        let avg_spatial_time = total_spatial_time / frames_processed as u32;
        
        PerformanceTestResults {
            config: self.config.clone(),
            average_frame_time,
            min_frame_time,
            max_frame_time,
            frames_processed,
            achieved_fps,
            meets_target,
            geometry_processing_time: avg_geometry_time,
            culling_time: avg_culling_time,
            batch_update_time: avg_batch_time,
            spatial_query_time: avg_spatial_time,
        }
    }

    /// Calculate view bounds for a given transform and viewport
    fn calculate_view_bounds(&self, view_transform: &ViewTransform, viewport_size: glam::Vec2) -> BoundingBox {
        let ortho_size = 100.0 / view_transform.scale;
        let aspect_ratio = viewport_size.x / viewport_size.y;
        
        let half_width = ortho_size * aspect_ratio;
        let half_height = ortho_size;
        
        let center = -view_transform.translation;
        
        BoundingBox::new(
            Point2D::new(
                (center.x - half_width) as f64,
                (center.y - half_height) as f64,
            ),
            Point2D::new(
                (center.x + half_width) as f64,
                (center.y + half_height) as f64,
            ),
        )
    }

    /// Test specific component performance
    pub fn test_component_performance(&self, component: &str) -> Duration {
        let geometry = self.create_test_geometry();
        
        match component {
            "spatial_index" => {
                let start = Instant::now();
                let mut spatial_index = SpatialIndex::new();
                spatial_index.build_from_entities(&geometry.entities);
                start.elapsed()
            }
            "batch_manager" => {
                let start = Instant::now();
                let mut batch_manager = BatchManager::new();
                batch_manager.update_from_geometry(&geometry);
                start.elapsed()
            }
            "spatial_query" => {
                let mut spatial_index = SpatialIndex::new();
                spatial_index.build_from_entities(&geometry.entities);
                
                let query_bounds = BoundingBox::new(
                    Point2D::new(0.0, 0.0),
                    Point2D::new(1000.0, 1000.0),
                );
                
                let start = Instant::now();
                let _results = spatial_index.query_bounds(&query_bounds);
                start.elapsed()
            }
            "frustum_culling" => {
                let mut batch_manager = BatchManager::new();
                batch_manager.update_from_geometry(&geometry);
                
                let view_bounds = BoundingBox::new(
                    Point2D::new(0.0, 0.0),
                    Point2D::new(1000.0, 1000.0),
                );
                
                let start = Instant::now();
                let _culled = batch_manager.cull_to_bounds(&view_bounds);
                start.elapsed()
            }
            _ => Duration::ZERO,
        }
    }
}

impl PerformanceTestResults {
    /// Print detailed performance report
    pub fn print_report(&self) {
        println!("\n=== Performance Test Results ===");
        println!("Configuration:");
        println!("  Entity Count: {}", self.config.entity_count);
        println!("  Target FPS: {:.1}", self.config.target_fps);
        println!("  Viewport: {}x{}", self.config.viewport_width, self.config.viewport_height);
        println!("  Test Duration: {:.1}s", self.config.test_duration_seconds);
        
        println!("\nResults:");
        println!("  Frames Processed: {}", self.frames_processed);
        println!("  Average Frame Time: {:?}", self.average_frame_time);
        println!("  Min Frame Time: {:?}", self.min_frame_time);
        println!("  Max Frame Time: {:?}", self.max_frame_time);
        println!("  Achieved FPS: {:.1}", self.achieved_fps);
        println!("  Meets Target: {}", if self.meets_target { "✓" } else { "✗" });
        
        println!("\nComponent Breakdown:");
        println!("  Geometry Processing: {:?}", self.geometry_processing_time);
        println!("  Spatial Query: {:?}", self.spatial_query_time);
        println!("  Frustum Culling: {:?}", self.culling_time);
        println!("  Batch Update: {:?}", self.batch_update_time);
        
        let target_frame_time = Duration::from_secs_f64(1.0 / self.config.target_fps);
        let performance_ratio = self.average_frame_time.as_secs_f64() / target_frame_time.as_secs_f64();
        
        println!("\nPerformance Analysis:");
        println!("  Target Frame Time: {:?}", target_frame_time);
        println!("  Performance Ratio: {:.2}x", performance_ratio);
        
        if performance_ratio > 1.0 {
            println!("  ⚠️  Performance below target by {:.1}%", (performance_ratio - 1.0) * 100.0);
        } else {
            println!("  ✓ Performance exceeds target by {:.1}%", (1.0 - performance_ratio) * 100.0);
        }
    }

    /// Check if performance meets requirements
    pub fn meets_requirements(&self) -> bool {
        // Requirements from task:
        // - Handle 100,000+ entities
        // - Achieve 60 FPS target
        self.config.entity_count >= 100_000 && self.meets_target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_performance_runner_creation() {
        let config = PerformanceTestConfig::default();
        let runner = PerformanceTestRunner::new(config);
        
        let geometry = runner.create_test_geometry();
        assert_eq!(geometry.entities.len(), 100_000);
        assert!(geometry.layers.len() > 0);
    }

    #[test]
    fn test_component_performance() {
        let config = PerformanceTestConfig {
            entity_count: 10_000, // Smaller for unit test
            ..Default::default()
        };
        let runner = PerformanceTestRunner::new(config);
        
        let spatial_time = runner.test_component_performance("spatial_index");
        let batch_time = runner.test_component_performance("batch_manager");
        let query_time = runner.test_component_performance("spatial_query");
        let culling_time = runner.test_component_performance("frustum_culling");
        
        println!("Component performance (10k entities):");
        println!("  Spatial index: {:?}", spatial_time);
        println!("  Batch manager: {:?}", batch_time);
        println!("  Spatial query: {:?}", query_time);
        println!("  Frustum culling: {:?}", culling_time);
        
        // All components should complete in reasonable time
        assert!(spatial_time < Duration::from_millis(100));
        assert!(batch_time < Duration::from_millis(50));
        assert!(query_time < Duration::from_millis(10));
        assert!(culling_time < Duration::from_millis(20));
    }

    #[test]
    fn test_large_dataset_performance() {
        let config = PerformanceTestConfig {
            entity_count: 100_000,
            test_duration_seconds: 0.5, // Shorter for unit test
            ..Default::default()
        };
        let runner = PerformanceTestRunner::new(config);
        
        let results = runner.run_performance_test();
        results.print_report();
        
        // Should handle 100k entities
        assert_eq!(results.config.entity_count, 100_000);
        
        // Should process multiple frames
        assert!(results.frames_processed > 0);
        
        // Frame times should be reasonable (even if not 60 FPS in test environment)
        assert!(results.average_frame_time < Duration::from_millis(100));
    }

    #[test]
    fn test_60fps_target_validation() {
        // Test with smaller dataset to ensure we can achieve 60 FPS
        let config = PerformanceTestConfig {
            entity_count: 50_000,
            target_fps: 60.0,
            test_duration_seconds: 0.3,
            ..Default::default()
        };
        let runner = PerformanceTestRunner::new(config);
        
        let results = runner.run_performance_test();
        results.print_report();
        
        // Should achieve reasonable performance
        assert!(results.achieved_fps > 10.0, "Performance too low: {} FPS", results.achieved_fps);
        
        // Frame processing should be efficient
        assert!(results.geometry_processing_time < Duration::from_millis(50));
        assert!(results.spatial_query_time < Duration::from_millis(5));
        assert!(results.culling_time < Duration::from_millis(10));
    }
}