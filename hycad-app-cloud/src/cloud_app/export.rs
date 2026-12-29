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
    if format.eq_ignore_ascii_case("pdf") {
        let bytes = app.plot_preview("", true)?.pdf();
        return app.export_manager.download_file(
            &bytes,
            filename.as_deref().unwrap_or("layout.pdf"),
            "application/pdf",
        );
    }
    let options = ExportOptions {
        format: format.to_string(),
        filename,
        ..Default::default()
    };

    app.export_manager
        .export_geometry(app.geometry(), options)
        .await
}

pub fn get_export_formats(app: &CloudApp) -> Vec<String> {
    let mut formats = vec!["dxf".to_owned()];
    formats.extend(app.export_manager.get_supported_format_keys());
    formats
}

#[wasm_bindgen]
pub struct PlotPreview(hycad_runtime::SheetPlot);

#[wasm_bindgen]
impl PlotPreview {
    pub fn units_per_mm(&self) -> f64 {
        self.0.units_per_mm()
    }
    pub fn svg(&self) -> String {
        self.0.preview()
    }
    pub fn pdf(&self) -> Vec<u8> {
        self.0.pdf()
    }
}

#[wasm_bindgen]
impl CloudApp {
    pub fn plot_model(&self, options: JsValue) -> Result<PlotPreview, JsValue> {
        let settings = serde_wasm_bindgen::from_value(options)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.runtime
            .plot_model(&settings)
            .map(PlotPreview)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn plot_preview(&self, paper: &str, landscape: bool) -> Result<PlotPreview, JsValue> {
        self.runtime
            .plot(paper, landscape)
            .map(PlotPreview)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
