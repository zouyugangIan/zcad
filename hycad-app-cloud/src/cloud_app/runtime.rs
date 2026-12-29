//! WASM host adapter. Domain state and command steps belong to hycad-runtime.
use crate::CloudApp;
use hycad_runtime::{CommandOutcome, ProjectionUpdate, geom};
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

/// Both pointer sampling and click resolution need the same monotonic clock.
pub(crate) fn cursor_time() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.performance())
            .map_or_else(js_sys::Date::now, |p| p.now()) / 1000.
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }
}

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

pub(crate) fn sync(app: &mut CloudApp) -> Result<(), JsValue> {
    apply_view(app);
    let mut geometry_changed = false;
    match app
        .runtime
        .take_projection()
        .map_err(|e| JsValue::from_str(&e.to_string()))?
    {
        Some(ProjectionUpdate::Replace(geometry)) => {
            geometry_changed = true;
            app.set_geometry(geometry);
        }
        Some(ProjectionUpdate::Delta(delta)) => {
            geometry_changed =
                !delta.added.is_empty() || !delta.modified.is_empty() || !delta.removed.is_empty();
            if !geometry_changed {
                return sync_selection(app, false);
            }
            let reindex = !delta.added.is_empty() || !delta.removed.is_empty();
            if let Some(renderer) = &mut app.renderer {
                renderer.update_geometry(delta);
            } else {
                delta.apply_to(&mut app.pending_geometry);
            }
            if reindex {
                app.index_parts();
            }
        }
        Some(ProjectionUpdate::Layers(layers)) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.apply_layer_states(&layers);
            } else {
                for (name, visible, locked) in layers {
                    if let Some(l) = app.pending_geometry.layers.get_mut(&name) {
                        l.visible = visible;
                        l.locked = locked;
                    }
                }
            }
        }
        Some(ProjectionUpdate::Redraw) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.invalidate_view();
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
    let projected_ids = super::selection::display_ids(app, &selection);
    if let Some(renderer) = &mut app.renderer {
        renderer.replace_selection_highlights(&projected_ids);
    }
    Ok(())
}

pub(crate) fn apply_view(app: &mut CloudApp) {
    if let Ok(view) = app.runtime.view() {
        let (_, height) = app.app_state.get_viewport_size();
        if view.height.is_finite() && view.height > 0.0 {
            let scale = height.max(1) as f64 / view.height;
            let rotated = view.center.rotate(view.twist);
            let transform = hycad_core_types::ViewTransform::new(
                hycad_core_types::Point2D::new(-rotated.x, -rotated.y),
                scale,
                view.twist,
            );
            app.app_state.set_view_transform(transform);
            if let Some(renderer) = &mut app.renderer
                && let Ok(display) = app.runtime.display_view()
            {
                renderer.set_world_view(
                    glam::DVec2::new(display.center.x, display.center.y),
                    height.max(1) as f64 / display.height,
                    display.twist,
                );
            }
        }
    }
}

pub(crate) fn finish(
    app: &mut CloudApp,
    outcome: hycad_runtime::Result<CommandOutcome>,
) -> JsValue {
    app.clear_dimension_preview();
    match outcome {
        Ok(outcome) => {
            if let Err(e) = sync(app) {
                return error(format!("Projection update failed: {e:?}"));
            }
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

pub(crate) fn preview(
    app: &mut CloudApp,
    result: hycad_runtime::Result<Option<hycad_runtime::DimensionPreview>>,
) -> JsValue {
    let Ok(Some(preview)) = result else {
        app.clear_dimension_preview();
        return JsValue::NULL;
    };
    let replaced = super::selection::display_ids(app, &preview.replaced);
    if let Some(renderer) = &mut app.renderer {
        renderer.set_dimension_preview(preview.parts, &replaced);
    }
    js(&preview.readout)
}

pub(crate) fn execute(
    app: &mut CloudApp,
    command: &str,
    params: &Value,
) -> Result<CommandOutcome, JsValue> {
    let outcome = app
        .runtime
        .execute(command, params)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    sync(app)?;
    Ok(outcome)
}

pub(crate) fn execute_js(app: &mut CloudApp, command: &str, params: &Value) -> JsValue {
    let outcome = app.runtime.execute(command, params);
    finish(app, outcome)
}

pub(crate) fn text(app: &mut CloudApp, input: &str) -> JsValue {
    let outcome = app.runtime.text(input);
    finish(app, outcome)
}

pub(crate) fn start(app: &mut CloudApp, name: &str) -> JsValue {
    let outcome = app.runtime.start(name);
    finish(app, outcome)
}

pub(crate) fn point(app: &mut CloudApp, x: f64, y: f64, shift: bool) -> JsValue {
    let outcome = app
        .runtime
        .point_at(geom::Vec2::new(x, y), shift, cursor_time());
    finish(app, outcome)
}

pub(crate) fn navigate(app: &mut CloudApp) -> Result<(), JsValue> {
    if app.runtime.active_viewport().is_some() {
        sync(app)
    } else {
        apply_view(app);
        Ok(())
    }
}
