//! Compatibility drawing exports. Every write is executed by the shared runtime.
use crate::CloudApp;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

fn draw(
    app: &mut CloudApp,
    command: &str,
    params: Value,
    layer: Option<String>,
) -> Result<(), JsValue> {
    if let Some(layer) = layer {
        app.runtime
            .set_layer(&layer)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
    }
    super::runtime::execute(app, command, &params)?;
    Ok(())
}

pub fn execute_line_command(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    draw(app, "line", json!({"points":[[x1,y1],[x2,y2]]}), layer)
}
pub fn execute_circle_command(
    app: &mut CloudApp,
    x: f64,
    y: f64,
    radius: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    draw(
        app,
        "circle",
        json!({"center":[x,y], "radius":radius}),
        layer,
    )
}
pub fn execute_arc_command(
    app: &mut CloudApp,
    x: f64,
    y: f64,
    radius: f64,
    start: f64,
    end: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    draw(
        app,
        "arc",
        json!({"center":[x,y], "radius":radius, "start":start.to_degrees(), "end":end.to_degrees()}),
        layer,
    )
}
pub fn execute_rectangle_command(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    draw(app, "rectang", json!({"p1":[x1,y1], "p2":[x2,y2]}), layer)
}
fn points(raw: &str) -> Result<Vec<hycad_core_types::Point2D>, JsValue> {
    let points: Vec<hycad_core_types::Point2D> =
        serde_json::from_str(raw).map_err(|e| JsValue::from_str(&e.to_string()))?;
    if points.len() > 1_000_000 || points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return Err(JsValue::from_str("Invalid point list"));
    }
    Ok(points)
}
pub fn execute_polyline_command(
    app: &mut CloudApp,
    raw: &str,
    closed: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    let vertices: Vec<_> = points(raw)?.iter().map(|p| [p.x, p.y]).collect();
    draw(
        app,
        "pline",
        json!({"vertices":vertices, "closed":closed}),
        layer,
    )
}
pub fn execute_point_command(
    app: &mut CloudApp,
    x: f64,
    y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    draw(app, "point", json!({"at":[x,y]}), layer)
}
pub fn execute_hatch_command(
    app: &mut CloudApp,
    raw: &str,
    pattern: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    let vertices: Vec<_> = points(raw)?
        .iter()
        .map(|p| hycad_runtime::geom::Vec2::new(p.x, p.y))
        .collect();
    let pattern = if solid {
        "SOLID"
    } else {
        pattern.as_deref().unwrap_or("ANSI31")
    };
    app.runtime
        .insert_hatch(&vertices, pattern, layer.as_deref())
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    super::runtime::sync(app)
}
pub fn execute_hatch_from_selection(
    app: &mut CloudApp,
    pattern: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> JsValue {
    if let Some(layer) = layer
        && let Err(e) = app.runtime.set_layer(&layer)
    {
        return super::runtime::error(e);
    }
    let pattern = if solid {
        "SOLID"
    } else {
        pattern.as_deref().unwrap_or("ANSI31")
    };
    super::runtime::execute_js(app, "hatch", &json!({"pattern":pattern}))
}
