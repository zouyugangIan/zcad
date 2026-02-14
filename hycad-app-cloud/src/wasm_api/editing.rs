use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn move_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    app.move_selection(dx, dy)
}

#[wasm_bindgen]
pub fn copy_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    app.copy_selection(dx, dy)
}

#[wasm_bindgen]
pub fn rotate_selection(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    angle_rad: f64,
) -> JsValue {
    app.rotate_selection(center_x, center_y, angle_rad)
}

#[wasm_bindgen]
pub fn scale_selection(app: &mut CloudApp, base_x: f64, base_y: f64, scale_factor: f64) -> JsValue {
    app.scale_selection(base_x, base_y, scale_factor)
}

#[wasm_bindgen]
pub fn mirror_selection(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    copy: bool,
) -> JsValue {
    app.mirror_selection(x1, y1, x2, y2, copy)
}

#[wasm_bindgen]
pub fn delete_selection(app: &mut CloudApp) -> JsValue {
    app.delete_selection()
}

#[wasm_bindgen]
pub fn trim_selection(
    app: &mut CloudApp,
    cutting_edges: JsValue,
    trim_x: f64,
    trim_y: f64,
) -> JsValue {
    app.trim_selection(cutting_edges, trim_x, trim_y)
}

#[wasm_bindgen]
pub fn offset_selection(app: &mut CloudApp, distance: f64, side_x: f64, side_y: f64) -> JsValue {
    app.offset_selection(distance, side_x, side_y)
}

#[wasm_bindgen]
pub fn fillet_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    radius: f64,
) -> JsValue {
    app.fillet_entities(entity1_id, entity2_id, radius)
}

#[wasm_bindgen]
pub fn chamfer_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    distance1: f64,
    distance2: f64,
) -> JsValue {
    app.chamfer_entities(entity1_id, entity2_id, distance1, distance2)
}
