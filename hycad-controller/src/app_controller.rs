//! Application Controller
//!
//! Central controller that handles user actions and coordinates commands.

use hycad_core_types::Point2D;
use hycad_model::{Document, DocumentListener};

use crate::document_command::{DocumentCommand, DocumentCommandManager};
use crate::editing_commands::{CopyCommand, DeleteCommand, MoveCommand};
use crate::selection::SelectionState;
use crate::selection_geometry::{
    update_selection_at_point, update_selection_in_box, SelectionModifier,
};
use crate::ControllerError;

/// High-level user intents
#[derive(Debug, Clone)]
pub enum UserAction {
    // Selection actions
    SelectAtPoint {
        x: f64,
        y: f64,
        modifier: SelectionModifier,
    },
    SelectInBox {
        start: Point2D,
        end: Point2D,
        modifier: SelectionModifier,
    },
    ClearSelection,
    SelectAll,

    // Editing actions
    MoveSelection {
        offset: Point2D,
    },
    CopySelection {
        offset: Point2D,
    },
    DeleteSelection,

    // Undo/Redo
    Undo,
    Redo,
}

/// Central application controller
///
/// Owns the Document, SelectionState, and CommandManager.
/// Processes user actions and dispatches commands.
pub struct AppController {
    /// The document (single source of truth)
    document: Document,
    /// Current selection state
    selection: SelectionState,
    /// Command manager for undo/redo
    command_manager: DocumentCommandManager,
}

impl AppController {
    /// Create a new controller (headless-compatible)
    pub fn new() -> Self {
        Self {
            document: Document::new(),
            selection: SelectionState::new(),
            command_manager: DocumentCommandManager::new(),
        }
    }

    /// Create with an existing document
    pub fn with_document(document: Document) -> Self {
        Self {
            document,
            selection: SelectionState::new(),
            command_manager: DocumentCommandManager::new(),
        }
    }

    /// Process a user action
    pub fn handle_action(&mut self, action: UserAction) -> Result<(), ControllerError> {
        match action {
            UserAction::SelectAtPoint { x, y, modifier } => {
                let point = Point2D::new(x, y);
                update_selection_at_point(
                    &mut self.selection,
                    &self.document,
                    point,
                    modifier,
                    None,
                );
                Ok(())
            }
            UserAction::SelectInBox {
                start,
                end,
                modifier,
            } => {
                update_selection_in_box(&mut self.selection, &self.document, start, end, modifier);
                Ok(())
            }
            UserAction::ClearSelection => {
                self.selection.clear();
                Ok(())
            }
            UserAction::SelectAll => {
                self.selection.clear();
                for id in self.document.entity_ids() {
                    self.selection.add(*id);
                }
                Ok(())
            }
            UserAction::MoveSelection { offset } => {
                let command = MoveCommand::from_selection(&self.selection, offset)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                self.command_manager
                    .execute(Box::new(command), &mut self.document)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                Ok(())
            }
            UserAction::CopySelection { offset } => {
                let command = CopyCommand::from_selection(&self.selection, offset)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                self.command_manager
                    .execute(Box::new(command), &mut self.document)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                Ok(())
            }
            UserAction::DeleteSelection => {
                let command = DeleteCommand::from_selection(&self.selection)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                self.command_manager
                    .execute(Box::new(command), &mut self.document)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                // Clear selection after delete
                self.selection.clear();
                Ok(())
            }
            UserAction::Undo => {
                self.command_manager
                    .undo(&mut self.document)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                Ok(())
            }
            UserAction::Redo => {
                self.command_manager
                    .redo(&mut self.document)
                    .map_err(|e| ControllerError::CommandFailed(e.to_string()))?;
                Ok(())
            }
        }
    }

    /// Execute a custom command
    pub fn execute_command(
        &mut self,
        command: Box<dyn DocumentCommand>,
    ) -> Result<(), ControllerError> {
        self.command_manager
            .execute(command, &mut self.document)
            .map_err(|e| ControllerError::CommandFailed(e.to_string()))
    }

    /// Get the current selection
    pub fn selection(&self) -> &SelectionState {
        &self.selection
    }

    /// Get mutable access to selection
    pub fn selection_mut(&mut self) -> &mut SelectionState {
        &mut self.selection
    }

    /// Get the document (read-only)
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Get mutable access to document (for direct manipulation)
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.document
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        self.command_manager.can_undo()
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        self.command_manager.can_redo()
    }

    /// Get the description of the next undo action
    pub fn undo_description(&self) -> Option<String> {
        self.command_manager.undo_description()
    }

    /// Get the description of the next redo action
    pub fn redo_description(&self) -> Option<String> {
        self.command_manager.redo_description()
    }

    /// Clear command history
    pub fn clear_history(&mut self) {
        self.command_manager.clear_history();
    }

    /// Register a listener for document changes
    ///
    /// The listener will receive events when entities are added, removed, or modified.
    /// This enables reactive updates to the Scene and other components.
    pub fn add_listener(&mut self, listener: Box<dyn DocumentListener>) {
        self.document.add_listener(listener);
    }

    /// Clear all document listeners
    pub fn clear_listeners(&mut self) {
        self.document.clear_listeners();
    }
}

impl Default for AppController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hycad_core_types::{Entity, LineStyle};
    use uuid::Uuid;

    fn create_test_line(start: Point2D, end: Point2D) -> Entity {
        Entity::Line {
            id: Uuid::new_v4(),
            start,
            end,
            style: LineStyle::default(),
            layer: "0".to_string(),
        }
    }

    #[test]
    fn test_app_controller_new() {
        let controller = AppController::new();
        assert_eq!(controller.document().entity_count(), 0);
        assert!(controller.selection().is_empty());
        assert!(!controller.can_undo());
        assert!(!controller.can_redo());
    }

    #[test]
    fn test_select_all() {
        let mut controller = AppController::new();
        let entity1 = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let entity2 = create_test_line(Point2D::new(20.0, 20.0), Point2D::new(30.0, 30.0));
        controller.document_mut().add_entity(entity1);
        controller.document_mut().add_entity(entity2);

        controller.handle_action(UserAction::SelectAll).unwrap();

        assert_eq!(controller.selection().count(), 2);
    }

    #[test]
    fn test_clear_selection() {
        let mut controller = AppController::new();
        let entity = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);

        controller
            .handle_action(UserAction::ClearSelection)
            .unwrap();

        assert!(controller.selection().is_empty());
    }

    #[test]
    fn test_move_selection() {
        let mut controller = AppController::new();
        let entity = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);

        controller
            .handle_action(UserAction::MoveSelection {
                offset: Point2D::new(5.0, 5.0),
            })
            .unwrap();

        if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
            assert!((start.x - 5.0).abs() < 0.001);
            assert!((start.y - 5.0).abs() < 0.001);
        }
        assert!(controller.can_undo());
    }

    #[test]
    fn test_undo_redo() {
        let mut controller = AppController::new();
        let entity = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);

        controller
            .handle_action(UserAction::MoveSelection {
                offset: Point2D::new(5.0, 5.0),
            })
            .unwrap();

        controller.handle_action(UserAction::Undo).unwrap();

        if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
            assert!((start.x - 0.0).abs() < 0.001);
            assert!((start.y - 0.0).abs() < 0.001);
        }

        controller.handle_action(UserAction::Redo).unwrap();

        if let Some(Entity::Line { start, .. }) = controller.document().get_entity(entity_id) {
            assert!((start.x - 5.0).abs() < 0.001);
            assert!((start.y - 5.0).abs() < 0.001);
        }
    }

    #[test]
    fn test_delete_selection() {
        let mut controller = AppController::new();
        let entity = create_test_line(Point2D::new(0.0, 0.0), Point2D::new(10.0, 10.0));
        let entity_id = entity.id();
        controller.document_mut().add_entity(entity);
        controller.selection_mut().add(entity_id);

        controller
            .handle_action(UserAction::DeleteSelection)
            .unwrap();

        assert_eq!(controller.document().entity_count(), 0);
        assert!(controller.selection().is_empty());
    }
}
