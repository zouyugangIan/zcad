use crate::CloudApp;
use hycad_core_types::GeometryData;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub async fn export_geometry(
    app: &mut CloudApp,
    format: &str,
    filename: Option<String>,
) -> Result<(), JsValue> {
    app.export_geometry(format, filename).await
}

#[wasm_bindgen]
pub fn get_export_formats(app: &CloudApp) -> Vec<String> {
    app.get_export_formats()
}

#[wasm_bindgen]
pub fn parse_dxf_bytes_rkyv(file_data: Vec<u8>) -> Result<JsValue, JsValue> {
    let (bytes, geometry) =
        hycad_runtime::parse_snapshot(&file_data).map_err(|e| JsValue::from_str(&e.to_string()))?;
    parse_result(&bytes, &geometry)
}

#[wasm_bindgen]
pub fn parse_dwg_intermediate_rkyv(file_data: &[u8]) -> Result<JsValue, JsValue> {
    let parsed = hycad_runtime::parse_dwg_intermediate_snapshot(file_data)
        .map_err(|e| JsValue::from_str(&format!("DWG drawing mapping failed: {e}")))?;
    let result = parse_result(&parsed.bytes, &parsed.geometry)?;
    js_sys::Reflect::set(
        &result,
        &"mapping_report".into(),
        &serde_wasm_bindgen::to_value(&parsed.report)?,
    )?;
    Ok(result)
}

fn parse_result(bytes: &[u8], geometry: &GeometryData) -> Result<JsValue, JsValue> {
    let text_meta_bytes = geometry
        .serialize_text_metadata_snapshot()
        .map_err(|e| JsValue::from_str(&format!("Text metadata encode error: {}", e)))?;
    let text_meta = geometry.build_text_metadata_snapshot();

    let bounds = &geometry.bounds;
    let info = serde_json::json!({
        "entity_count": geometry.entities.len(),
        "layer_count": geometry.layers.len(),
        "text_metadata": {
            "total_texts": text_meta.total_texts,
            "style_variants": text_meta.style_table.len(),
            "shx_texts": text_meta.shx_texts,
        },
        "bounds": {
            "min": { "x": bounds.min.x, "y": bounds.min.y },
            "max": { "x": bounds.max.x, "y": bounds.max.y }
        }
    });

    let obj = js_sys::Object::new();
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("bytes"),
        &js_sys::Uint8Array::from(bytes),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("info"),
        &serde_wasm_bindgen::to_value(&info).unwrap(),
    )?;
    js_sys::Reflect::set(
        &obj,
        &JsValue::from_str("text_meta_bytes"),
        &js_sys::Uint8Array::from(text_meta_bytes.as_slice()),
    )?;
    Ok(obj.into())
}

#[wasm_bindgen]
pub fn parse_text_metadata_rkyv(data: js_sys::Uint8Array) -> Result<JsValue, JsValue> {
    let bytes = data.to_vec();
    let snapshot = GeometryData::deserialize_text_metadata_snapshot(&bytes)
        .map_err(|e| JsValue::from_str(&format!("Text metadata decode error: {}", e)))?;

    let info = serde_json::json!({
        "total_texts": snapshot.total_texts,
        "style_variants": snapshot.style_table.len(),
        "run_count": snapshot.runs.len(),
        "shx_texts": snapshot.shx_texts,
    });

    serde_wasm_bindgen::to_value(&info)
        .map_err(|e| JsValue::from_str(&format!("Text metadata JSON encode error: {}", e)))
}
