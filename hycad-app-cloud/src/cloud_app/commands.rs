use crate::CloudApp;
use crate::cloud_app::{editing, selection};
use hycad_core_types::Point2D;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;

fn nearly_same_point(left: Point2D, right: Point2D) -> bool {
    (left.x - right.x).abs() <= 1.0e-8 && (left.y - right.y).abs() <= 1.0e-8
}

fn normalize_hatch_loop(points: Vec<Point2D>) -> Option<Vec<Point2D>> {
    if points.len() < 3 {
        return None;
    }

    let mut normalized = Vec::with_capacity(points.len());
    for point in points {
        if normalized
            .last()
            .map(|last| !nearly_same_point(*last, point))
            .unwrap_or(true)
        {
            normalized.push(point);
        }
    }

    if normalized.len() >= 2 && nearly_same_point(normalized[0], normalized[normalized.len() - 1]) {
        normalized.pop();
    }

    if normalized.len() < 3 {
        return None;
    }

    Some(normalized)
}

fn sample_circle_loop(center: Point2D, radius: f64, segments: usize) -> Vec<Point2D> {
    let segment_count = segments.max(24);
    (0..segment_count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / segment_count as f64;
            Point2D::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

fn is_full_ellipse(start_angle: f64, end_angle: f64) -> bool {
    let delta = (end_angle - start_angle).rem_euclid(std::f64::consts::TAU);
    delta.abs() <= 1.0e-6 || (std::f64::consts::TAU - delta).abs() <= 1.0e-6
}

fn sample_full_ellipse_loop(
    center: Point2D,
    major_axis: Point2D,
    minor_axis_ratio: f64,
    segments: usize,
) -> Option<Vec<Point2D>> {
    if minor_axis_ratio <= 0.0 {
        return None;
    }

    let major_length = (major_axis.x.powi(2) + major_axis.y.powi(2)).sqrt();
    if major_length <= 1.0e-9 {
        return None;
    }

    let segment_count = segments.max(32);
    let major_unit_x = major_axis.x / major_length;
    let major_unit_y = major_axis.y / major_length;
    let minor_length = major_length * minor_axis_ratio;
    let minor_axis = Point2D::new(-major_unit_y * minor_length, major_unit_x * minor_length);

    let points: Vec<Point2D> = (0..segment_count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / segment_count as f64;
            let cos_angle = angle.cos();
            let sin_angle = angle.sin();
            Point2D::new(
                center.x + major_axis.x * cos_angle + minor_axis.x * sin_angle,
                center.y + major_axis.y * cos_angle + minor_axis.y * sin_angle,
            )
        })
        .collect();

    normalize_hatch_loop(points)
}

fn extract_hatch_loops_from_entity(
    entity: &hycad_core_types::Entity,
) -> Result<Vec<Vec<Point2D>>, String> {
    use hycad_core_types::Entity;

    match entity {
        Entity::Polyline { points, closed, .. } => {
            if !*closed {
                return Err("polyline is not closed".to_string());
            }

            normalize_hatch_loop(points.clone())
                .map(|loop_points| vec![loop_points])
                .ok_or_else(|| "polyline has insufficient unique vertices".to_string())
        }
        Entity::Circle { center, radius, .. } => {
            if *radius <= 0.0 {
                return Err("circle radius must be positive".to_string());
            }

            let loop_points = sample_circle_loop(*center, *radius, 96);
            Ok(vec![loop_points])
        }
        Entity::Ellipse {
            center,
            major_axis,
            minor_axis_ratio,
            start_angle,
            end_angle,
            ..
        } => {
            if !is_full_ellipse(*start_angle, *end_angle) {
                return Err("ellipse arc is open (requires full ellipse)".to_string());
            }

            sample_full_ellipse_loop(*center, *major_axis, *minor_axis_ratio, 120)
                .map(|loop_points| vec![loop_points])
                .ok_or_else(|| "ellipse geometry is invalid".to_string())
        }
        Entity::Solid {
            point1,
            point2,
            point3,
            point4,
            ..
        } => {
            let mut points = vec![*point1, *point2, *point3, *point4];
            if nearly_same_point(*point3, *point4) {
                points.pop();
            }

            normalize_hatch_loop(points)
                .map(|loop_points| vec![loop_points])
                .ok_or_else(|| "solid has degenerate corners".to_string())
        }
        Entity::Hatch { boundary_paths, .. } => {
            let mut loops = Vec::new();
            let mut has_unsupported_edge_paths = false;

            for boundary_path in boundary_paths {
                match boundary_path {
                    hycad_core_types::HatchBoundaryPath::Polyline {
                        vertices, closed, ..
                    } => {
                        if !*closed {
                            continue;
                        }

                        if let Some(loop_points) = normalize_hatch_loop(vertices.clone()) {
                            loops.push(loop_points);
                        }
                    }
                    hycad_core_types::HatchBoundaryPath::Edges(_) => {
                        has_unsupported_edge_paths = true;
                    }
                }
            }

            if loops.is_empty() {
                if has_unsupported_edge_paths {
                    Err("hatch contains edge-based boundaries (not yet supported)".to_string())
                } else {
                    Err("hatch has no closed polyline boundaries".to_string())
                }
            } else {
                Ok(loops)
            }
        }
        Entity::Line { .. }
        | Entity::Arc { .. }
        | Entity::Spline { .. }
        | Entity::ConstructionLine { .. }
        | Entity::Ray { .. }
        | Entity::Leader { .. } => {
            Err("entity is open and cannot be used as a standalone hatch boundary".to_string())
        }
        _ => Err("entity type is not supported for hatch boundary creation".to_string()),
    }
}

pub fn execute_line_command(
    app: &mut CloudApp,
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawLineCommand;
    use hycad_core_types::{Color, LineStyle, Point2D};

    let start = Point2D::new(start_x, start_y);
    let end = Point2D::new(end_x, end_y);
    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let mut style = LineStyle::default();
    style.color = Color::Rgba(255, 255, 255, 255);

    let command = DrawLineCommand::new(start, end, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    web_sys::console::log_1(
        &format!(
            "[CMD] LINE delta: {} added, {} removed",
            delta.added.len(),
            delta.removed.len()
        )
        .into(),
    );

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());

    let geometry = app.scene.get_geometry();
    web_sys::console::log_1(
        &format!("[CMD] Scene now has {} entities", geometry.entities.len()).into(),
    );

    if let Some(renderer) = &mut app.renderer {
        renderer.set_geometry(geometry);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] LINE executed: ({}, {}) to ({}, {})",
            start_x, start_y, end_x, end_y
        )
        .into(),
    );
    Ok(())
}

pub fn execute_circle_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawCircleCommand;
    use hycad_core_types::{Color, LineStyle, Point2D};

    let center = Point2D::new(center_x, center_y);
    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let mut style = LineStyle::default();
    style.color = Color::Rgba(255, 255, 255, 255);

    let command = DrawCircleCommand::new(center, radius, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());

    let geometry = app.scene.get_geometry();
    if let Some(renderer) = &mut app.renderer {
        renderer.set_geometry(geometry);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] CIRCLE executed: center ({}, {}), radius {}",
            center_x, center_y, radius
        )
        .into(),
    );
    Ok(())
}

pub fn execute_arc_command(
    app: &mut CloudApp,
    center_x: f64,
    center_y: f64,
    radius: f64,
    start_angle: f64,
    end_angle: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawArcCommand;
    use hycad_core_types::{LineStyle, Point2D};

    let center = Point2D::new(center_x, center_y);
    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let style = LineStyle::default();

    let command = DrawArcCommand::new(center, radius, start_angle, end_angle, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());

    let geometry = app.scene.get_geometry();
    if let Some(renderer) = &mut app.renderer {
        renderer.set_geometry(geometry);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] ARC executed: center ({}, {}), radius {}",
            center_x, center_y, radius
        )
        .into(),
    );
    Ok(())
}

pub fn execute_rectangle_command(
    app: &mut CloudApp,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawRectangleCommand;
    use hycad_core_types::{LineStyle, Point2D};

    let corner1 = Point2D::new(x1, y1);
    let corner2 = Point2D::new(x2, y2);
    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let style = LineStyle::default();

    let command = DrawRectangleCommand::new(corner1, corner2, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());

    let geometry = app.scene.get_geometry();
    if let Some(renderer) = &mut app.renderer {
        renderer.set_geometry(geometry);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] RECTANGLE executed: ({}, {}) to ({}, {})",
            x1, y1, x2, y2
        )
        .into(),
    );
    Ok(())
}

pub fn execute_polyline_command(
    app: &mut CloudApp,
    points_json: &str,
    closed: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawPolylineCommand;
    use hycad_core_types::{LineStyle, Point2D};

    let points_data: Vec<serde_json::Value> = serde_json::from_str(points_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid points JSON: {:?}", e)))?;

    let points: Vec<Point2D> = points_data
        .iter()
        .filter_map(|p| {
            let x = p.get("x")?.as_f64()?;
            let y = p.get("y")?.as_f64()?;
            Some(Point2D::new(x, y))
        })
        .collect();

    if points.len() < 2 {
        return Err(JsValue::from_str("Polyline requires at least 2 points"));
    }

    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let style = LineStyle::default();

    let command = DrawPolylineCommand::new(points.clone(), closed, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());
    if let Some(renderer) = &mut app.renderer {
        renderer.update_geometry(delta);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] POLYLINE executed: {} points, closed={}",
            points.len(),
            closed
        )
        .into(),
    );
    Ok(())
}

pub fn execute_point_command(
    app: &mut CloudApp,
    x: f64,
    y: f64,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawPointCommand;
    use hycad_core_types::{Color, LineStyle, Point2D};

    let position = Point2D::new(x, y);
    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let mut style = LineStyle::default();
    style.color = Color::Rgba(255, 255, 255, 255);

    let command = DrawPointCommand::new(position, style, layer_name);
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());
    if let Some(renderer) = &mut app.renderer {
        renderer.update_geometry(delta);
    }

    app.render()?;
    web_sys::console::log_1(&format!("[CMD] POINT executed: ({x}, {y})").into());
    Ok(())
}

pub fn execute_hatch_command(
    app: &mut CloudApp,
    boundary_points_json: &str,
    pattern_name: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> Result<(), JsValue> {
    use hycad_commands::DrawHatchCommand;
    use hycad_core_types::{Color, LineStyle, Point2D};

    let points_data: Vec<serde_json::Value> = serde_json::from_str(boundary_points_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid boundary JSON: {:?}", e)))?;

    let points: Vec<Point2D> = points_data
        .iter()
        .filter_map(|point| {
            let x = point.get("x")?.as_f64()?;
            let y = point.get("y")?.as_f64()?;
            Some(Point2D::new(x, y))
        })
        .collect();

    if points.len() < 3 {
        return Err(JsValue::from_str(
            "Hatch boundary requires at least 3 points",
        ));
    }

    let layer_name = layer.unwrap_or_else(|| "0".to_string());
    let mut style = LineStyle::default();
    style.color = Color::Rgba(255, 255, 255, 255);

    let hatch_pattern = pattern_name
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            if solid {
                "SOLID".to_string()
            } else {
                "ANSI31".to_string()
            }
        });

    let command = DrawHatchCommand::new(
        vec![points.clone()],
        hatch_pattern,
        solid,
        style,
        layer_name,
    );
    let trait_command: Box<dyn hycad_commands::Command> = Box::new(command);

    let delta = app
        .command_manager
        .execute_command(trait_command)
        .map_err(|e| JsValue::from_str(&format!("Command error: {:?}", e)))?;

    app.apply_delta_to_store(&delta)?;
    app.scene.apply_delta(delta.clone());
    if let Some(renderer) = &mut app.renderer {
        renderer.update_geometry(delta);
    }

    app.render()?;
    web_sys::console::log_1(
        &format!(
            "[CMD] HATCH executed: {} boundary points, solid={}",
            points.len(),
            solid
        )
        .into(),
    );
    Ok(())
}

pub fn execute_hatch_from_selection(
    app: &mut CloudApp,
    pattern_name: Option<String>,
    solid: bool,
    layer: Option<String>,
) -> JsValue {
    use hycad_commands::DrawHatchCommand;
    use hycad_core_types::{Color, Entity, LineStyle};

    let (selected_ids, selected_entities) = editing::collect_selected_entities(app);
    let selected_count = selected_ids.len();

    if selected_count == 0 {
        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "hatch",
            "message": "Select at least one closed boundary object first",
            "selected_count": selected_count,
            "path_count": 0,
            "island_count": 0,
            "skipped_count": 0,
        }))
        .unwrap();
    }

    let mut boundary_paths = Vec::<Vec<Point2D>>::new();
    let mut contributing_entities = 0usize;
    let mut skipped_reasons = Vec::<String>::new();
    let mut target_layer = layer;

    for entity_id in &selected_ids {
        let Some(entity) = selected_entities.get(entity_id) else {
            continue;
        };

        if target_layer.is_none() {
            target_layer = Some(entity.layer().to_string());
        }

        match extract_hatch_loops_from_entity(entity) {
            Ok(mut loops) => {
                if loops.is_empty() {
                    skipped_reasons.push(format!(
                        "{} has no closed boundary loop",
                        selection::get_entity_type_name(entity)
                    ));
                    continue;
                }

                contributing_entities += 1;
                boundary_paths.append(&mut loops);
            }
            Err(reason) => skipped_reasons.push(format!(
                "{}: {}",
                selection::get_entity_type_name(entity),
                reason
            )),
        }
    }

    if boundary_paths.is_empty() {
        let detail = skipped_reasons
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ");
        let message = if detail.is_empty() {
            "No valid closed boundary objects selected".to_string()
        } else {
            format!("No valid closed boundary objects selected ({})", detail)
        };

        return serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "hatch",
            "message": message,
            "selected_count": selected_count,
            "path_count": 0,
            "island_count": 0,
            "skipped_count": skipped_reasons.len(),
            "skipped": skipped_reasons,
        }))
        .unwrap();
    }

    let layer_name = target_layer.unwrap_or_else(|| "0".to_string());
    let mut style = LineStyle::default();
    style.color = Color::Rgba(255, 255, 255, 255);

    let hatch_pattern = pattern_name
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            if solid {
                "SOLID".to_string()
            } else {
                "ANSI31".to_string()
            }
        });

    let command = DrawHatchCommand::new(boundary_paths, hatch_pattern, solid, style, layer_name);

    match editing::execute_edit_command(app, Box::new(command)) {
        Ok(delta) => {
            let mut created_hatch_id = None;
            let mut path_count = 0usize;
            let mut island_count = 0usize;

            for entity in &delta.added {
                if let Entity::Hatch {
                    id,
                    boundary_paths,
                    boundary_semantics,
                    ..
                } = entity
                {
                    created_hatch_id = Some(*id);
                    path_count = boundary_paths.len();
                    island_count = boundary_semantics
                        .iter()
                        .filter(|semantic| semantic.is_island)
                        .count();
                    break;
                }
            }

            if let Some(hatch_id) = created_hatch_id {
                let mut selection = HashSet::new();
                selection.insert(hatch_id);
                app.app_state.set_selected_entities(selection);
                selection::sync_selection_highlights(app);
                selection::schedule_selection_redraw(app);
            }

            let skipped_count = skipped_reasons.len();
            let mut message = format!(
                "Hatch created from {} boundary object(s), {} path(s)",
                contributing_entities, path_count
            );
            if island_count > 0 {
                message.push_str(&format!(", {} island(s)", island_count));
            }
            if skipped_count > 0 {
                message.push_str(&format!(" ({} skipped)", skipped_count));
            }

            serde_wasm_bindgen::to_value(&serde_json::json!({
                "success": true,
                "command": "hatch",
                "message": message,
                "selected_count": selected_count,
                "object_count": contributing_entities,
                "path_count": path_count,
                "island_count": island_count,
                "skipped_count": skipped_count,
                "skipped": skipped_reasons,
            }))
            .unwrap()
        }
        Err(error) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "success": false,
            "command": "hatch",
            "message": error
                .as_string()
                .unwrap_or_else(|| "HATCH command failed".to_string()),
            "selected_count": selected_count,
            "path_count": 0,
            "island_count": 0,
            "skipped_count": skipped_reasons.len(),
            "skipped": skipped_reasons,
        }))
        .unwrap(),
    }
}
