use crate::CloudApp;
use crate::cloud_app::selection_geometry::{
    BoxSelectionMode, SelectionModifier, SelectionRect, entity_crossing_selected,
    entity_window_selected, is_layer_selectable,
};
use hycad_core_types::{BoundingBox, Entity, Point2D};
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
    Unknown,
}

impl NoHitReasonCode {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            NoHitReasonCode::EmptyPick => "empty_pick",
            NoHitReasonCode::LockedLayer => "locked_layer",
            NoHitReasonCode::ToleranceSmall => "tolerance_small",
            NoHitReasonCode::NotSelectable => "not_selectable",
            NoHitReasonCode::Unknown => "unknown",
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
    base_px / view_transform.scale.max(0.1)
}

fn point_to_rect_distance(point: &Point2D, bounds: &BoundingBox) -> f64 {
    let closest_x = point.x.clamp(bounds.min.x, bounds.max.x);
    let closest_y = point.y.clamp(bounds.min.y, bounds.max.y);

    ((point.x - closest_x).powi(2) + (point.y - closest_y).powi(2)).sqrt()
}

fn point_to_line_distance(point: &Point2D, line_start: &Point2D, line_end: &Point2D) -> f64 {
    let dx = line_end.x - line_start.x;
    let dy = line_end.y - line_start.y;
    let line_len_sq = dx * dx + dy * dy;

    if line_len_sq < 1e-10 {
        return ((point.x - line_start.x).powi(2) + (point.y - line_start.y).powi(2)).sqrt();
    }

    let t = ((point.x - line_start.x) * dx + (point.y - line_start.y) * dy) / line_len_sq;
    let t = t.clamp(0.0, 1.0);

    let closest_x = line_start.x + t * dx;
    let closest_y = line_start.y + t * dy;

    ((point.x - closest_x).powi(2) + (point.y - closest_y).powi(2)).sqrt()
}

fn distance_to_entity(entity: &Entity, point: &Point2D) -> f64 {
    match entity {
        Entity::Line { start, end, .. } => point_to_line_distance(point, start, end),
        Entity::Circle { center, radius, .. } => {
            let dist_to_center =
                ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
            (dist_to_center - radius).abs()
        }
        Entity::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            ..
        } => {
            let angle = (point.y - center.y).atan2(point.x - center.x);
            let mut normalized_angle = angle;
            let mut start = *start_angle;
            let mut end = *end_angle;

            while normalized_angle < 0.0 {
                normalized_angle += std::f64::consts::TAU;
            }
            while start < 0.0 {
                start += std::f64::consts::TAU;
            }
            while end < 0.0 {
                end += std::f64::consts::TAU;
            }

            let in_arc = if start <= end {
                normalized_angle >= start && normalized_angle <= end
            } else {
                normalized_angle >= start || normalized_angle <= end
            };

            if in_arc {
                let dist_to_center =
                    ((point.x - center.x).powi(2) + (point.y - center.y).powi(2)).sqrt();
                (dist_to_center - radius).abs()
            } else {
                let start_pt = Point2D::new(
                    center.x + radius * start_angle.cos(),
                    center.y + radius * start_angle.sin(),
                );
                let end_pt = Point2D::new(
                    center.x + radius * end_angle.cos(),
                    center.y + radius * end_angle.sin(),
                );
                let d1 = ((point.x - start_pt.x).powi(2) + (point.y - start_pt.y).powi(2)).sqrt();
                let d2 = ((point.x - end_pt.x).powi(2) + (point.y - end_pt.y).powi(2)).sqrt();
                d1.min(d2)
            }
        }
        Entity::Polyline { points, .. } => {
            if points.len() < 2 {
                return f64::MAX;
            }
            let mut min_dist = f64::MAX;
            for index in 0..points.len() - 1 {
                let dist = point_to_line_distance(point, &points[index], &points[index + 1]);
                min_dist = min_dist.min(dist);
            }
            min_dist
        }
        Entity::Point { position, .. } => {
            ((point.x - position.x).powi(2) + (point.y - position.y).powi(2)).sqrt()
        }
        Entity::Text { .. } => {
            let bounds = entity.bounding_box();
            if point.x >= bounds.min.x
                && point.x <= bounds.max.x
                && point.y >= bounds.min.y
                && point.y <= bounds.max.y
            {
                return 0.0;
            }
            point_to_rect_distance(point, &bounds)
        }
        _ => {
            let bounds = entity.bounding_box();
            if point.x >= bounds.min.x
                && point.x <= bounds.max.x
                && point.y >= bounds.min.y
                && point.y <= bounds.max.y
            {
                return 0.0;
            }
            point_to_rect_distance(point, &bounds)
        }
    }
}

fn find_entities_at_point(
    app: &CloudApp,
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> Vec<(
    hycad_core_types::EntityId,
    &'static str,
    String,
    BoundingBox,
    f64,
)> {
    let pick_point = Point2D::new(world_x, world_y);
    let pick_tolerance = pick_tolerance_world(app, tolerance_px);

    let geometry = app.scene.geometry();
    let mut candidates: Vec<(
        hycad_core_types::EntityId,
        &'static str,
        String,
        BoundingBox,
        f64,
    )> = Vec::new();

    for entity in &geometry.entities {
        if !is_layer_selectable(geometry, entity) {
            continue;
        }

        let bounds = entity.bounding_box();
        let pick_min_x = world_x - pick_tolerance;
        let pick_max_x = world_x + pick_tolerance;
        let pick_min_y = world_y - pick_tolerance;
        let pick_max_y = world_y + pick_tolerance;

        if bounds.max.x < pick_min_x
            || bounds.min.x > pick_max_x
            || bounds.max.y < pick_min_y
            || bounds.min.y > pick_max_y
        {
            continue;
        }

        let distance = distance_to_entity(entity, &pick_point);
        if distance > pick_tolerance {
            continue;
        }

        candidates.push((
            entity.id(),
            get_entity_type_name(entity),
            entity.layer().to_string(),
            bounds,
            distance,
        ));
    }

    candidates.sort_by(|left, right| {
        left.4
            .partial_cmp(&right.4)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    candidates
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
    find_entities_at_point(app, world_x, world_y, tolerance_px)
        .into_iter()
        .next()
        .map(|(id, entity_type, layer, bounds, _)| (id, entity_type, layer, bounds))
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

pub(crate) fn sync_selection_highlights(app: &mut CloudApp) {
    if let Some(renderer) = &mut app.renderer {
        let ids = app.app_state.get_selected_entities_vec();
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
                renderer.replace_preselect_highlights(&tx.ids);
            }
            schedule_selection_redraw(app);
        }
        SelectionTransactionOp::Clear => {
            app.app_state.clear_selection();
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
    world_x: f64,
    world_y: f64,
    tolerance_px: Option<f64>,
) -> NoHitReasonCode {
    let geometry = app.scene.geometry();
    if geometry.entities.is_empty() {
        return NoHitReasonCode::NotSelectable;
    }

    let pick_tolerance = pick_tolerance_world(app, tolerance_px);
    let pick_point = Point2D::new(world_x, world_y);
    let pick_min_x = world_x - pick_tolerance;
    let pick_max_x = world_x + pick_tolerance;
    let pick_min_y = world_y - pick_tolerance;
    let pick_max_y = world_y + pick_tolerance;

    let mut locked_or_hidden_hits = 0usize;
    let mut selectable_hits = 0usize;
    for entity in &geometry.entities {
        let bounds = entity.bounding_box();
        if bounds.max.x < pick_min_x
            || bounds.min.x > pick_max_x
            || bounds.max.y < pick_min_y
            || bounds.min.y > pick_max_y
        {
            continue;
        }

        let distance = distance_to_entity(entity, &pick_point);
        if distance > pick_tolerance {
            continue;
        }

        if is_layer_selectable(geometry, entity) {
            selectable_hits += 1;
        } else {
            locked_or_hidden_hits += 1;
        }
    }

    if selectable_hits > 0 {
        return NoHitReasonCode::Unknown;
    }
    if locked_or_hidden_hits > 0 {
        return NoHitReasonCode::LockedLayer;
    }
    if tolerance_px.unwrap_or(10.0) <= 2.0 {
        return NoHitReasonCode::ToleranceSmall;
    }
    NoHitReasonCode::EmptyPick
}

pub(crate) fn get_entity_type_name(entity: &Entity) -> &'static str {
    match entity {
        Entity::Line { .. } => "Line",
        Entity::Circle { .. } => "Circle",
        Entity::Arc { .. } => "Arc",
        Entity::Polyline { .. } => "Polyline",
        Entity::Ellipse { .. } => "Ellipse",
        Entity::Text { .. } => "Text",
        Entity::Point { .. } => "Point",
        Entity::Spline { .. } => "Spline",
        Entity::Hatch { .. } => "Hatch",
        Entity::Dimension { .. } => "Dimension",
        Entity::Insert { .. } => "Insert",
        Entity::ConstructionLine { .. } => "ConstructionLine",
        Entity::Ray { .. } => "Ray",
        Entity::Solid { .. } => "Solid",
        Entity::Leader { .. } => "Leader",
    }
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
    let world_point = app.app_state.screen_to_world(screen_x, screen_y);

    if app.command_parser.is_command_in_progress() {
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
    let rect = SelectionRect::new(x1, y1, x2, y2);
    let mode = BoxSelectionMode::from_mode(mode, x1, x2);
    let modifier = SelectionModifier::from_str(modifier);

    let geometry = app.scene.geometry();
    let mut selected_entities: Vec<serde_json::Value> = Vec::new();
    let mut selected_ids: Vec<hycad_core_types::EntityId> = Vec::new();

    for entity in &geometry.entities {
        if !is_layer_selectable(geometry, entity) {
            continue;
        }

        let bounds = entity.bounding_box();
        if !rect.intersects_bounds(&bounds) {
            continue;
        }

        let is_selected = match mode {
            BoxSelectionMode::Window => entity_window_selected(entity, &rect),
            BoxSelectionMode::Crossing => entity_crossing_selected(entity, &rect),
        };

        if is_selected {
            let entity_id = entity.id();
            let entity_type = get_entity_type_name(entity);
            let layer = entity.layer().to_string();

            selected_ids.push(entity_id);
            selected_entities.push(serde_json::json!({
                "id": entity_id.to_string(),
                "type": entity_type,
                "layer": layer,
                "bounds": {
                    "min": { "x": bounds.min.x, "y": bounds.min.y },
                    "max": { "x": bounds.max.x, "y": bounds.max.y }
                }
            }));
        }
    }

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
    let rect = SelectionRect::new(x1, y1, x2, y2);
    let mode = BoxSelectionMode::from_mode(mode, x1, x2);

    let geometry = app.scene.geometry();
    let mut preview_ids: Vec<hycad_core_types::EntityId> = Vec::new();

    for entity in &geometry.entities {
        if !is_layer_selectable(geometry, entity) {
            continue;
        }

        let bounds = entity.bounding_box();
        if !rect.intersects_bounds(&bounds) {
            continue;
        }

        let is_selected = match mode {
            BoxSelectionMode::Window => entity_window_selected(entity, &rect),
            BoxSelectionMode::Crossing => entity_crossing_selected(entity, &rect),
        };

        if is_selected {
            preview_ids.push(entity.id());
        }
    }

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
        "count": preview_ids.len()
    }))
    .unwrap()
}

pub fn get_selection_preview_snapshot(app: &CloudApp) -> JsValue {
    let geometry = app.scene.geometry();
    let mut entries: Vec<serde_json::Value> = Vec::new();

    for entity in &geometry.entities {
        if !is_layer_selectable(geometry, entity) {
            continue;
        }

        let bounds = entity.bounding_box();
        entries.push(serde_json::json!({
            "id": entity.id().to_string(),
            "min_x": bounds.min.x,
            "min_y": bounds.min.y,
            "max_x": bounds.max.x,
            "max_y": bounds.max.y,
        }));
    }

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
