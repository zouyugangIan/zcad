use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn handle_responsive_change(app: &mut CloudApp) -> Result<(), JsValue> {
    app.handle_responsive_change()
}

#[wasm_bindgen]
pub fn handle_error(app: &mut CloudApp, error_type: &str, message: &str) -> Result<(), JsValue> {
    app.handle_error(error_type, message)
}

#[wasm_bindgen]
pub fn get_responsive_info(app: &CloudApp) -> String {
    app.get_responsive_info()
}

#[wasm_bindgen]
pub fn update_layer_color(
    app: &mut CloudApp,
    layer_name: String,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
) -> Result<(), JsValue> {
    app.update_layer_color(layer_name, r, g, b, a)
}

#[wasm_bindgen]
pub fn get_bundle_analysis(app: &CloudApp) -> String {
    app.get_bundle_analysis()
}

#[wasm_bindgen]
pub fn optimize_performance(app: &CloudApp) {
    app.optimize_performance();
}

#[wasm_bindgen]
pub fn get_layers(app: &CloudApp) -> JsValue {
    app.get_layers()
}

#[wasm_bindgen]
pub fn toggle_layer_visibility(app: &mut CloudApp, layer_name: String) -> Result<(), JsValue> {
    app.toggle_layer_visibility(layer_name)
}

#[wasm_bindgen]
pub fn toggle_layer_lock(app: &mut CloudApp, layer_name: String) -> Result<(), JsValue> {
    app.toggle_layer_lock(layer_name)
}

#[wasm_bindgen]
pub fn get_layer_entities(app: &CloudApp, layer_name: String) -> JsValue {
    app.get_layer_entities(layer_name)
}

#[wasm_bindgen]
pub fn update_layer_lineweight(
    app: &mut CloudApp,
    layer_name: String,
    dxf_value: i16,
) -> Result<(), JsValue> {
    app.update_layer_lineweight(layer_name, dxf_value)
}
