use crate::{detect_parallel_mode, CloudApp, ErrorSeverity, WebError};
use wasm_bindgen::prelude::*;

pub fn handle_responsive_change(app: &mut CloudApp) -> Result<(), JsValue> {
    app.responsive_design.apply_responsive_styles()?;

    let (width, height) = app.responsive_design.get_optimal_canvas_size()?;
    app.resize(width, height)?;

    let _layout = app.responsive_design.get_recommended_layout();
    Ok(())
}

pub fn handle_error(app: &mut CloudApp, error_type: &str, message: &str) -> Result<(), JsValue> {
    let web_error = WebError {
        error_type: error_type.to_string(),
        message: message.to_string(),
        stack_trace: None,
        timestamp: js_sys::Date::now() as u64,
        user_agent: web_sys::window()
            .and_then(|w| w.navigator().user_agent().ok())
            .unwrap_or_default(),
        url: web_sys::window()
            .and_then(|w| w.location().href().ok())
            .unwrap_or_default(),
        severity: ErrorSeverity::Error,
        context: std::collections::HashMap::new(),
        recovery_attempted: false,
    };

    app.error_handler.handle_error(web_error)
}

pub fn get_responsive_info(app: &CloudApp) -> String {
    serde_json::to_string(&serde_json::json!({
        "breakpoint": app.responsive_design.get_current_breakpoint(),
        "orientation": app.responsive_design.get_orientation(),
        "is_mobile": app.responsive_design.is_mobile(),
        "is_tablet": app.responsive_design.is_tablet(),
        "is_desktop": app.responsive_design.is_desktop(),
        "layout": format!("{:?}", app.responsive_design.get_recommended_layout())
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

pub fn get_parallel_mode(_app: &CloudApp) -> String {
    format!("{:?}", detect_parallel_mode())
}
