//! Property-based tests for editing commands
//!
//! **Feature: architecture-refactoring, Property 13: Move Command Correctness**
//! **Feature: architecture-refactoring, Property 14: Copy Command Correctness**
//! **Feature: architecture-refactoring, Property 15: Delete Command Correctness**
//! **Feature: architecture-refactoring, Property 16: Empty Selection Error**

use proptest::prelude::*;
use uuid::Uuid;

use hycad_controller::{
    CopyCommand, DeleteCommand, DocumentCommand, MoveCommand,
    SelectionState,
};
use hycad_core_types::{Entity, LineStyle, Point2D};
use hycad_model::Document;

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random offset (smaller range for testing)
fn arb_offset() -> impl Strategy<Value = Point2D> {
    (-100.0..100.0, -100.0..100.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random Line entity
fn arb_line() -> impl Strategy<Value = Entity> {
    (arb_point2d(), arb_point2d()).prop_map(|(start, end)| Entity::Line {
        id: Uuid::new_v4(),
        start,
        end,
        style: LineStyle::default(),
        layer: "0".to_string(),
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 13: Move Command Correctness**
    /// **Validates: Requirements 6.1**
    ///
    /// For any non-empty SelectionState and offset, executing Move SHALL translate
    /// all selected entities by the offset.
    #[test]
    fn prop_move_translates_entities(
        start in arb_point2d(),
        end in arb_point2d(),
        offset in arb_offset()
    ) {
        let mut doc = Document::new();
        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start,
            end,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = MoveCommand::from_selection(&selection, offset).unwrap();
        cmd.execute(&mut doc).unwrap();

        if let Some(Entity::Line { start: new_start, end: new_end, .. }) = doc.get_entity(entity_id) {
            prop_assert!((new_start.x - (start.x + offset.x)).abs() < 0.001);
            prop_assert!((new_start.y - (start.y + offset.y)).abs() < 0.001);
            prop_assert!((new_end.x - (end.x + offset.x)).abs() < 0.001);
            prop_assert!((new_end.y - (end.y + offset.y)).abs() < 0.001);
        } else {
            prop_assert!(false, "Entity not found");
        }
    }

    /// **Feature: architecture-refactoring, Property 13: Move Command Correctness**
    /// **Validates: Requirements 6.1**
    ///
    /// For any Move command, undo SHALL restore entities to original positions.
    #[test]
    fn prop_move_undo_restores_position(
        start in arb_point2d(),
        end in arb_point2d(),
        offset in arb_offset()
    ) {
        let mut doc = Document::new();
        let entity = Entity::Line {
            id: Uuid::new_v4(),
            start,
            end,
            style: LineStyle::default(),
            layer: "0".to_string(),
        };
        let entity_id = entity.id();
        doc.add_entity(entity);

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = MoveCommand::from_selection(&selection, offset).unwrap();
        cmd.execute(&mut doc).unwrap();
        cmd.undo(&mut doc).unwrap();

        if let Some(Entity::Line { start: restored_start, end: restored_end, .. }) = doc.get_entity(entity_id) {
            prop_assert!((restored_start.x - start.x).abs() < 0.001);
            prop_assert!((restored_start.y - start.y).abs() < 0.001);
            prop_assert!((restored_end.x - end.x).abs() < 0.001);
            prop_assert!((restored_end.y - end.y).abs() < 0.001);
        } else {
            prop_assert!(false, "Entity not found");
        }
    }

    /// **Feature: architecture-refactoring, Property 14: Copy Command Correctness**
    /// **Validates: Requirements 6.2**
    ///
    /// For any non-empty SelectionState and offset, executing Copy SHALL create
    /// duplicates of all selected entities at the offset positions.
    #[test]
    fn prop_copy_creates_duplicates(entity in arb_line(), offset in arb_offset()) {
        let mut doc = Document::new();
        let entity_id = entity.id();
        doc.add_entity(entity);
        let initial_count = doc.entity_count();

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = CopyCommand::from_selection(&selection, offset).unwrap();
        cmd.execute(&mut doc).unwrap();

        prop_assert_eq!(doc.entity_count(), initial_count + 1);
    }

    /// **Feature: architecture-refactoring, Property 14: Copy Command Correctness**
    /// **Validates: Requirements 6.2**
    ///
    /// For any Copy command, undo SHALL remove all created duplicates.
    #[test]
    fn prop_copy_undo_removes_duplicates(entity in arb_line(), offset in arb_offset()) {
        let mut doc = Document::new();
        let entity_id = entity.id();
        doc.add_entity(entity);
        let initial_count = doc.entity_count();

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = CopyCommand::from_selection(&selection, offset).unwrap();
        cmd.execute(&mut doc).unwrap();
        cmd.undo(&mut doc).unwrap();

        prop_assert_eq!(doc.entity_count(), initial_count);
    }

    /// **Feature: architecture-refactoring, Property 15: Delete Command Correctness**
    /// **Validates: Requirements 6.3**
    ///
    /// For any non-empty SelectionState, executing Delete SHALL remove all
    /// selected entities from the Document.
    #[test]
    fn prop_delete_removes_entities(entity in arb_line()) {
        let mut doc = Document::new();
        let entity_id = entity.id();
        doc.add_entity(entity);

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = DeleteCommand::from_selection(&selection).unwrap();
        cmd.execute(&mut doc).unwrap();

        prop_assert!(!doc.contains_entity(&entity_id));
        prop_assert_eq!(doc.entity_count(), 0);
    }

    /// **Feature: architecture-refactoring, Property 15: Delete Command Correctness**
    /// **Validates: Requirements 6.3**
    ///
    /// For any Delete command, undo SHALL restore all deleted entities.
    #[test]
    fn prop_delete_undo_restores_entities(entity in arb_line()) {
        let mut doc = Document::new();
        let entity_id = entity.id();
        doc.add_entity(entity);

        let mut selection = SelectionState::new();
        selection.add(entity_id);

        let mut cmd = DeleteCommand::from_selection(&selection).unwrap();
        cmd.execute(&mut doc).unwrap();
        cmd.undo(&mut doc).unwrap();

        prop_assert!(doc.contains_entity(&entity_id));
        prop_assert_eq!(doc.entity_count(), 1);
    }

    /// **Feature: architecture-refactoring, Property 16: Empty Selection Error**
    /// **Validates: Requirements 6.5**
    ///
    /// For any editing command with empty SelectionState, the command SHALL
    /// return an error without modifying the Document.
    #[test]
    fn prop_empty_selection_returns_error(offset in arb_offset()) {
        let selection = SelectionState::new();

        let move_result = MoveCommand::from_selection(&selection, offset);
        prop_assert!(move_result.is_err());

        let copy_result = CopyCommand::from_selection(&selection, offset);
        prop_assert!(copy_result.is_err());

        let delete_result = DeleteCommand::from_selection(&selection);
        prop_assert!(delete_result.is_err());
    }

    /// **Feature: architecture-refactoring, Property 13-15: Multiple Entity Operations**
    /// **Validates: Requirements 6.1, 6.2, 6.3**
    ///
    /// For multiple selected entities, commands SHALL operate on all of them.
    #[test]
    fn prop_commands_operate_on_multiple_entities(
        entities in prop::collection::vec(arb_line(), 2..5),
        offset in arb_offset()
    ) {
        let mut doc = Document::new();
        let mut selection = SelectionState::new();
        
        for entity in &entities {
            let id = entity.id();
            doc.add_entity(entity.clone());
            selection.add(id);
        }
        let initial_count = doc.entity_count();

        // Test Move
        let mut move_cmd = MoveCommand::from_selection(&selection, offset).unwrap();
        move_cmd.execute(&mut doc).unwrap();
        prop_assert_eq!(doc.entity_count(), initial_count);
        move_cmd.undo(&mut doc).unwrap();

        // Test Copy
        let mut copy_cmd = CopyCommand::from_selection(&selection, offset).unwrap();
        copy_cmd.execute(&mut doc).unwrap();
        prop_assert_eq!(doc.entity_count(), initial_count * 2);
        copy_cmd.undo(&mut doc).unwrap();
        prop_assert_eq!(doc.entity_count(), initial_count);

        // Test Delete
        let mut delete_cmd = DeleteCommand::from_selection(&selection).unwrap();
        delete_cmd.execute(&mut doc).unwrap();
        prop_assert_eq!(doc.entity_count(), 0);
        delete_cmd.undo(&mut doc).unwrap();
        prop_assert_eq!(doc.entity_count(), initial_count);
    }
}
