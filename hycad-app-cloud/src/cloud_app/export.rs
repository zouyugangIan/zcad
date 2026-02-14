use crate::{CloudApp, ExportOptions};
use wasm_bindgen::prelude::*;

pub async fn export_geometry(
    app: &mut CloudApp,
    format: &str,
    filename: Option<String>,
) -> Result<(), JsValue> {
    let options = ExportOptions {
        format: format.to_string(),
        filename,
        ..Default::default()
    };

    let geometry = app.scene.get_geometry();
    app.export_manager.export_geometry(&geometry, options).await
}

pub fn get_export_formats(app: &CloudApp) -> Vec<String> {
    app.export_manager.get_supported_format_keys()
}
