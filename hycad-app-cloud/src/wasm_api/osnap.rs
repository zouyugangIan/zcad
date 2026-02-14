use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn find_snap_point(app: &CloudApp, world_x: f64, world_y: f64) -> JsValue {
    let cursor = hycad_core_types::Point2D::new(world_x, world_y);
    let geometry = app.scene.get_geometry();
    let scale = app.app_state.get_view_transform().scale;

    match app.snap_manager.find_snap_point(cursor, &geometry, scale) {
        Some(snap) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "found": true,
            "x": snap.point.x,
            "y": snap.point.y,
            "type": snap.snap_type.display_name(),
            "symbol": snap.snap_type.marker_symbol(),
            "distance": snap.distance,
            "layer": snap.layer
        }))
        .unwrap(),
        None => serde_wasm_bindgen::to_value(&serde_json::json!({
            "found": false
        }))
        .unwrap(),
    }
}

#[wasm_bindgen]
pub fn toggle_snap(app: &mut CloudApp) -> bool {
    app.snap_manager.enabled = !app.snap_manager.enabled;
    app.snap_manager.enabled
}

#[wasm_bindgen]
pub fn is_snap_enabled(app: &CloudApp) -> bool {
    app.snap_manager.enabled
}

#[wasm_bindgen]
pub fn toggle_snap_mode(app: &mut CloudApp, mode: &str) -> bool {
    app.snap_manager.toggle_mode(mode)
}

#[wasm_bindgen]
pub fn enable_all_snaps(app: &mut CloudApp) {
    app.snap_manager.enable_all();
}

#[wasm_bindgen]
pub fn disable_all_snaps(app: &mut CloudApp) {
    app.snap_manager.disable_all();
}

#[wasm_bindgen]
pub fn get_snap_settings(app: &CloudApp) -> JsValue {
    let modes = &app.snap_manager.modes;
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "enabled": app.snap_manager.enabled,
        "aperture": app.snap_manager.aperture_pixels,
        "modes": {
            "endpoint": modes.endpoint,
            "midpoint": modes.midpoint,
            "center": modes.center,
            "intersection": modes.intersection,
            "perpendicular": modes.perpendicular,
            "tangent": modes.tangent,
            "nearest": modes.nearest,
            "quadrant": modes.quadrant,
            "node": modes.node
        }
    }))
    .unwrap()
}

#[wasm_bindgen]
pub fn set_snap_aperture(app: &mut CloudApp, pixels: f64) {
    app.snap_manager.aperture_pixels = pixels.clamp(3.0, 50.0);
}
