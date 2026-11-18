use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn handle_wheel_event(app: &mut CloudApp, x: f64, y: f64, delta_y: f64) -> Result<(), JsValue> {
    app.handle_wheel_event(x, y, delta_y)
}

#[wasm_bindgen]
pub fn fit_view(app: &mut CloudApp) -> Result<(), JsValue> {
    app.fit_view()
}

#[wasm_bindgen]
pub fn fit_view_to_selection(app: &mut CloudApp) -> Result<(), JsValue> {
    app.fit_view_to_selection()
}

#[wasm_bindgen]
pub fn reset_view(app: &mut CloudApp) -> Result<(), JsValue> {
    app.reset_view()
}

#[wasm_bindgen]
pub fn pan(app: &mut CloudApp, dx: f64, dy: f64) -> Result<(), JsValue> {
    app.pan(dx, dy)
}

#[wasm_bindgen]
pub fn handle_double_click(app: &mut CloudApp, x: f64, y: f64) -> Result<(), JsValue> {
    app.handle_double_click(x, y)
}

#[wasm_bindgen]
pub fn zoom_extents(app: &mut CloudApp) -> Result<(), JsValue> {
    app.zoom_extents()
}

#[wasm_bindgen]
pub fn zoom_window(app: &mut CloudApp, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), JsValue> {
    app.zoom_window(x1, y1, x2, y2)
}

#[wasm_bindgen]
pub fn screen_to_world(app: &CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    let world_point = app.screen_point_to_world(screen_x, screen_y);
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "x": world_point.x,
        "y": world_point.y
    }))
    .unwrap()
}

#[wasm_bindgen]
pub fn world_to_screen(app: &CloudApp, world_x: f64, world_y: f64) -> JsValue {
    let (screen_x, screen_y) = app
        .runtime
        .world_to_screen(hycad_runtime::geom::Vec2::new(world_x, world_y))
        .map_or_else(
            |_| {
                app.app_state
                    .world_to_screen(hycad_core_types::Point2D::new(world_x, world_y))
            },
            |point| (point.x, point.y),
        );
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "x": screen_x,
        "y": screen_y
    }))
    .unwrap()
}

#[wasm_bindgen]
pub fn regen(app: &mut CloudApp) -> Result<(), JsValue> {
    app.regen()
}
