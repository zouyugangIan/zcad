use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn handle_left_click(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    app.handle_left_click(screen_x, screen_y)
}

#[wasm_bindgen]
pub fn select_entity_at_point(
    app: &mut CloudApp,
    world_x: f64,
    world_y: f64,
    modifier: &str,
    tolerance_px: Option<f64>,
) -> JsValue {
    app.select_entity_at_point(world_x, world_y, modifier, tolerance_px)
}

#[wasm_bindgen]
pub fn pick_entity_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> JsValue {
    app.pick_entity_at_point(world_x, world_y, tolerance_px)
}

#[wasm_bindgen]
pub fn box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
    modifier: &str,
) -> JsValue {
    app.box_select(x1, y1, x2, y2, mode, modifier)
}

#[wasm_bindgen]
pub fn preview_box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
) -> JsValue {
    app.preview_box_select(x1, y1, x2, y2, mode)
}

#[wasm_bindgen]
pub fn get_selection_preview_snapshot(app: &CloudApp) -> JsValue {
    app.get_selection_preview_snapshot()
}

#[wasm_bindgen]
pub fn set_preview_selection_ids(app: &mut CloudApp, ids: JsValue, mode: &str) -> JsValue {
    app.set_preview_selection_ids(ids, mode)
}

#[wasm_bindgen]
pub fn clear_preselect_highlights(app: &mut CloudApp) -> JsValue {
    app.clear_preselect_highlights()
}

#[wasm_bindgen]
pub fn clear_selection(app: &mut CloudApp) -> JsValue {
    app.clear_selection()
}

#[wasm_bindgen]
pub fn measure_distance(app: &CloudApp, x1: f64, y1: f64, x2: f64, y2: f64) -> JsValue {
    app.measure_distance(x1, y1, x2, y2)
}

#[wasm_bindgen]
pub fn get_selection(app: &CloudApp) -> JsValue {
    app.get_selection()
}
