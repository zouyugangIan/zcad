//! OSNAP uses the same document, modes and point grammar as editing.
use crate::{CloudApp, cloud_app::runtime};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn find_snap_point(app: &mut CloudApp, x: f64, y: f64) -> JsValue {
    app.drafting_cursor(x, y, false, None, None)
}

#[wasm_bindgen]
impl CloudApp {
    pub fn drafting_cursor(
        &mut self,
        x: f64,
        y: f64,
        shift: bool,
        base_x: Option<f64>,
        base_y: Option<f64>,
    ) -> JsValue {
        use hycad_runtime::geom::Vec2;
        let base = base_x.zip(base_y).map(|(x, y)| Vec2::new(x, y));
        runtime::js(&self.runtime.drafting_cursor(
            Vec2::new(x, y),
            runtime::cursor_time(),
            shift,
            base,
        ))
    }

    pub fn reset_tracking(&mut self) {
        self.runtime.reset_tracking();
    }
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
