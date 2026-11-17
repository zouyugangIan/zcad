//! WASM host adapter. Domain state and command steps belong to hycad-runtime.
use crate::CloudApp;
use hycad_runtime::{CommandOutcome, ProjectionUpdate, geom};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

pub(crate) fn js(value: &impl Serialize) -> JsValue {
    match value.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true)) {
        Ok(value) => value,
        Err(error) => {
            let failure = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&failure, &"success".into(), &JsValue::FALSE);
            let _ = js_sys::Reflect::set(&failure, &"kind".into(), &"failed".into());
            let _ = js_sys::Reflect::set(&failure, &"message".into(), &error.to_string().into());
            failure.into()
        }
    }
}

pub(crate) fn error(error: impl std::fmt::Display) -> JsValue {
    js(
        &json!({"success":false, "kind":"failed", "message":error.to_string(), "error":error.to_string()}),
    )
}

pub(crate) fn prepare(app: &mut CloudApp) -> Result<(), JsValue> {
    let (w, h) = app.app_state.get_viewport_size();
    let view = app.app_state.get_view_transform();
    let center = app
        .app_state
        .screen_to_world(w as f64 / 2.0, h as f64 / 2.0);
    app.runtime
        .set_viewport(
            w as f64,
            h as f64,
            geom::Vec2::new(center.x, center.y),
            h.max(1) as f64 / view.scale.max(1e-12),
            view.rotation,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

pub(crate) fn sync(app: &mut CloudApp) -> Result<(), JsValue> {
    let mut geometry_changed = false;
    match app
        .runtime
        .take_projection()
        .map_err(|e| JsValue::from_str(&e.to_string()))?
    {
        Some(ProjectionUpdate::Replace(geometry)) => {
            geometry_changed = true;
            app.scene.update_geometry(geometry);
            // A full projection also services CADCraft's REGEN/touch request.
            // Reuse the explicit REGEN path to rebuild linetypes, spatial
            // indexing, incremental caches and GPU buffers, not just redraw.
            app.regen()?;
        }
        Some(ProjectionUpdate::Delta(delta)) => {
            geometry_changed =
                !delta.added.is_empty() || !delta.modified.is_empty() || !delta.removed.is_empty();
            if !geometry_changed {
                return sync_selection(app, false);
            }
            let empty = app.scene.geometry().entities.is_empty();
            app.scene.apply_delta(delta.clone());
            if let Some(renderer) = &mut app.renderer {
                if empty && !delta.added.is_empty() {
                    renderer.set_geometry(app.scene.get_geometry());
                } else {
                    renderer.update_geometry(delta);
                }
            }
        }
        None => {}
    }
    sync_selection(app, geometry_changed)
}

fn sync_selection(app: &mut CloudApp, geometry_changed: bool) -> Result<(), JsValue> {
    let selection = app.runtime.selection();
    let selection_changed = selection.len() != app.app_state.get_selected_entities().len()
        || selection
            .iter()
            .any(|id| !app.app_state.get_selected_entities().contains(id));
    if let Some(renderer) = &mut app.renderer {
        renderer.clear_preselect_highlights();
    }
    // View-only input must not scan or restyle the entire drawing every frame.
    if !geometry_changed && !selection_changed {
        return Ok(());
    }
    app.app_state
        .set_selected_entities(selection.iter().copied().collect());
    if let Some(renderer) = &mut app.renderer {
        let handles: std::collections::HashSet<_> = selection
            .into_iter()
            .filter_map(hycad_runtime::handle)
            .collect();
        let projected_ids: Vec<_> = app
            .scene
            .geometry()
            .entities
            .iter()
            .filter(|e| hycad_runtime::handle(e.id()).is_some_and(|h| handles.contains(&h)))
            .map(hycad_core_types::Entity::id)
            .collect();
        renderer.replace_selection_highlights(&projected_ids);
        renderer.clear_preselect_highlights();
        renderer.invalidate();
    }
    Ok(())
}

pub(crate) fn apply_view(app: &mut CloudApp) {
    if let Ok(view) = app.runtime.view() {
        let (_, height) = app.app_state.get_viewport_size();
        if view.height.is_finite() && view.height > 0.0 {
            let mut transform = app.app_state.get_view_transform();
            transform.scale = height.max(1) as f64 / view.height;
            let rotated = view.center.rotate(view.twist);
            transform.translation = hycad_core_types::Point2D::new(-rotated.x, -rotated.y);
            transform.rotation = view.twist;
            app.app_state.set_view_transform(transform);
        }
    }
}

pub(crate) fn view_command(
    app: &mut CloudApp,
    command: &str,
    params: &Value,
) -> Result<(), JsValue> {
    execute(app, command, params)?;
    apply_view(app);
    if let Some(renderer) = &mut app.renderer {
        renderer.invalidate_view();
    }
    Ok(())
}

pub(crate) fn finish(
    app: &mut CloudApp,
    outcome: hycad_runtime::Result<CommandOutcome>,
) -> JsValue {
    match outcome {
        Ok(outcome) => {
            if let Err(e) = sync(app) {
                return error(format!("Projection update failed: {e:?}"));
            }
            apply_view(app);
            js(&outcome)
        }
        Err(e) => {
            // A failed input may end the active command. Refresh selection and
            // display after rollback so the host never keeps a phantom session.
            let _ = sync(app);
            error(e)
        }
    }
}

pub(crate) fn execute(
    app: &mut CloudApp,
    command: &str,
    params: &Value,
) -> Result<CommandOutcome, JsValue> {
    prepare(app)?;
    let outcome = app
        .runtime
        .execute(command, params)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    sync(app)?;
    Ok(outcome)
}

pub(crate) fn execute_js(app: &mut CloudApp, command: &str, params: &Value) -> JsValue {
    if let Err(e) = prepare(app) {
        return error(format!("{e:?}"));
    }
    let outcome = app.runtime.execute(command, params);
    finish(app, outcome)
}

pub(crate) fn text(app: &mut CloudApp, input: &str) -> JsValue {
    if let Err(e) = prepare(app) {
        return error(format!("{e:?}"));
    }
    let outcome = app.runtime.text(input);
    finish(app, outcome)
}

pub(crate) fn start(app: &mut CloudApp, name: &str) -> JsValue {
    if let Err(e) = prepare(app) {
        return error(format!("{e:?}"));
    }
    let outcome = app.runtime.start(name);
    finish(app, outcome)
}

pub(crate) fn point(app: &mut CloudApp, x: f64, y: f64, shift: bool) -> JsValue {
    if let Err(e) = prepare(app) {
        return error(format!("{e:?}"));
    }
    let outcome = app.runtime.point(geom::Vec2::new(x, y), shift);
    finish(app, outcome)
}
