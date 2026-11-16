//! OSNAP uses the same document, modes and point grammar as editing.
use crate::{CloudApp, cloud_app::runtime};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn find_snap_point(app: &mut CloudApp, x: f64, y: f64) -> JsValue {
    if let Err(e) = runtime::prepare(app) {
        return runtime::error(format!("{e:?}"));
    }
    let cursor = hycad_runtime::geom::Vec2::new(x, y);
    let now = js_sys::Date::now() / 1000.0;
    let result = app.runtime.cursor(cursor, now, false);
    let name = result.snap.as_ref().map(|snap| snap.name);
    runtime::js(&serde_json::json!({
        "found":result.snap.is_some(), "x":result.point.x, "y":result.point.y,
        "snap_type":name, "type":name, "distance":result.point.dist(cursor),
        "constrained":result.point != cursor,
    }))
}
#[wasm_bindgen]
pub fn toggle_snap(app: &mut CloudApp) -> bool {
    app.runtime.toggle_snap()
}
#[wasm_bindgen]
pub fn is_snap_enabled(app: &CloudApp) -> bool {
    app.runtime.snap_enabled()
}
#[wasm_bindgen]
pub fn toggle_snap_mode(app: &mut CloudApp, mode: &str) -> bool {
    app.runtime.toggle_snap_mode(mode)
}
#[wasm_bindgen]
pub fn enable_all_snaps(app: &mut CloudApp) {
    app.runtime.all_snaps(true);
}
#[wasm_bindgen]
pub fn disable_all_snaps(app: &mut CloudApp) {
    app.runtime.all_snaps(false);
}
#[wasm_bindgen]
pub fn get_snap_settings(app: &CloudApp) -> JsValue {
    runtime::js(&app.runtime.snap_settings())
}
#[wasm_bindgen]
pub fn set_snap_aperture(app: &mut CloudApp, pixels: f64) {
    app.runtime.set_snap_aperture(pixels);
}
