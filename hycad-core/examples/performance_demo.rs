use hycad_core::performance_tests::{PerformanceTestConfig, PerformanceTestRunner};

fn main() {
    println!("=== Hy-CAD Rendering Performance Demo ===\n");

    // Test with different entity counts to demonstrate scalability
    let test_configs = [
        PerformanceTestConfig {
            entity_count: 10_000,
            target_fps: 60.0,
            test_duration_seconds: 0.5,
            ..Default::default()
        },
        PerformanceTestConfig {
            entity_count: 50_000,
            target_fps: 60.0,
            test_duration_seconds: 0.5,
            ..Default::default()
        },
        PerformanceTestConfig {
            entity_count: 100_000,
            target_fps: 60.0,
            test_duration_seconds: 0.5,
            ..Default::default()
        },
    ];

    for (i, config) in test_configs.iter().enumerate() {
        println!("--- Test {} ---", i + 1);
        let runner = PerformanceTestRunner::new(config.clone());
        let results = runner.run_performance_test();
        results.print_report();

        if results.meets_requirements() {
            println!("✅ PASSED: Meets performance requirements");
        } else {
            println!("❌ FAILED: Does not meet performance requirements");
        }

        println!();
    }

    // Test individual components
    println!("=== Component Performance Tests ===\n");
    let runner = PerformanceTestRunner::new(PerformanceTestConfig {
        entity_count: 100_000,
        ..Default::default()
    });

    let components = [
        "spatial_index",
        "batch_manager",
        "spatial_query",
        "frustum_culling",
    ];

    for component in &components {
        let duration = runner.test_component_performance(component);
        println!("{}: {:?}", component, duration);
    }

    println!("\n=== Performance Demo Complete ===");
}
