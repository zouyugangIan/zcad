pub mod commands;
pub mod core;
pub mod editing;
pub mod export;
pub mod selection;
pub mod selection_geometry;

use crate::CloudApp;
use hycad_commands::Command;
use hycad_core_types::GeometryDelta;
use wasm_bindgen::JsValue;

/// Apply a command, undo or redo result to every geometry projection in order.
/// Rendering stays with the caller so UI batches keep their existing schedule.
pub(crate) fn apply_geometry_delta(
    app: &mut CloudApp,
    delta: &GeometryDelta,
) -> Result<(), JsValue> {
    if let Some(store) = &mut app.geometry_store {
        let geometry = store.ensure_owned().map_err(|error| {
            JsValue::from_str(&format!("Geometry store materialize error: {error}"))
        })?;
        delta.apply_to(geometry);
    }

    app.scene.apply_delta(delta.clone());

    if let Some(renderer) = &mut app.renderer {
        if renderer.geometry().entities.is_empty() && !delta.added.is_empty() {
            // The first entity still needs the renderer's precision/origin setup.
            renderer.set_geometry(app.scene.get_geometry());
        } else {
            renderer.update_geometry(delta.clone());
        }
    }

    Ok(())
}

pub(crate) fn execute_geometry_command(
    app: &mut CloudApp,
    command: Box<dyn Command>,
) -> Result<GeometryDelta, JsValue> {
    let delta = app
        .command_manager
        .execute_command(command)
        .map_err(|error| JsValue::from_str(&format!("Command error: {error:?}")))?;
    apply_geometry_delta(app, &delta)?;
    Ok(delta)
}

pub(crate) fn execute_and_render_command(
    app: &mut CloudApp,
    command: Box<dyn Command>,
) -> Result<GeometryDelta, JsValue> {
    let delta = execute_geometry_command(app, command)?;
    app.render()?;
    Ok(delta)
}
