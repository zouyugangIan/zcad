use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn execute_line_command(
    app: &mut CloudApp,
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_line_command(start_x, start_y, end_x, end_y, layer)
}

#[wasm_bindgen]
pub fn execute_circle_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_circle_command(center_x, center_y, radius, layer)
}

#[wasm_bindgen]
pub fn execute_arc_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_arc_command(center_x, center_y, radius, start_angle, end_angle, layer)
}

#[wasm_bindgen]
pub fn update_preview(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> Result<(), JsValue> {
    app.update_preview(screen_x, screen_y)
}

#[wasm_bindgen]
pub fn clear_preview(app: &mut CloudApp) -> Result<(), JsValue> {
    app.clear_preview()
}

#[wasm_bindgen]
pub fn execute_rectangle_command(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_rectangle_command(x1, y1, x2, y2, layer)
}

#[wasm_bindgen]
pub fn execute_polyline_command(
    app: &mut CloudApp,
    points_json: &str,
    closed: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_polyline_command(points_json, closed, layer)
}

#[wasm_bindgen]
pub fn execute_point_command(
    app: &mut CloudApp,
    x: f64,
    y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_point_command(x, y, layer)
}

#[wasm_bindgen]
pub fn execute_hatch_command(
    app: &mut CloudApp,
    boundary_points_json: &str,
    pattern_name: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    app.execute_hatch_command(boundary_points_json, pattern_name, solid, layer)
}

#[wasm_bindgen]
pub fn execute_hatch_from_selection(
    app: &mut CloudApp,
    pattern_name: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> JsValue {
    app.execute_hatch_from_selection(pattern_name, solid, layer)
}
