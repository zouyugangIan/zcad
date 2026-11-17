use crate::CloudApp;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn undo(app: &mut CloudApp) -> Result<bool, JsValue> {
    app.undo()
}

#[wasm_bindgen]
pub fn redo(app: &mut CloudApp) -> Result<bool, JsValue> {
    app.redo()
}

#[wasm_bindgen]
pub fn can_undo(app: &CloudApp) -> bool {
    app.can_undo()
}

#[wasm_bindgen]
pub fn can_redo(app: &CloudApp) -> bool {
    app.can_redo()
}

#[wasm_bindgen]
pub fn get_undo_description(app: &CloudApp) -> Option<String> {
    app.get_undo_description()
}

#[wasm_bindgen]
pub fn get_redo_description(app: &CloudApp) -> Option<String> {
    app.get_redo_description()
}

#[wasm_bindgen]
pub fn toggle_lineweight_display(app: &mut CloudApp) -> bool {
    app.toggle_lineweight_display()
}

#[wasm_bindgen]
pub fn set_lineweight_scale(app: &mut CloudApp, scale: f32) {
    app.set_lineweight_scale(scale)
}

#[wasm_bindgen]
pub fn get_lineweight_settings(app: &CloudApp) -> JsValue {
    app.get_lineweight_settings()
}

#[wasm_bindgen]
pub fn is_lineweight_display_enabled(app: &CloudApp) -> bool {
    app.is_lineweight_display_enabled()
}

#[wasm_bindgen]
pub fn get_lineweight_scale(app: &CloudApp) -> f32 {
    app.get_lineweight_scale()
}

#[wasm_bindgen]
pub fn set_selection_overlay_enabled(app: &mut CloudApp, enabled: bool) -> bool {
    app.set_selection_overlay_enabled(enabled)
}

#[wasm_bindgen]
pub fn is_selection_overlay_enabled(app: &CloudApp) -> bool {
    app.is_selection_overlay_enabled()
}

#[wasm_bindgen]
pub fn get_renderer_backend(app: &CloudApp) -> String {
    app.get_renderer_backend()
}

#[wasm_bindgen]
pub fn set_text_overflow_clip_enabled(app: &mut CloudApp, enabled: bool) -> bool {
    app.set_text_overflow_clip_enabled(enabled)
}

#[wasm_bindgen]
pub fn is_text_overflow_clip_enabled(app: &CloudApp) -> bool {
    app.is_text_overflow_clip_enabled()
}

#[wasm_bindgen]
pub fn load_runtime_font_data(
    app: &mut CloudApp,
    font_data: js_sys::Uint8Array,
    family_name: &str,
) -> bool {
    app.load_runtime_font_data(&font_data.to_vec(), family_name)
}

#[wasm_bindgen]
pub fn parse_command(app: &mut CloudApp, input: &str) -> JsValue {
    app.parse_command(input)
}

#[wasm_bindgen]
pub fn get_command_prompt(app: &CloudApp) -> String {
    app.get_command_prompt()
}

#[wasm_bindgen]
pub fn is_command_in_progress(app: &CloudApp) -> bool {
    app.is_command_in_progress()
}

#[wasm_bindgen]
pub fn cancel_command(app: &mut CloudApp) {
    app.cancel_command()
}

#[wasm_bindgen]
pub fn set_command_layer(app: &mut CloudApp, layer: String) -> Result<(), JsValue> {
    app.set_command_layer(layer)
}

#[wasm_bindgen]
pub fn get_command_layer(app: &CloudApp) -> String {
    app.get_command_layer()
}

#[wasm_bindgen]
pub fn get_feedback_state(app: &CloudApp) -> JsValue {
    app.get_feedback_state()
}

#[wasm_bindgen]
pub fn get_feedback_messages(app: &CloudApp, count: usize) -> JsValue {
    app.get_feedback_messages(count)
}

#[wasm_bindgen]
pub fn clear_feedback_messages(app: &mut CloudApp) {
    app.clear_feedback_messages()
}

#[wasm_bindgen]
pub fn get_command_history(app: &CloudApp, count: usize) -> JsValue {
    app.get_command_history(count)
}

#[wasm_bindgen]
pub fn history_previous(app: &mut CloudApp) -> Option<String> {
    app.history_previous()
}

#[wasm_bindgen]
pub fn history_next(app: &mut CloudApp) -> Option<String> {
    app.history_next()
}

#[wasm_bindgen]
pub fn feedback_info(app: &mut CloudApp, message: String) {
    app.feedback_info(message)
}

#[wasm_bindgen]
pub fn feedback_success(app: &mut CloudApp, message: String) {
    app.feedback_success(message)
}

#[wasm_bindgen]
pub fn feedback_warning(app: &mut CloudApp, message: String) {
    app.feedback_warning(message)
}

#[wasm_bindgen]
pub fn feedback_error(app: &mut CloudApp, message: String) {
    app.feedback_error(message)
}

#[wasm_bindgen]
pub fn set_verbose_feedback(app: &mut CloudApp, verbose: bool) {
    app.set_verbose_feedback(verbose)
}

#[wasm_bindgen]
pub fn handle_command_click(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    app.handle_command_click(screen_x, screen_y)
}

#[wasm_bindgen]
pub fn start_command(app: &mut CloudApp, command_name: &str) -> JsValue {
    app.start_command(command_name)
}

#[wasm_bindgen]
pub fn get_command_state(app: &CloudApp) -> JsValue {
    app.get_command_state()
}
