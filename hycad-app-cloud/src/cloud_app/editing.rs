use crate::CloudApp;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[allow(dead_code)]
pub(crate) fn collect_selected_entities(
    app: &CloudApp,
) -> (
    Vec<hycad_core_types::EntityId>,
    HashMap<hycad_core_types::EntityId, hycad_core_types::Entity>,
) {
    let geometry = app.scene.geometry();
    let mut entity_ids = Vec::new();
    let mut entities = HashMap::new();

    for entity_id in app.app_state.get_selected_entities() {
        if let Some(entity) = geometry.find_entity(*entity_id) {
            entity_ids.push(*entity_id);
            entities.insert(*entity_id, entity.clone());
        }
    }

    (entity_ids, entities)
}

#[allow(dead_code)]
pub(crate) fn execute_edit_command(
    app: &mut CloudApp,
    command: Box<dyn hycad_commands::Command>,
) -> Result<hycad_core_types::GeometryDelta, JsValue> {
    let delta = app
        .command_manager
        .execute_command(command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());

    if let Some(renderer) = &mut app.renderer {
        renderer.update_geometry(delta.clone());
    }

    app.render()?;

    Ok(delta)
}

pub fn move_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    use hycad_commands::MoveCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "move",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let offset = Point2D::new(dx, dy);
    let command =
        MoveCommand::new(entity_ids.clone(), offset).with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(_) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&entity_ids);
            }
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "move",
                "message": format!("Moved {} entities", selection_count),
                "offset": { "x": dx, "y": dy }
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "move",
            "message": err.as_string().unwrap_or_else(|| "Move failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn copy_selection(app: &mut CloudApp, dx: f64, dy: f64) -> JsValue {
    use hycad_commands::CopyCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "copy",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let offset = Point2D::new(dx, dy);
    let command = CopyCommand::new(entity_ids, offset, 1).with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(delta) => {
            let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
            if new_ids.is_empty() {
                return serde_wasm_bindgen::to_value(&serde_json::json!({
                    "success": false,
                    "command": "offset",
                    "message": "No offset geometry created"
                }))
                .unwrap();
            }

            if !new_ids.is_empty() {
                let new_selection: std::collections::HashSet<_> = new_ids.iter().copied().collect();
                app.app_state.set_selected_entities(new_selection);
                if let Some(renderer) = &mut app.renderer {
                    renderer.replace_selection_highlights(&new_ids);
                }
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "copy",
                "message": format!("Copied {} entities", selection_count),
                "offset": { "x": dx, "y": dy }
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "copy",
            "message": err.as_string().unwrap_or_else(|| "Copy failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn rotate_selection(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    angle_rad: f64,
) -> JsValue {
    use hycad_commands::RotateCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "rotate",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let center = Point2D::new(center_x, center_y);
    let command = RotateCommand::new(entity_ids.clone(), center, angle_rad)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(_) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&entity_ids);
            }
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "rotate",
                "message": format!("Rotated {} entities", selection_count),
                "angle": angle_rad
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "rotate",
            "message": err.as_string().unwrap_or_else(|| "Rotate failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn scale_selection(app: &mut CloudApp, base_x: f64, base_y: f64, scale_factor: f64) -> JsValue {
    use hycad_commands::ScaleCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "scale",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let base_point = Point2D::new(base_x, base_y);
    let command = ScaleCommand::new(entity_ids.clone(), base_point, scale_factor)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(_) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&entity_ids);
            }
            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "scale",
                "message": format!("Scaled {} entities", selection_count),
                "scale": scale_factor
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "scale",
            "message": err.as_string().unwrap_or_else(|| "Scale failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn mirror_selection(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    copy: bool,
) -> JsValue {
    use hycad_commands::MirrorCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "mirror",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let start = Point2D::new(x1, y1);
    let end = Point2D::new(x2, y2);
    let command = MirrorCommand::new(entity_ids.clone(), start, end, copy)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(delta) => {
            if copy {
                let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
                if !new_ids.is_empty() {
                    let new_selection: std::collections::HashSet<_> =
                        new_ids.iter().copied().collect();
                    app.app_state.set_selected_entities(new_selection);
                    if let Some(renderer) = &mut app.renderer {
                        renderer.replace_selection_highlights(&new_ids);
                    }
                }
            } else if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&entity_ids);
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "mirror",
                "message": format!("Mirrored {} entities", selection_count),
                "copy": copy
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "mirror",
            "message": err.as_string().unwrap_or_else(|| "Mirror failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn delete_selection(app: &mut CloudApp) -> JsValue {
    use hycad_commands::DeleteCommand;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "delete",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let command = DeleteCommand::new(entity_ids).with_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(_) => {
            app.app_state.clear_selection();
            if let Some(renderer) = &mut app.renderer {
                renderer.clear_selection_highlights();
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "delete",
                "message": format!("Deleted {} entities", selection_count),
                "deleted_count": selection_count
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "delete",
            "message": err.as_string().unwrap_or_else(|| "Delete failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn trim_selection(
    app: &mut CloudApp,
    cutting_edges: JsValue,
    trim_x: f64,
    trim_y: f64,
) -> JsValue {
    use hycad_commands::TrimCommand;
    use hycad_core_types::{EntityId, Point2D};

    let target_ids = app.app_state.get_selected_entities_vec();
    if target_ids.is_empty() {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "trim",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let cutting_edge_ids: Vec<String> =
        serde_wasm_bindgen::from_value(cutting_edges).unwrap_or_default();
    let mut cutting_ids = Vec::new();
    for id in cutting_edge_ids {
        if let Ok(entity_id) = EntityId::parse_str(&id) {
            cutting_ids.push(entity_id);
        }
    }

    if cutting_ids.is_empty() {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "trim",
            "message": "No cutting edges specified"
        }))
        .unwrap();
    }

    let geometry = app.scene.geometry();
    let mut original_entities = HashMap::new();
    for entity_id in target_ids.iter().chain(cutting_ids.iter()) {
        if let Some(entity) = geometry.find_entity(*entity_id) {
            original_entities.insert(*entity_id, entity.clone());
        }
    }

    let trim_point = Point2D::new(trim_x, trim_y);
    let command = TrimCommand::new(target_ids.clone(), cutting_ids, vec![trim_point])
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(_) => {
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&target_ids);
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "trim",
                "message": format!("Trimmed {} entities", target_ids.len())
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "trim",
            "message": err.as_string().unwrap_or_else(|| "Trim failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn offset_selection(app: &mut CloudApp, distance: f64, side_x: f64, side_y: f64) -> JsValue {
    use hycad_commands::OffsetCommand;
    use hycad_core_types::Point2D;

    let (entity_ids, original_entities) = app.collect_selected_entities();
    let selection_count = entity_ids.len();

    if selection_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "offset",
            "message": "No entities selected"
        }))
        .unwrap();
    }

    let side_point = Point2D::new(side_x, side_y);
    let command = OffsetCommand::new(entity_ids.clone(), distance, side_point)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(delta) => {
            let new_ids: Vec<_> = delta.added.iter().map(|entity| entity.id()).collect();
            if !new_ids.is_empty() {
                let new_selection: std::collections::HashSet<_> = new_ids.iter().copied().collect();
                app.app_state.set_selected_entities(new_selection);
                if let Some(renderer) = &mut app.renderer {
                    renderer.replace_selection_highlights(&new_ids);
                }
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "offset",
                "message": format!("Offset {} entities", selection_count),
                "distance": distance
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "offset",
            "message": err.as_string().unwrap_or_else(|| "Offset failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn fillet_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    radius: f64,
) -> JsValue {
    use hycad_commands::FilletCommand;

    let entity1_id = match hycad_core_types::EntityId::parse_str(&entity1_id) {
        Ok(id) => id,
        Err(_) => {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "fillet",
                "message": "Invalid first entity ID"
            }))
            .unwrap();
        }
    };
    let entity2_id = match hycad_core_types::EntityId::parse_str(&entity2_id) {
        Ok(id) => id,
        Err(_) => {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "fillet",
                "message": "Invalid second entity ID"
            }))
            .unwrap();
        }
    };

    if entity1_id == entity2_id {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "fillet",
            "message": "Entities must be different"
        }))
        .unwrap();
    }

    let geometry = app.scene.geometry();
    let mut original_entities = HashMap::new();
    if let Some(entity) = geometry.find_entity(entity1_id) {
        original_entities.insert(entity1_id, entity.clone());
    }
    if let Some(entity) = geometry.find_entity(entity2_id) {
        original_entities.insert(entity2_id, entity.clone());
    }

    if original_entities.len() != 2 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "fillet",
            "message": "Entities not found"
        }))
        .unwrap();
    }

    let command = FilletCommand::new(entity1_id, entity2_id, radius)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(delta) => {
            let mut highlight_ids = vec![entity1_id, entity2_id];
            for entity in &delta.added {
                highlight_ids.push(entity.id());
            }
            let selection: std::collections::HashSet<_> = highlight_ids.iter().copied().collect();
            app.app_state.set_selected_entities(selection);
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&highlight_ids);
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "fillet",
                "message": "Fillet complete",
                "radius": radius
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "fillet",
            "message": err.as_string().unwrap_or_else(|| "Fillet failed".to_string())
        }))
        .unwrap(),
    }
}

pub fn chamfer_entities(
    app: &mut CloudApp,
    entity1_id: String,
    entity2_id: String,
    distance1: f64,
    distance2: f64,
) -> JsValue {
    use hycad_commands::ChamferCommand;

    let entity1_id = match hycad_core_types::EntityId::parse_str(&entity1_id) {
        Ok(id) => id,
        Err(_) => {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "chamfer",
                "message": "Invalid first entity ID"
            }))
            .unwrap();
        }
    };
    let entity2_id = match hycad_core_types::EntityId::parse_str(&entity2_id) {
        Ok(id) => id,
        Err(_) => {
            return serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": false,
                "command": "chamfer",
                "message": "Invalid second entity ID"
            }))
            .unwrap();
        }
    };

    if entity1_id == entity2_id {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "chamfer",
            "message": "Entities must be different"
        }))
        .unwrap();
    }

    let geometry = app.scene.geometry();
    let mut original_entities = HashMap::new();
    if let Some(entity) = geometry.find_entity(entity1_id) {
        original_entities.insert(entity1_id, entity.clone());
    }
    if let Some(entity) = geometry.find_entity(entity2_id) {
        original_entities.insert(entity2_id, entity.clone());
    }

    if original_entities.len() != 2 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "chamfer",
            "message": "Entities not found"
        }))
        .unwrap();
    }

    let command = ChamferCommand::new(entity1_id, entity2_id, distance1, distance2)
        .with_original_entities(original_entities);

    match app.execute_edit_command(Box::new(command)) {
        Ok(delta) => {
            let mut highlight_ids = vec![entity1_id, entity2_id];
            for entity in &delta.added {
                highlight_ids.push(entity.id());
            }
            let selection: std::collections::HashSet<_> = highlight_ids.iter().copied().collect();
            app.app_state.set_selected_entities(selection);
            if let Some(renderer) = &mut app.renderer {
                renderer.replace_selection_highlights(&highlight_ids);
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "chamfer",
                "message": "Chamfer complete",
                "distance1": distance1,
                "distance2": distance2
            }))
            .unwrap()
        }
        Err(err) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "chamfer",
            "message": err.as_string().unwrap_or_else(|| "Chamfer failed".to_string())
        }))
        .unwrap(),
    }
}
