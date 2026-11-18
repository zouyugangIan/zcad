use hycad_runtime::{CadRuntime, geom::Vec2};
use serde_json::json;

fn viewport(width: f64, height: f64) -> CadRuntime {
    let mut runtime = CadRuntime::new();
    runtime
        .set_viewport(width, height, Vec2::new(10.0, 20.0), 600.0, 0.0)
        .unwrap();
    runtime
}

#[test]
fn realtime_drag_uses_one_previous_view_and_no_document_history() {
    let mut runtime = viewport(800.0, 600.0);
    let original = runtime.view().unwrap();
    runtime.start("Z").unwrap();
    assert!(!runtime.realtime_zoom_active());
    runtime.text("").unwrap();
    assert!(runtime.realtime_zoom_active());

    runtime.realtime_zoom(-150.0).unwrap();
    runtime.realtime_zoom(-150.0).unwrap();
    assert!((runtime.view().unwrap().height - 300.0).abs() < 1e-9);
    assert!(!runtime.can_undo());
    runtime.text("").unwrap();
    assert!(!runtime.realtime_zoom_active());

    runtime.start("ZP").unwrap();
    assert_eq!(runtime.view().unwrap(), original);
    let no_previous = runtime.start("ZP").unwrap();
    assert!(
        no_previous
            .logs
            .iter()
            .any(|line| line.contains("No previous view"))
    );
}

#[test]
fn realtime_drag_has_equal_scale_at_different_backing_store_sizes() {
    let mut normal = viewport(800.0, 600.0);
    let mut hidpi = viewport(1600.0, 1200.0);
    for runtime in [&mut normal, &mut hidpi] {
        runtime.start("zoom.realtime").unwrap();
        assert!(runtime.realtime_zoom_active());
    }
    normal.realtime_zoom(-300.0).unwrap();
    hidpi.realtime_zoom(-600.0).unwrap();
    assert_eq!(normal.view().unwrap(), hidpi.view().unwrap());
    normal.realtime_zoom(300.0).unwrap();
    assert!((normal.view().unwrap().height - 600.0).abs() < 1e-9);
}

#[test]
fn cancelled_or_inactive_realtime_samples_do_not_change_the_view() {
    let mut runtime = viewport(800.0, 600.0);
    let original = runtime.view().unwrap();
    runtime.realtime_zoom(-300.0).unwrap();
    assert_eq!(runtime.view().unwrap(), original);
    runtime.start("Z").unwrap();
    runtime.text("").unwrap();
    runtime.realtime_zoom(-300.0).unwrap();
    runtime.cancel().unwrap();
    assert!(!runtime.realtime_zoom_active());
    let cancelled = runtime.view().unwrap();
    runtime.realtime_zoom(300.0).unwrap();
    runtime.realtime_zoom(f64::NAN).unwrap();
    assert_eq!(runtime.view().unwrap(), cancelled);
    assert!(!runtime.can_undo());
}

#[test]
fn anchored_wheel_burst_matches_ordered_samples_and_records_one_view() {
    let mut grouped = viewport(800.0, 600.0);
    let mut individual = viewport(800.0, 600.0);
    let original = grouped.view().unwrap();
    let samples = [
        [100.0, 200.0, -120.0],
        [600.0, 500.0, 60.0],
        [200.0, 300.0, -40.0],
    ];
    grouped.wheel_zoom(&samples[..2], Some(1)).unwrap();
    grouped.wheel_zoom(&samples[2..], Some(1)).unwrap();
    for sample in samples {
        let pixel = Vec2::new(sample[0], sample[1]);
        let anchor = individual.screen_to_world(pixel).unwrap();
        individual.wheel_zoom(&[sample], None).unwrap();
        assert!(individual.world_to_screen(anchor).unwrap().dist(pixel) < 1e-9);
    }
    assert_eq!(grouped.view().unwrap(), individual.view().unwrap());
    grouped.start("ZP").unwrap();
    assert_eq!(grouped.view().unwrap(), original);
    assert!(!grouped.can_undo());
}

#[test]
fn pan_and_window_are_screen_aligned_in_a_twisted_large_coordinate_view() {
    let mut runtime = viewport(800.0, 600.0);
    runtime
        .set_viewport(800., 600., Vec2::new(1e9, -1e9), 600., 0.7)
        .unwrap();
    let original = runtime.view().unwrap();
    let a = runtime.screen_to_world(Vec2::new(200., 150.)).unwrap();
    let b = runtime.screen_to_world(Vec2::new(600., 450.)).unwrap();
    runtime
        .execute("zoom.window", &json!({"p1": [a.x, a.y], "p2": [b.x, b.y]}))
        .unwrap();
    assert!((runtime.view().unwrap().height - 300.0).abs() < 1e-6);
    assert!(runtime.world_to_screen(a).unwrap().dist(Vec2::ZERO) < 1e-6);
    assert!(
        runtime
            .world_to_screen(b)
            .unwrap()
            .dist(Vec2::new(800.0, 600.0))
            < 1e-6
    );
    runtime.start("ZP").unwrap();
    assert_eq!(runtime.view().unwrap(), original);

    runtime.pan_pixels(30., -10., Some(2)).unwrap();
    runtime.pan_pixels(40., -20., Some(2)).unwrap();
    assert!(
        runtime
            .world_to_screen(original.center)
            .unwrap()
            .dist(Vec2::new(470., 270.))
            < 1e-6
    );
    runtime.start("ZP").unwrap();
    assert_eq!(runtime.view().unwrap(), original);
}
