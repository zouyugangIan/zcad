use hycad_controller::{AppController, SelectionModifier, UserAction};
use hycad_core_types::{Entity, LineStyle, Point2D};
use uuid::Uuid;

fn make_line(id: u128, start: Point2D, end: Point2D) -> Entity {
    Entity::Line {
        id: Uuid::from_u128(id),
        start,
        end,
        style: LineStyle::default(),
        layer: "0".to_string(),
    }
}

#[test]
fn regression_point_and_box_selection_semantics() {
    let mut controller = AppController::new();
    controller.document_mut().add_entity(make_line(
        1,
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 0.0),
    ));
    controller.document_mut().add_entity(make_line(
        2,
        Point2D::new(20.0, 0.0),
        Point2D::new(30.0, 0.0),
    ));

    // Replace-select first line.
    controller
        .handle_action(UserAction::SelectAtPoint {
            x: 2.0,
            y: 0.0,
            modifier: SelectionModifier::Replace,
        })
        .expect("point select replace");
    assert_eq!(controller.selection().count(), 1);

    // Add-select second line.
    controller
        .handle_action(UserAction::SelectAtPoint {
            x: 22.0,
            y: 0.0,
            modifier: SelectionModifier::Add,
        })
        .expect("point select add");
    assert_eq!(controller.selection().count(), 2);

    // Toggle first line off.
    controller
        .handle_action(UserAction::SelectAtPoint {
            x: 2.0,
            y: 0.0,
            modifier: SelectionModifier::Toggle,
        })
        .expect("point select toggle");
    assert_eq!(controller.selection().count(), 1);

    // Crossing box should select both when drag is right-to-left.
    controller
        .handle_action(UserAction::SelectInBox {
            start: Point2D::new(35.0, 5.0),
            end: Point2D::new(-5.0, -5.0),
            modifier: SelectionModifier::Replace,
        })
        .expect("crossing selection");
    assert_eq!(controller.selection().count(), 2);
}

#[test]
fn regression_command_lifecycle_with_undo_redo_and_cancel() {
    let mut controller = AppController::new();
    let entity = make_line(10, Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
    let entity_id = entity.id();
    controller.document_mut().add_entity(entity);

    // Start by selecting one entity.
    controller
        .handle_action(UserAction::SelectAtPoint {
            x: 3.0,
            y: 0.0,
            modifier: SelectionModifier::Replace,
        })
        .expect("select entity");
    assert_eq!(controller.selection().count(), 1);

    // Execute move command, then undo and redo.
    controller
        .handle_action(UserAction::MoveSelection {
            offset: Point2D::new(5.0, 5.0),
        })
        .expect("move selection");
    assert!(controller.can_undo());

    controller
        .handle_action(UserAction::Undo)
        .expect("undo move");
    if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
        assert!((start.x - 0.0).abs() < 0.001);
        assert!((start.y - 0.0).abs() < 0.001);
    } else {
        panic!("entity should remain a line after undo");
    }

    controller
        .handle_action(UserAction::Redo)
        .expect("redo move");
    if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
        assert!((start.x - 5.0).abs() < 0.001);
        assert!((start.y - 5.0).abs() < 0.001);
    } else {
        panic!("entity should remain a line after redo");
    }

    // Cancel path maps to clear-selection in controller-level semantics.
    controller
        .handle_action(UserAction::ClearSelection)
        .expect("clear selection");
    assert!(controller.selection().is_empty());
}
