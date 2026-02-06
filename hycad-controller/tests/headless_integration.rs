//! Headless integration tests
//!
//! Tests that verify the full workflow without GUI.

use hycad_controller::{
    test_utils::{create_test_circle, create_test_document, create_test_line},
    AppController, SelectionModifier, UserAction,
};
use hycad_core_types::Point2D;

/// Test the full workflow: draw → select → move → undo
#[test]
fn test_full_workflow_draw_select_move_undo() {
    // Create controller with test document
    let entities = vec![
        create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0)),
        create_test_circle(Point2D::new(50.0, 50.0), 5.0),
    ];
    let doc = create_test_document(entities);
    let mut controller = AppController::with_document(doc);

    // Verify initial state
    assert_eq!(controller.document().entity_count(), 2);
    assert!(controller.selection().is_empty());

    // Select all entities
    controller.handle_action(UserAction::SelectAll).unwrap();
    assert_eq!(controller.selection().count(), 2);

    // Move selection
    controller
        .handle_action(UserAction::MoveSelection {
            offset: Point2D::new(100.0, 100.0),
        })
        .unwrap();

    // Verify move was applied
    assert!(controller.can_undo());

    // Undo the move
    controller.handle_action(UserAction::Undo).unwrap();

    // Verify undo worked
    assert!(controller.can_redo());
}

/// Test the workflow: select → copy → delete → undo
#[test]
fn test_workflow_select_copy_delete_undo() {
    let entities = vec![create_test_line(
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 10.0),
    )];
    let doc = create_test_document(entities);
    let mut controller = AppController::with_document(doc);

    // Select all
    controller.handle_action(UserAction::SelectAll).unwrap();
    assert_eq!(controller.selection().count(), 1);

    // Copy selection
    controller
        .handle_action(UserAction::CopySelection {
            offset: Point2D::new(20.0, 20.0),
        })
        .unwrap();
    assert_eq!(controller.document().entity_count(), 2);

    // Select all again (now 2 entities)
    controller.handle_action(UserAction::SelectAll).unwrap();
    assert_eq!(controller.selection().count(), 2);

    // Delete selection
    controller
        .handle_action(UserAction::DeleteSelection)
        .unwrap();
    assert_eq!(controller.document().entity_count(), 0);
    assert!(controller.selection().is_empty());

    // Undo delete
    controller.handle_action(UserAction::Undo).unwrap();
    assert_eq!(controller.document().entity_count(), 2);

    // Undo copy
    controller.handle_action(UserAction::Undo).unwrap();
    assert_eq!(controller.document().entity_count(), 1);
}

/// Test point selection
#[test]
fn test_point_selection() {
    let entities = vec![create_test_line(
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 0.0),
    )];
    let doc = create_test_document(entities);
    let mut controller = AppController::with_document(doc);

    // Select at point on line
    controller
        .handle_action(UserAction::SelectAtPoint {
            x: 5.0,
            y: 0.0,
            modifier: SelectionModifier::Replace,
        })
        .unwrap();

    assert_eq!(controller.selection().count(), 1);

    // Clear selection
    controller
        .handle_action(UserAction::ClearSelection)
        .unwrap();
    assert!(controller.selection().is_empty());
}

/// Test box selection
#[test]
fn test_box_selection() {
    let entities = vec![
        create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0)),
        create_test_line(Point2D::new(100.0, 100.0), Point2D::new(110.0, 110.0)),
    ];
    let doc = create_test_document(entities);
    let mut controller = AppController::with_document(doc);

    // Box select first entity only (window mode - left to right)
    controller
        .handle_action(UserAction::SelectInBox {
            start: Point2D::new(-5.0, -5.0),
            end: Point2D::new(15.0, 15.0),
            modifier: SelectionModifier::Replace,
        })
        .unwrap();

    assert_eq!(controller.selection().count(), 1);
}

/// Test multiple undo/redo operations
#[test]
fn test_multiple_undo_redo() {
    let entities = vec![create_test_line(
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 10.0),
    )];
    let doc = create_test_document(entities);
    let mut controller = AppController::with_document(doc);

    // Perform multiple operations
    controller.handle_action(UserAction::SelectAll).unwrap();

    controller
        .handle_action(UserAction::MoveSelection {
            offset: Point2D::new(10.0, 0.0),
        })
        .unwrap();

    controller
        .handle_action(UserAction::MoveSelection {
            offset: Point2D::new(0.0, 10.0),
        })
        .unwrap();

    controller
        .handle_action(UserAction::MoveSelection {
            offset: Point2D::new(10.0, 10.0),
        })
        .unwrap();

    // Undo all
    assert!(controller.can_undo());
    controller.handle_action(UserAction::Undo).unwrap();
    controller.handle_action(UserAction::Undo).unwrap();
    controller.handle_action(UserAction::Undo).unwrap();
    assert!(!controller.can_undo());

    // Redo all
    assert!(controller.can_redo());
    controller.handle_action(UserAction::Redo).unwrap();
    controller.handle_action(UserAction::Redo).unwrap();
    controller.handle_action(UserAction::Redo).unwrap();
    assert!(!controller.can_redo());
}

/// Test empty selection error handling
#[test]
fn test_empty_selection_error() {
    let mut controller = AppController::new();

    // Try to move with empty selection
    let result = controller.handle_action(UserAction::MoveSelection {
        offset: Point2D::new(10.0, 10.0),
    });
    assert!(result.is_err());

    // Try to copy with empty selection
    let result = controller.handle_action(UserAction::CopySelection {
        offset: Point2D::new(10.0, 10.0),
    });
    assert!(result.is_err());

    // Try to delete with empty selection
    let result = controller.handle_action(UserAction::DeleteSelection);
    assert!(result.is_err());
}
