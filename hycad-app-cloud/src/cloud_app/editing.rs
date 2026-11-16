//! Legacy edit exports translate arguments only. There is one command engine.
use crate::CloudApp;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

fn execute(app: &mut CloudApp, command: &str, params: Value) -> JsValue {
    super::runtime::execute_js(app, command, &params)
}

pub fn move_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    execute(app, "move", json!({"delta":[dx,dy]}))
}
pub fn copy_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    execute(app, "copy", json!({"delta":[dx,dy]}))
}
pub fn rotate_selection(app: &mut CloudApp, x: f64, y: f64, angle: f64) -> JsValue {
    execute(
        app,
        "rotate",
        json!({"base":[x,y], "angle":angle.to_degrees()}),
    )
}
pub fn scale_selection(app: &mut CloudApp, x: f64, y: f64, factor: f64) -> JsValue {
    execute(app, "scale", json!({"base":[x,y], "factor":factor}))
}
pub fn mirror_selection(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    copy: bool,
) -> JsValue {
    execute(
        app,
        "mirror",
        json!({"p1":[x1,y1], "p2":[x2,y2], "erase":!copy}),
    )
}
pub fn delete_selection(app: &mut CloudApp) -> JsValue {
    execute(app, "erase", json!({}))
}

fn handle(raw: &str) -> Result<hycad_runtime::doc::Handle, String> {
    raw.parse::<hycad_core_types::EntityId>()
        .ok()
        .and_then(hycad_runtime::handle)
        .ok_or_else(|| "Invalid document entity ID".into())
}

pub fn trim_selection(app: &mut CloudApp, edges: JsValue, x: f64, y: f64) -> JsValue {
    let edges: Vec<String> = match serde_wasm_bindgen::from_value(edges) {
        Ok(v) => v,
        Err(e) => return super::runtime::error(e),
    };
    let edges: Vec<_> = match edges
        .iter()
        .map(|id| handle(id).map(|h| h.hex()))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(v) => v,
        Err(e) => return super::runtime::error(e),
    };
    let Some(target) = app
        .runtime
        .selection()
        .first()
        .copied()
        .and_then(hycad_runtime::handle)
    else {
        return super::runtime::error("No trim target selected");
    };
    execute(
        app,
        "trim",
        json!({"handle":target.hex(), "edges":edges, "pick":[x,y]}),
    )
}
pub fn offset_selection(app: &mut CloudApp, distance: f64, x: f64, y: f64) -> JsValue {
    let Some(target) = app
        .runtime
        .selection()
        .first()
        .copied()
        .and_then(hycad_runtime::handle)
    else {
        return super::runtime::error("No offset target selected");
    };
    execute(
        app,
        "offset",
        json!({"handle":target.hex(), "distance":distance, "side":[x,y]}),
    )
}

fn corner_params(app: &CloudApp, a: &str, b: &str) -> Result<Value, String> {
    let (a, b) = (handle(a)?, handle(b)?);
    let doc = app.runtime.drawing().map_err(|e| e.to_string())?;
    let pick = |h| {
        doc.entity(h)
            .and_then(|e| e.kind.grips().first().copied())
            .ok_or_else(|| "Entity has no pick point".to_string())
    };
    let (p1, p2) = (pick(a)?, pick(b)?);
    Ok(json!({"h1":a.hex(), "h2":b.hex(), "p1":[p1.x,p1.y], "p2":[p2.x,p2.y]}))
}
pub fn fillet_entities(app: &mut CloudApp, a: String, b: String, radius: f64) -> JsValue {
    let mut params = match corner_params(app, &a, &b) {
        Ok(p) => p,
        Err(e) => return super::runtime::error(e),
    };
    params["radius"] = json!(radius);
    execute(app, "fillet", params)
}
pub fn chamfer_entities(app: &mut CloudApp, a: String, b: String, d1: f64, d2: f64) -> JsValue {
    let mut params = match corner_params(app, &a, &b) {
        Ok(p) => p,
        Err(e) => return super::runtime::error(e),
    };
    params["d1"] = json!(d1);
    params["d2"] = json!(d2);
    execute(app, "chamfer", params)
}
