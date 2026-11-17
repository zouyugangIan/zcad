use hycad_runtime::{CadRuntime, geom::Vec2};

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
