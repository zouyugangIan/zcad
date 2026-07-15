use hycad_core::{
    BatchManager, BoundingBox, Entity, GeometryData, Layer, LineStyle, Point2D, TextAlignment,
    TextStyle,
};
use uuid::Uuid;

fn make_text(layer: &str, x: f64, y: f64, content: &str, height: f64) -> Entity {
    Entity::Text {
        id: Uuid::new_v4(),
        position: Point2D::new(x, y),
        content: content.to_string(),
        height,
        rotation: 0.0,
        style: LineStyle::default(),
        layer: layer.to_string(),
        text_style: None,
    }
}

#[test]
fn text_culling_matches_full_cull_and_respects_visibility() {
    let mut geometry = GeometryData::new();

    let mut visible_layer = Layer::new("visible".to_string());
    visible_layer.visible = true;
    geometry.add_layer(visible_layer);

    let mut hidden_layer = Layer::new("hidden".to_string());
    hidden_layer.visible = false;
    geometry.add_layer(hidden_layer);

    // Visible text inside bounds
    let text_in = make_text("visible", 10.0, 10.0, "A", 10.0);
    let text_in_id = text_in.id();
    geometry.add_entity(text_in);

    // Visible text outside bounds
    let text_out = make_text("visible", 1000.0, 1000.0, "B", 10.0);
    let text_out_id = text_out.id();
    geometry.add_entity(text_out);

    // Hidden layer text inside bounds (should be culled out)
    let text_hidden = make_text("hidden", 20.0, 20.0, "C", 10.0);
    let text_hidden_id = text_hidden.id();
    geometry.add_entity(text_hidden);

    // Add non-text entities to ensure they don't affect text-only culling
    geometry.add_entity(Entity::Line {
        id: Uuid::new_v4(),
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(100.0, 0.0),
        style: LineStyle::default(),
        layer: "visible".to_string(),
    });
    geometry.add_entity(Entity::Circle {
        id: Uuid::new_v4(),
        center: Point2D::new(50.0, 50.0),
        radius: 5.0,
        style: LineStyle::default(),
        layer: "visible".to_string(),
    });

    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);

    let view_bounds = BoundingBox::new(Point2D::new(0.0, 0.0), Point2D::new(100.0, 100.0));

    let (_, _, full_texts) = batch_manager.cull_to_bounds(&view_bounds);
    let text_only = batch_manager.cull_texts_to_bounds(&view_bounds);

    let mut full_ids: Vec<_> = full_texts.iter().map(|e| e.id()).collect();
    let mut text_only_ids: Vec<_> = text_only.iter().map(|e| e.id()).collect();
    full_ids.sort();
    text_only_ids.sort();

    assert_eq!(full_ids, text_only_ids);
    assert!(full_ids.contains(&text_in_id));
    assert!(!full_ids.contains(&text_out_id));
    assert!(!full_ids.contains(&text_hidden_id));
}

#[test]
fn p2_text_culling_reuses_output_buffer_capacity() {
    let mut geometry = GeometryData::new();

    let mut visible_layer = Layer::new("visible".to_string());
    visible_layer.visible = true;
    geometry.add_layer(visible_layer);

    let text_count = 200;
    for i in 0..text_count {
        geometry.add_entity(make_text("visible", (i as f64) * 10.0, 5.0, "T", 10.0));
    }

    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);

    let view_bounds = BoundingBox::new(Point2D::new(-10.0, -10.0), Point2D::new(10_000.0, 10.0));

    let mut output = Vec::with_capacity(text_count);
    let initial_ptr = output.as_ptr();
    let initial_capacity = output.capacity();

    batch_manager.cull_texts_to_bounds_into(&view_bounds, &mut output);
    assert_eq!(output.len(), text_count);
    assert_eq!(output.as_ptr(), initial_ptr);

    output.clear();
    batch_manager.cull_texts_to_bounds_into(&view_bounds, &mut output);
    assert_eq!(output.len(), text_count);
    assert_eq!(output.as_ptr(), initial_ptr);
    assert_eq!(output.capacity(), initial_capacity);
}

#[test]
fn text_culling_keeps_rotated_or_right_aligned_ink_with_offscreen_anchor() {
    let mut geometry = GeometryData::new();
    geometry.add_layer(Layer::new("visible".to_string()));

    let mut text = make_text("visible", 110.0, 50.0, "RIGHT ALIGNED", 10.0);
    if let Entity::Text {
        rotation,
        text_style,
        ..
    } = &mut text
    {
        *rotation = std::f64::consts::FRAC_PI_4;
        *text_style = Some(TextStyle::default().with_alignment(TextAlignment::Right));
    }
    let text_id = text.id();
    geometry.add_entity(text);

    let mut batch_manager = BatchManager::new();
    batch_manager.update_from_geometry(&geometry);
    let visible = batch_manager.cull_texts_to_bounds(&BoundingBox::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(100.0, 100.0),
    ));

    assert!(visible.iter().any(|entity| entity.id() == text_id));
}
