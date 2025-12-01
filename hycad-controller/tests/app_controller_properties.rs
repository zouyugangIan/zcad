//! Property-based tests for AppController
//!
//! **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**

use proptest::prelude::*;
use uuid::Uuid;

use hycad_controller::{AppController, SelectionModifier, UserAction};
use hycad_core_types::{Entity, LineStyle, Point2D};

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Generate a random offset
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

/// Generate a random SelectionModifier
fn arb_selection_modifier() -> impl Strategy<Value = SelectionModifier> {
    prop_oneof![
        Just(SelectionModifier::Replace),
        Just(SelectionModifier::Add),
        Just(SelectionModifier::Toggle),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any SelectAll action, the AppController SHALL select all entities.
    #[test]
    fn prop_select_all_selects_all_entities(entities in prop::collection::vec(arb_line(), 1..10)) {
        let mut controller = AppController::new();
        
        for entity in &entities {
            controller.document_mut().add_entity(entity.clone());
        }
        
        let result = controller.handle_action(UserAction::SelectAll);
        
        prop_assert!(result.is_ok());
        prop_assert_eq!(controller.selection().count(), entities.len());
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any ClearSelection action, the AppController SHALL clear the selection.
    #[test]
    fn prop_clear_selection_clears(entities in prop::collection::vec(arb_line(), 1..10)) {
        let mut controller = AppController::new();
        
        for entity in &entities {
            let id = entity.id();
            controller.document_mut().add_entity(entity.clone());
            controller.selection_mut().add(id);
        }
        prop_assert!(!controller.selection().is_empty());
        
        let result = controller.handle_action(UserAction::ClearSelection);
        
        prop_assert!(result.is_ok());
        prop_assert!(controller.selection().is_empty());
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any MoveSelection action with selected entities, the AppController SHALL
    /// translate entities and enable undo.
    #[test]
    fn prop_move_selection_enables_undo(entity in arb_line(), offset in arb_offset()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        
        let result = controller.handle_action(UserAction::MoveSelection { offset });
        
        prop_assert!(result.is_ok());
        prop_assert!(controller.can_undo());
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any CopySelection action with selected entities, the AppController SHALL
    /// create duplicates and enable undo.
    #[test]
    fn prop_copy_selection_creates_duplicates(entity in arb_line(), offset in arb_offset()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        let initial_count = controller.document().entity_count();
        
        let result = controller.handle_action(UserAction::CopySelection { offset });
        
        prop_assert!(result.is_ok());
        prop_assert_eq!(controller.document().entity_count(), initial_count + 1);
        prop_assert!(controller.can_undo());
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any DeleteSelection action with selected entities, the AppController SHALL
    /// remove entities and clear selection.
    #[test]
    fn prop_delete_selection_removes_and_clears(entity in arb_line()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        
        let result = controller.handle_action(UserAction::DeleteSelection);
        
        prop_assert!(result.is_ok());
        prop_assert_eq!(controller.document().entity_count(), 0);
        prop_assert!(controller.selection().is_empty());
        prop_assert!(controller.can_undo());
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any Undo action after a command, the AppController SHALL reverse the effect.
    #[test]
    fn prop_undo_reverses_move(entity in arb_line(), offset in arb_offset()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        
        // Get original position
        let original_start = if let Entity::Line { start, .. } = &entity {
            *start
        } else {
            return Ok(());
        };
        
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        
        controller.handle_action(UserAction::MoveSelection { offset }).unwrap();
        controller.handle_action(UserAction::Undo).unwrap();
        
        if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
            prop_assert!((start.x - original_start.x).abs() < 0.001);
            prop_assert!((start.y - original_start.y).abs() < 0.001);
        }
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For any Redo action after undo, the AppController SHALL restore the effect.
    #[test]
    fn prop_redo_restores_move(entity in arb_line(), offset in arb_offset()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        
        // Get original position
        let original_start = if let Entity::Line { start, .. } = &entity {
            *start
        } else {
            return Ok(());
        };
        
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        
        controller.handle_action(UserAction::MoveSelection { offset }).unwrap();
        controller.handle_action(UserAction::Undo).unwrap();
        controller.handle_action(UserAction::Redo).unwrap();
        
        if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
            prop_assert!((start.x - (original_start.x + offset.x)).abs() < 0.001);
            prop_assert!((start.y - (original_start.y + offset.y)).abs() < 0.001);
        }
    }

    /// **Feature: architecture-refactoring, Property 11: UserAction to Command Translation**
    /// **Validates: Requirements 4.2**
    ///
    /// For editing actions with empty selection, the AppController SHALL return an error.
    #[test]
    fn prop_editing_with_empty_selection_fails(offset in arb_offset()) {
        let mut controller = AppController::new();
        
        let move_result = controller.handle_action(UserAction::MoveSelection { offset });
        prop_assert!(move_result.is_err());
        
        let copy_result = controller.handle_action(UserAction::CopySelection { offset });
        prop_assert!(copy_result.is_err());
        
        let delete_result = controller.handle_action(UserAction::DeleteSelection);
        prop_assert!(delete_result.is_err());
    }

    /// **Feature: architecture-refactoring, Property 7: Command-Only Mutation**
    /// **Validates: Requirements 3.1, 3.2**
    ///
    /// For any Document modification through AppController, the modification SHALL
    /// only occur through Command execution (verified by undo capability).
    #[test]
    fn prop_command_only_mutation(entity in arb_line(), offset in arb_offset()) {
        let mut controller = AppController::new();
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);
        let initial_count = controller.document().entity_count();
        
        // All mutations through UserAction should be undoable
        // This proves they went through the Command system
        
        // Test Move
        controller.handle_action(UserAction::MoveSelection { offset }).unwrap();
        prop_assert!(controller.can_undo(), "Move should be undoable (went through Command)");
        controller.handle_action(UserAction::Undo).unwrap();
        
        // Test Copy
        controller.selection_mut().add(entity_id);
        controller.handle_action(UserAction::CopySelection { offset }).unwrap();
        prop_assert!(controller.can_undo(), "Copy should be undoable (went through Command)");
        let after_copy_count = controller.document().entity_count();
        prop_assert_eq!(after_copy_count, initial_count + 1);
        controller.handle_action(UserAction::Undo).unwrap();
        prop_assert_eq!(controller.document().entity_count(), initial_count);
        
        // Test Delete
        controller.selection_mut().add(entity_id);
        controller.handle_action(UserAction::DeleteSelection).unwrap();
        prop_assert!(controller.can_undo(), "Delete should be undoable (went through Command)");
        prop_assert_eq!(controller.document().entity_count(), initial_count - 1);
        controller.handle_action(UserAction::Undo).unwrap();
        prop_assert_eq!(controller.document().entity_count(), initial_count);
    }
}
