use hycad_commands::{
    CommandError, CommandManager, Entity, GeometryDelta, LineStyle, MoveCommand, Point2D,
    TrimCommand,
};
use std::collections::HashMap;
use uuid::Uuid;

fn move_line(offset_x: f64) -> (Uuid, MoveCommand) {
    let id = Uuid::new_v4();
    let entity = Entity::Line {
        id,
        start: Point2D::new(0.0, 0.0),
        end: Point2D::new(10.0, 0.0),
        style: LineStyle::default(),
        layer: "0".to_string(),
    };
    let command = MoveCommand::single(id, Point2D::new(offset_x, 0.0))
        .with_original_entities(HashMap::from([(id, entity)]));
    (id, command)
}

fn assert_line(delta: &GeometryDelta, expected_id: Uuid, start_x: f64, end_x: f64) {
    assert!(delta.added.is_empty());
    assert!(delta.removed.is_empty());
    assert_eq!(delta.modified.len(), 1);
    assert_eq!(delta.modified[0].0, expected_id);
    match &delta.modified[0].1 {
        Entity::Line { id, start, end, .. } => {
            assert_eq!(*id, expected_id);
            assert_eq!(*start, Point2D::new(start_x, 0.0));
            assert_eq!(*end, Point2D::new(end_x, 0.0));
        }
        entity => panic!("Expected a line, got {entity:?}"),
    }
}

#[test]
fn invalid_trim_does_not_block_a_valid_move_or_its_history() {
    let mut manager = CommandManager::new();
    let invalid_trim = TrimCommand::new(Vec::new(), Vec::new(), Vec::new());

    assert!(matches!(
        manager.execute_command(Box::new(invalid_trim)),
        Err(CommandError::ValidationFailed(_))
    ));
    assert_eq!(manager.history_size(), 0);

    let (id, command) = move_line(5.0);
    let delta = manager.execute_command(Box::new(command)).unwrap();
    assert_line(&delta, id, 5.0, 15.0);
    assert!(manager.can_undo());
    assert_line(&manager.undo().unwrap().unwrap(), id, 0.0, 10.0);
    assert!(manager.can_redo());
    assert_line(&manager.redo().unwrap().unwrap(), id, 5.0, 15.0);
}

#[test]
fn validation_failure_preserves_both_history_branches() {
    let mut manager = CommandManager::new();
    let (first_id, first_command) = move_line(2.0);
    let (second_id, second_command) = move_line(4.0);
    manager.execute_command(Box::new(first_command)).unwrap();
    manager.execute_command(Box::new(second_command)).unwrap();
    manager.undo().unwrap().unwrap();
    let undo_description = manager.undo_description();
    let redo_description = manager.redo_description();

    assert!(matches!(
        manager.execute_command(Box::new(TrimCommand::new(
            Vec::new(),
            Vec::new(),
            Vec::new()
        ))),
        Err(CommandError::ValidationFailed(_))
    ));

    assert_eq!(manager.history_size(), 1);
    assert_eq!(manager.undo_description(), undo_description);
    assert_eq!(manager.redo_description(), redo_description);
    assert!(manager.can_undo());
    assert!(manager.can_redo());
    assert_line(&manager.redo().unwrap().unwrap(), second_id, 4.0, 14.0);
    assert_line(&manager.undo().unwrap().unwrap(), second_id, 0.0, 10.0);
    assert_line(&manager.undo().unwrap().unwrap(), first_id, 0.0, 10.0);
}
