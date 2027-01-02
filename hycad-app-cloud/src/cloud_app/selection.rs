use crate::CloudApp;
use crate::cloud_app::selection_geometry::{BoxSelectionMode, SelectionModifier};
use hycad_core_types::BoundingBox;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionTransactionOp {
    Apply,
    Preview,
    Clear,
}

impl SelectionTransactionOp {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SelectionTransactionOp::Apply => "apply",
            SelectionTransactionOp::Preview => "preview",
            SelectionTransactionOp::Clear => "clear",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionTransactionMode {
    Pick,
    Window,
    Crossing,
    PreviewWindow,
    PreviewCrossing,
    Clear,
}

impl SelectionTransactionMode {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SelectionTransactionMode::Pick => "pick",
            SelectionTransactionMode::Window => "window",
            SelectionTransactionMode::Crossing => "crossing",
            SelectionTransactionMode::PreviewWindow => "preview_window",
            SelectionTransactionMode::PreviewCrossing => "preview_crossing",
            SelectionTransactionMode::Clear => "clear",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SelectionTransactionSource {
    Api,
    Worker,
}

impl SelectionTransactionSource {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            SelectionTransactionSource::Api => "api",
            SelectionTransactionSource::Worker => "worker",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoHitReasonCode {
    EmptyPick,
    LockedLayer,
    ToleranceSmall,
    NotSelectable,
}

impl NoHitReasonCode {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            NoHitReasonCode::EmptyPick => "empty_pick",
            NoHitReasonCode::LockedLayer => "locked_layer",
            NoHitReasonCode::ToleranceSmall => "tolerance_small",
            NoHitReasonCode::NotSelectable => "not_selectable",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SelectionTransaction {
    pub op: SelectionTransactionOp,
    pub modifier: SelectionModifier,
    pub ids: Vec<hycad_core_types::EntityId>,
    pub mode: SelectionTransactionMode,
    pub source: SelectionTransactionSource,
    pub generation: Option<u64>,
    pub clear_on_no_hit: bool,
}

fn pick_tolerance_world(app: &CloudApp, tolerance_px: Option<f64>) -> f64 {
    let view_transform = app.app_state.get_view_transform();
    let base_px = tolerance_px.unwrap_or(10.0);
    base_px / view_transform.scale
}

fn find_entities_at_point(
    app: &CloudApp,
    x: f64,
    y: f64,
    tolerance_px: Option<f64>,
) -> Vec<(
    hycad_core_types::EntityId,
    &'static str,
    String,
    BoundingBox,
    f64,
)> {
    app.runtime
        .pick(
            hycad_runtime::geom::Vec2::new(x, y),
            pick_tolerance_world(app, tolerance_px),
        )
        .into_iter()
        .filter_map(|id| app.runtime.entity_info(id))
        .map(|e| (e.id, e.kind, e.layer, e.bounds, 0.0))
        .collect()
}

fn find_entity_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> Option<(
    hycad_core_types::EntityId,
    &'static str,
    String,
    BoundingBox,
)> {
    app.runtime
        .pick_first(
            hycad_runtime::geom::Vec2::new(world_x, world_y),
            pick_tolerance_world(app, tolerance_px),
        )
        .and_then(|id| app.runtime.entity_info(id))
        .map(|e| (e.id, e.kind, e.layer, e.bounds))
}

fn apply_selection_modifier(
    app: &mut CloudApp,
    ids: Vec<hycad_core_types::EntityId>,
    modifier: SelectionModifier,
) {
    match modifier {
        SelectionModifier::Replace => {
            let mut selection = HashSet::new();
            selection.extend(ids);
            app.app_state.set_selected_entities(selection);
        }
        SelectionModifier::Add => {
            app.app_state.add_to_selection(ids);
        }
        SelectionModifier::Toggle => {
            app.app_state.toggle_selection(ids);
        }
    }
}

pub(crate) fn display_ids(
    app: &CloudApp,
    ids: &[hycad_core_types::EntityId],
) -> Vec<hycad_core_types::EntityId> {
    let mut out = Vec::with_capacity(ids.len());
    for h in ids.iter().copied().filter_map(hycad_runtime::handle) {
        out.push(hycad_runtime::entity_id(h));
        if let Some(parts) = app.parts.get(&h) {
            out.extend_from_slice(parts);
        }
    }
    out
}

pub(crate) fn sync_selection_highlights(app: &mut CloudApp) {
    app.runtime
        .set_selection(app.app_state.get_selected_entities_vec());
    let canonical = app.runtime.selection();
    app.app_state
        .set_selected_entities(canonical.iter().copied().collect());
    let ids = display_ids(app, &canonical);
    if let Some(renderer) = &mut app.renderer {
        renderer.replace_selection_highlights(&ids);
        renderer.clear_preselect_highlights();
    }
}

pub(crate) fn schedule_selection_redraw(app: &mut CloudApp) {
    if let Some(renderer) = &mut app.renderer {
        renderer.invalidate_selection();
    }
}

pub(crate) fn apply_selection_postprocess(app: &mut CloudApp) {
    sync_selection_highlights(app);
    schedule_selection_redraw(app);
}

fn apply_selection_transaction(app: &mut CloudApp, tx: SelectionTransaction) {
    web_sys::console::log_1(
        &format!(
            "[SELECTION_TX] op={} mode={} source={} ids={} gen={} clear_on_no_hit={}",
            tx.op.as_str(),
            tx.mode.as_str(),
            tx.source.as_str(),
            tx.ids.len(),
            tx.generation
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string()),
            tx.clear_on_no_hit
        )
        .into(),
    );

    match tx.op {
        SelectionTransactionOp::Apply => {
            apply_selection_modifier(app, tx.ids, tx.modifier);
            apply_selection_postprocess(app);
        }
        SelectionTransactionOp::Preview => {
            let ids = display_ids(app, &tx.ids);
            if let Some(renderer) = &mut app.renderer {
                match tx.mode {
                    SelectionTransactionMode::PreviewCrossing => {
                        renderer.set_prehighlight_color([0.0, 1.0, 0.4, 1.0]);
                    }
                    SelectionTransactionMode::PreviewWindow => {
                        renderer.set_prehighlight_color([0.0, 0.7, 1.0, 1.0]);
                    }
                    _ => {}
                }
                renderer.replace_preselect_highlights(&ids);
            }
            schedule_selection_redraw(app);
        }
        SelectionTransactionOp::Clear => {
            app.app_state.clear_selection();
            app.runtime.set_selection(std::iter::empty());
            if let Some(renderer) = &mut app.renderer {
                renderer.clear_selection_highlights();
                renderer.clear_preselect_highlights();
            }
            schedule_selection_redraw(app);
        }
    }
}

fn classify_no_hit_reason(
    app: &CloudApp,
    x: f64,
    y: f64,
    tolerance_px: Option<f64>,
) -> NoHitReasonCode {
    if app.geometry().entities.is_empty() {
        return NoHitReasonCode::NotSelectable;
    }
    if app.runtime.locked_hit(
        hycad_runtime::geom::Vec2::new(x, y),
        pick_tolerance_world(app, tolerance_px),
    ) {
        return NoHitReasonCode::LockedLayer;
    }
    if tolerance_px.unwrap_or(10.0) <= 2.0 {
        return NoHitReasonCode::ToleranceSmall;
    }
    NoHitReasonCode::EmptyPick
}

pub fn measure_distance(_app: &CloudApp, x1: f64, y1: f64, x2: f64, y2: f64) -> JsValue {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let distance = (dx * dx + dy * dy).sqrt();
    let angle_rad = dy.atan2(dx);
    let angle_deg = angle_rad.to_degrees();

    let angle_deg = if angle_deg < 0.0 {
        angle_deg + 360.0
    } else {
        angle_deg
    };

    web_sys::console::log_1(
        &format!(
            "[DIST] Distance: {:.4}, Delta X: {:.4}, Delta Y: {:.4}, Angle: {:.2}°",
            distance, dx, dy, angle_deg
        )
        .into(),
    );

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "dist",
        "message": format!("Distance = {:.4}", distance),
        "result": {
            "distance": distance,
            "deltaX": dx,
            "deltaY": dy,
            "angle": angle_deg,
            "startPoint": { "x": x1, "y": y1 },
            "endPoint": { "x": x2, "y": y2 }
        }
    }))
    .unwrap()
}

pub fn choose_pick(app: &mut CloudApp, id: &str, modifier: &str) -> JsValue {
    let (Some(list), Ok(id)) = (app.pick_list.take(), id.parse()) else {
        return super::runtime::error("Pick the object again.");
    };
    let modifier = SelectionModifier::from_str(modifier);
    match app
        .runtime
        .choose_pick(list, id, matches!(modifier, SelectionModifier::Add))
    {
        Ok(Some(outcome)) => super::runtime::finish(app, Ok(outcome)),
        Err(e) => super::runtime::error(e),
        Ok(None) => {
            apply_selection_transaction(
                app,
                SelectionTransaction {
                    op: SelectionTransactionOp::Apply,
                    modifier,
                    ids: vec![id],
                    mode: SelectionTransactionMode::Pick,
                    source: SelectionTransactionSource::Api,
                    generation: None,
                    clear_on_no_hit: false,
                },
            );
            super::runtime::js(&serde_json::json!({"success":true, "kind":"state_changed"}))
        }
    }
}

pub fn select_entity_at_point(
    app: &mut CloudApp,
    world_x: f64,
    world_y: f64,
    modifier: &str,
    tolerance_px: Option<f64>,
) -> JsValue {
    let modifier = SelectionModifier::from_str(modifier);

    if let Some((entity_id, entity_type, layer, bounds)) =
        find_entity_at_point(app, world_x, world_y, tolerance_px)
    {
        web_sys::console::log_1(&format!("[SELECT] ✓ {} on layer '{}'", entity_type, layer).into());

        apply_selection_transaction(
            app,
            SelectionTransaction {
                op: SelectionTransactionOp::Apply,
                modifier,
                ids: vec![entity_id],
                mode: SelectionTransactionMode::Pick,
                source: SelectionTransactionSource::Api,
                generation: None,
                clear_on_no_hit: false,
            },
        );

        let selected_now = app.app_state.get_selected_entities().contains(&entity_id);
        let selection_count = app.app_state.get_selected_entities().len();

        let message = if selected_now {
            format!("Selected: {} on layer '{}'", entity_type, layer)
        } else {
            format!("Deselected: {} on layer '{}'", entity_type, layer)
        };

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "select",
            "result_schema_version": "selection.v1",
            "mode": "pick",
            "source": "api",
            "reason_code": serde_json::Value::Null,
            "message": message,
            "selected": selected_now,
            "modifier": modifier.as_str(),
            "selection_count": selection_count,
            "entity": {
                "id": entity_id.to_string(),
                "type": entity_type,
                "layer": layer,
                "bounds": {
                    "min": { "x": bounds.min.x, "y": bounds.min.y },
                    "max": { "x": bounds.max.x, "y": bounds.max.y }
                }
            }
        }))
        .unwrap()
    } else {
        web_sys::console::log_1(&"[SELECT] No entity found at pick point".into());
        let reason_code = classify_no_hit_reason(app, world_x, world_y, tolerance_px);
        let clear_on_no_hit = matches!(modifier, SelectionModifier::Replace);

        if clear_on_no_hit {
            apply_selection_transaction(
                app,
                SelectionTransaction {
                    op: SelectionTransactionOp::Clear,
                    modifier,
                    ids: Vec::new(),
                    mode: SelectionTransactionMode::Pick,
                    source: SelectionTransactionSource::Api,
                    generation: None,
                    clear_on_no_hit: true,
                },
            );
        }

        let selection_count = app.app_state.get_selected_entities().len();
        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "select",
            "result_schema_version": "selection.v1",
            "mode": "pick",
            "source": "api",
            "reason_code": reason_code.as_str(),
            "clear_on_no_hit": clear_on_no_hit,
            "message": "No entity found",
            "selected": false,
            "modifier": modifier.as_str(),
            "selection_count": selection_count
        }))
        .unwrap()
    }
}

pub fn handle_left_click(app: &mut CloudApp, screen_x: f64, screen_y: f64) -> JsValue {
    let world_point = app.screen_point_to_world(screen_x, screen_y);

    if app.runtime.is_active() {
        return app.handle_command_click(screen_x, screen_y);
    }

    select_entity_at_point(app, world_point.x, world_point.y, "replace", None)
}

pub fn box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
    modifier: &str,
) -> JsValue {
    let mode = BoxSelectionMode::from_mode(mode, x1, x2);
    let modifier = SelectionModifier::from_str(modifier);

    let selected_ids = app.runtime.select_window(
        hycad_runtime::geom::Vec2::new(x1, y1),
        hycad_runtime::geom::Vec2::new(x2, y2),
        mode == BoxSelectionMode::Crossing,
    );
    let selected_entities: Vec<_> = selected_ids.iter().filter_map(|id| app.runtime.entity_info(*id)).map(|e| serde_json::json!({
        "id":e.id.to_string(), "type":e.kind, "layer":e.layer,
        "bounds":{"min":{"x":e.bounds.min.x,"y":e.bounds.min.y},"max":{"x":e.bounds.max.x,"y":e.bounds.max.y}}
    })).collect();

    let count = selected_entities.len();
    if count > 0 {
        web_sys::console::log_1(
            &format!("[BOX_SELECT] ✓ {} entities ({})", count, mode.as_str()).into(),
        );
    }

    let tx_mode = match mode {
        BoxSelectionMode::Window => SelectionTransactionMode::Window,
        BoxSelectionMode::Crossing => SelectionTransactionMode::Crossing,
    };
    let reason_code = if count == 0 {
        Some(NoHitReasonCode::EmptyPick.as_str())
    } else {
        None
    };

    apply_selection_transaction(
        app,
        SelectionTransaction {
            op: SelectionTransactionOp::Apply,
            modifier,
            ids: selected_ids,
            mode: tx_mode,
            source: SelectionTransactionSource::Api,
            generation: None,
            clear_on_no_hit: false,
        },
    );

    let selection_count = app.app_state.get_selected_entities().len();
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "box_select",
        "result_schema_version": "selection.v1",
        "source": "api",
        "mode": mode.as_str(),
        "modifier": modifier.as_str(),
        "reason_code": reason_code,
        "count": count,
        "selection_count": selection_count,
        "message": format!("{} entities selected ({})", count, mode.as_str()),
        "entities": selected_entities
    }))
    .unwrap()
}

pub fn preview_box_select(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    mode: &str,
) -> JsValue {
    let mode = BoxSelectionMode::from_mode(mode, x1, x2);

    let preview_ids = app.runtime.select_window(
        hycad_runtime::geom::Vec2::new(x1, y1),
        hycad_runtime::geom::Vec2::new(x2, y2),
        mode == BoxSelectionMode::Crossing,
    );

    let tx_mode = match mode {
        BoxSelectionMode::Window => SelectionTransactionMode::PreviewWindow,
        BoxSelectionMode::Crossing => SelectionTransactionMode::PreviewCrossing,
    };
    apply_selection_transaction(
        app,
        SelectionTransaction {
            op: SelectionTransactionOp::Preview,
            modifier: SelectionModifier::Replace,
            ids: preview_ids.clone(),
            mode: tx_mode,
            source: SelectionTransactionSource::Api,
            generation: None,
            clear_on_no_hit: false,
        },
    );

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "box_select_preview",
        "result_schema_version": "selection.v1",
        "source": "api",
        "mode": mode.as_str(),
        "entities":preview_ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "count": preview_ids.len()
    }))
    .unwrap()
}

pub fn get_selection_preview_snapshot(app: &CloudApp) -> JsValue {
    let entries: Vec<_> = app
        .runtime
        .selectable_entities()
        .iter()
        .map(|e| {
            serde_json::json!({
                "id":e.id.to_string(), "min_x":e.bounds.min.x, "min_y":e.bounds.min.y,
                "max_x":e.bounds.max.x, "max_y":e.bounds.max.y
            })
        })
        .collect();

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "count": entries.len(),
        "entities": entries,
    }))
    .unwrap()
}

pub fn set_preview_selection_ids(app: &mut CloudApp, ids: JsValue, mode: &str) -> JsValue {
    let parsed: Result<Vec<String>, _> = serde_wasm_bindgen::from_value(ids);
    let id_strings = match parsed {
        Ok(v) => v,
        Err(err) => {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "set_preview_selection_ids",
                "message": format!("Invalid ID payload: {}", err),
                "count": 0,
            }))
            .unwrap();
        }
    };

    let mut preview_ids: Vec<hycad_core_types::EntityId> = Vec::new();
    for raw in id_strings {
        if let Ok(id) = hycad_core_types::EntityId::parse_str(raw.trim()) {
            preview_ids.push(id);
        }
    }

    let tx_mode = if mode.eq_ignore_ascii_case("crossing") {
        SelectionTransactionMode::PreviewCrossing
    } else {
        SelectionTransactionMode::PreviewWindow
    };
    apply_selection_transaction(
        app,
        SelectionTransaction {
            op: SelectionTransactionOp::Preview,
            modifier: SelectionModifier::Replace,
            ids: preview_ids.clone(),
            mode: tx_mode,
            source: SelectionTransactionSource::Worker,
            generation: None,
            clear_on_no_hit: false,
        },
    );

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "set_preview_selection_ids",
        "result_schema_version": "selection.v1",
        "source": "worker",
        "count": preview_ids.len(),
        "mode": if mode.eq_ignore_ascii_case("crossing") { "crossing" } else { "window" }
    }))
    .unwrap()
}

pub fn clear_selection(app: &mut CloudApp) -> JsValue {
    apply_selection_transaction(
        app,
        SelectionTransaction {
            op: SelectionTransactionOp::Clear,
            modifier: SelectionModifier::Replace,
            ids: Vec::new(),
            mode: SelectionTransactionMode::Clear,
            source: SelectionTransactionSource::Api,
            generation: None,
            clear_on_no_hit: true,
        },
    );

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "clear_selection",
        "result_schema_version": "selection.v1",
        "source": "api",
        "mode": "clear",
        "message": "Selection cleared"
    }))
    .unwrap()
}

pub fn clear_preselect_highlights(app: &mut CloudApp) -> JsValue {
    if let Some(renderer) = &mut app.renderer {
        renderer.clear_preselect_highlights();
    }
    schedule_selection_redraw(app);

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "success": true,
        "command": "clear_preselect",
        "message": "Preselection cleared"
    }))
    .unwrap()
}

pub fn pick_entities_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> JsValue {
    let candidates = find_entities_at_point(app, world_x, world_y, tolerance_px);
    if let Some((entity_id, entity_type, layer, bounds, _)) = candidates.first() {
        let candidate_payload: Vec<serde_json::Value> = candidates
            .iter()
            .map(
                |(candidate_id, candidate_type, candidate_layer, candidate_bounds, distance)| {
                    serde_json::json!({
                        "id": candidate_id.to_string(),
                        "type": candidate_type,
                        "layer": candidate_layer,
                        "distance": distance,
                        "bounds": {
                            "min": { "x": candidate_bounds.min.x, "y": candidate_bounds.min.y },
                            "max": { "x": candidate_bounds.max.x, "y": candidate_bounds.max.y }
                        }
                    })
                },
            )
            .collect();

        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "pick",
            "found": true,
            "candidate_count": candidate_payload.len(),
            "candidates": candidate_payload,
            "entity": {
                "id": entity_id.to_string(),
                "type": entity_type,
                "layer": layer,
                "bounds": {
                    "min": { "x": bounds.min.x, "y": bounds.min.y },
                    "max": { "x": bounds.max.x, "y": bounds.max.y }
                }
            }
        }))
        .unwrap()
    } else {
        serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": true,
            "command": "pick",
            "found": false
        }))
        .unwrap()
    }
}

pub fn pick_entity_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> JsValue {
    pick_entities_at_point(app, world_x, world_y, tolerance_px)
}

pub fn get_selection(app: &CloudApp) -> JsValue {
    let selected_ids = app.app_state.get_selected_entities_vec();
    let selection_count = selected_ids.len();

    let ids: Vec<String> = selected_ids.iter().map(|id| id.to_string()).collect();

    serde_wasm_bindgen::to_value(&serde_json::json!({
        "count": selection_count,
        "entities": ids
    }))
    .unwrap()
}
