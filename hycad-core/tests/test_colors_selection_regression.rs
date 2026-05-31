use hycad_core::{BatchManager, Color, Entity, EntityId, GeometryData, Layer, LineStyle, Point2D};
use uuid::Uuid;

fn test_colors_geometry() -> (GeometryData, Vec<EntityId>, Vec<EntityId>) {
    let mut geometry = GeometryData::new();
    for (name, color) in [
        ("0", Color::Index(7)),
        ("RED", Color::Index(1)),
        ("YELLOW", Color::Index(2)),
        ("GREEN", Color::Index(3)),
        ("CYAN", Color::Index(4)),
        ("BLUE", Color::Index(5)),
    ] {
        geometry
            .layers
            .insert(name.to_string(), Layer::with_color(name.to_string(), color));
    }

    let line_specs = [
        ("RED", Color::Index(1), 0.0),
        ("YELLOW", Color::Index(2), 20.0),
        ("GREEN", Color::Index(3), 40.0),
        ("CYAN", Color::Index(4), 60.0),
        ("BLUE", Color::Index(5), 80.0),
        ("RED", Color::ByLayer, 100.0),
    ];

    let mut line_ids = Vec::new();
    for (index, (layer, color, y)) in line_specs.into_iter().enumerate() {
        let id = Uuid::from_u128((index + 1) as u128);
        line_ids.push(id);
        geometry.add_entity(Entity::Line {
            id,
            start: Point2D::new(0.0, y),
            end: Point2D::new(100.0, y),
            style: LineStyle {
                color,
                ..Default::default()
            },
            layer: layer.to_string(),
        });
    }

    let circle_specs = [
        ("YELLOW", Color::Index(2), 150.0),
        ("GREEN", Color::ByLayer, 250.0),
    ];

    let mut circle_ids = Vec::new();
    for (index, (layer, color, x)) in circle_specs.into_iter().enumerate() {
        let id = Uuid::from_u128((100 + index + 1) as u128);
        circle_ids.push(id);
        geometry.add_entity(Entity::Circle {
            id,
            center: Point2D::new(x, 50.0),
            radius: 30.0,
            style: LineStyle {
                color,
                ..Default::default()
            },
            layer: layer.to_string(),
        });
    }

    (geometry, line_ids, circle_ids)
}

fn assert_rgba(actual: [f32; 4], expected: [f32; 4]) {
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert!((actual - expected).abs() <= f32::EPSILON);
    }
}

#[test]
fn test_colors_batch_preserves_color_instances() {
    let (geometry, _, _) = test_colors_geometry();
    let mut batch = BatchManager::new();
    batch.update_from_geometry(&geometry);

    let (lines, circles, triangles) = batch.get_all_combined_instances_ref();
    assert_eq!(lines.len(), 6);
    assert_eq!(circles.len(), 2);
    assert_eq!(triangles.len(), 0);

    let mut lines_by_y: Vec<_> = lines
        .iter()
        .map(|line| (line.start[1] as i32, line.color))
        .collect();
    lines_by_y.sort_by_key(|(y, _)| *y);
    let expected_lines = [
        (0, [1.0, 0.0, 0.0, 1.0]),
        (20, [1.0, 1.0, 0.0, 1.0]),
        (40, [0.0, 1.0, 0.0, 1.0]),
        (60, [0.0, 1.0, 1.0, 1.0]),
        (80, [0.0, 0.0, 1.0, 1.0]),
        (100, [1.0, 0.0, 0.0, 1.0]),
    ];
    for ((actual_y, actual_color), (expected_y, expected_color)) in
        lines_by_y.into_iter().zip(expected_lines)
    {
        assert_eq!(actual_y, expected_y);
        assert_rgba(actual_color, expected_color);
    }

    let mut circles_by_x: Vec<_> = circles
        .iter()
        .map(|circle| (circle.center[0] as i32, circle.color))
        .collect();
    circles_by_x.sort_by_key(|(x, _)| *x);
    let expected_circles = [(150, [1.0, 1.0, 0.0, 1.0]), (250, [0.0, 1.0, 0.0, 1.0])];
    for ((actual_x, actual_color), (expected_x, expected_color)) in
        circles_by_x.into_iter().zip(expected_circles)
    {
        assert_eq!(actual_x, expected_x);
        assert_rgba(actual_color, expected_color);
    }
}

#[test]
fn test_colors_selection_ranges_do_not_drop_base_geometry() {
    let (geometry, line_ids, circle_ids) = test_colors_geometry();
    let mut batch = BatchManager::new();
    batch.update_from_geometry(&geometry);

    for id in &line_ids {
        let (start, count) = batch
            .combined_line_range_for_entity(id)
            .expect("line entity should have a visible selection range");
        assert!(start < 6);
        assert_eq!(count, 1);
    }

    for id in &circle_ids {
        let index = batch
            .combined_circle_index_for_entity(id)
            .expect("circle entity should have a visible selection index");
        assert!(index < 2);
    }

    let (lines, circles, triangles) = batch.get_all_combined_instances_ref();
    assert_eq!(lines.len(), 6);
    assert_eq!(circles.len(), 2);
    assert_eq!(triangles.len(), 0);
}
