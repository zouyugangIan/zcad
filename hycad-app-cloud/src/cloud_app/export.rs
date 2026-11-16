use crate::{CloudApp, ExportOptions};
use wasm_bindgen::prelude::*;

pub async fn export_geometry(
    app: &mut CloudApp,
    format: &str,
    filename: Option<String>,
) -> Result<(), JsValue> {
    if format.trim().eq_ignore_ascii_case("dxf") {
        let bytes = app
            .runtime
            .export_dxf()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        return app.export_manager.download_file(
            &bytes,
            filename.as_deref().unwrap_or("drawing.dxf"),
            "application/dxf",
        );
    }
    let options = ExportOptions {
        format: format.to_string(),
        filename,
        ..Default::default()
    };

    let geometry = app.scene.get_geometry();
    app.export_manager.export_geometry(&geometry, options).await
}

pub fn get_export_formats(app: &CloudApp) -> Vec<String> {
    let mut formats = vec!["dxf".to_owned()];
    formats.extend(app.export_manager.get_supported_format_keys());
    formats
}
