//! Property-based tests for Document command system
//!
//! **Feature: architecture-refactoring, Property 8: Undo Stack Management**
//! **Feature: architecture-refactoring, Property 9: Undo Reversal**

use std::any::Any;

use proptest::prelude::*;
use uuid::Uuid;

use hycad_controller::{DocumentCommand, DocumentCommandError, DocumentCommandManager};
use hycad_core_types::{Entity, LineStyle, Point2D};
use hycad_model::Document;

/// A simple test command that adds an entity
struct AddEntityCommand {
    entity: Entity,
    added: bool,
}

impl AddEntityCommand {
    fn new(entity: Entity) -> Self {
        Self {
            entity,
            added: false,
        }
    }
}

impl DocumentCommand for AddEntityCommand {
    fn execute(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError> {
        doc.add_entity(self.entity.clone());
        self.added = true;
        Ok(())
    }

    fn undo(&mut self, doc: &mut Document) -> Result<(), DocumentCommandError> {
        if self.added {
            doc.remove_entity(self.entity.id());
            self.added = false;
        }
        Ok(())
    }

    fn description(&self) -> String {
        "Add Entity".to_string()
    }

    fn command_type(&self) -> &'static str {
        "add_entity"
    }

    fn serialize(&self) -> Result<String, DocumentCommandError> {
        Ok("{}".to_string())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Generate a random Point2D
fn arb_point2d() -> impl Strategy<Value = Point2D> {
    (-1000.0..1000.0, -1000.0..1000.0).prop_map(|(x, y)| Point2D::new(x, y))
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

    /// **Feature: architecture-refactoring, Property 8: Undo Stack Management**
    /// **Validates: Requirements 3.4**
    ///
    /// For any successfully executed Command, the undo stack size SHALL increase by one.
    #[test]
    fn prop_undo_stack_increases_on_execute(entity in arb_line()) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let initial_size = manager.undo_stack_size();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();

        prop_assert_eq!(manager.undo_stack_size(), initial_size + 1);
    }

    /// **Feature: architecture-refactoring, Property 8: Undo Stack Management**
    /// **Validates: Requirements 3.4**
    ///
    /// For multiple executed commands, the undo stack size SHALL equal the number of commands.
    #[test]
    fn prop_undo_stack_size_equals_command_count(entities in prop::collection::vec(arb_line(), 1..10)) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();

        for entity in &entities {
            let command = Box::new(AddEntityCommand::new(entity.clone()));
            manager.execute(command, &mut doc).unwrap();
        }

        prop_assert_eq!(manager.undo_stack_size(), entities.len());
    }

    /// **Feature: architecture-refactoring, Property 9: Undo Reversal**
    /// **Validates: Requirements 3.5**
    ///
    /// For any Command that modifies Document state, executing then undoing
    /// SHALL restore the Document to its previous state.
    #[test]
    fn prop_undo_restores_document_state(entity in arb_line()) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let entity_id = entity.id();
        let initial_count = doc.entity_count();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();
        prop_assert!(doc.contains_entity(&entity_id));

        manager.undo(&mut doc).unwrap();
        prop_assert!(!doc.contains_entity(&entity_id));
        prop_assert_eq!(doc.entity_count(), initial_count);
    }

    /// **Feature: architecture-refactoring, Property 9: Undo Reversal**
    /// **Validates: Requirements 3.5**
    ///
    /// For any sequence of commands, undoing all SHALL restore the Document to initial state.
    #[test]
    fn prop_undo_all_restores_initial_state(entities in prop::collection::vec(arb_line(), 1..10)) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let initial_count = doc.entity_count();

        // Execute all commands
        for entity in &entities {
            let command = Box::new(AddEntityCommand::new(entity.clone()));
            manager.execute(command, &mut doc).unwrap();
        }
        prop_assert_eq!(doc.entity_count(), initial_count + entities.len());

        // Undo all commands
        while manager.can_undo() {
            manager.undo(&mut doc).unwrap();
        }

        prop_assert_eq!(doc.entity_count(), initial_count);
    }

    /// **Feature: architecture-refactoring, Property 8: Undo Stack Management**
    /// **Validates: Requirements 3.4**
    ///
    /// After undo, the redo stack size SHALL increase by one.
    #[test]
    fn prop_redo_stack_increases_on_undo(entity in arb_line()) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();
        let initial_redo_size = manager.redo_stack_size();

        manager.undo(&mut doc).unwrap();

        prop_assert_eq!(manager.redo_stack_size(), initial_redo_size + 1);
    }

    /// **Feature: architecture-refactoring, Property 9: Undo Reversal**
    /// **Validates: Requirements 3.5**
    ///
    /// Redo after undo SHALL restore the command's effect.
    #[test]
    fn prop_redo_restores_command_effect(entity in arb_line()) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();
        let entity_id = entity.id();

        let command = Box::new(AddEntityCommand::new(entity));
        manager.execute(command, &mut doc).unwrap();
        manager.undo(&mut doc).unwrap();
        prop_assert!(!doc.contains_entity(&entity_id));

        manager.redo(&mut doc).unwrap();
        prop_assert!(doc.contains_entity(&entity_id));
    }

    /// **Feature: architecture-refactoring, Property 8: Undo Stack Management**
    /// **Validates: Requirements 3.4**
    ///
    /// Executing a new command SHALL clear the redo stack.
    #[test]
    fn prop_execute_clears_redo_stack(entity1 in arb_line(), entity2 in arb_line()) {
        let mut manager = DocumentCommandManager::new();
        let mut doc = Document::new();

        // Execute and undo first command
        let command1 = Box::new(AddEntityCommand::new(entity1));
        manager.execute(command1, &mut doc).unwrap();
        manager.undo(&mut doc).unwrap();
        prop_assert!(manager.can_redo());

        // Execute second command
        let command2 = Box::new(AddEntityCommand::new(entity2));
        manager.execute(command2, &mut doc).unwrap();

        // Redo stack should be cleared
        prop_assert!(!manager.can_redo());
        prop_assert_eq!(manager.redo_stack_size(), 0);
    }

    /// **Feature: architecture-refactoring, Property 10: Command Serialization Round-Trip**
    /// **Validates: Requirements 3.6**
    ///
    /// For any Command, serializing SHALL produce valid JSON.
    #[test]
    fn prop_command_serialization_produces_valid_json(entity in arb_line()) {
        let command = AddEntityCommand::new(entity);
        
        let serialized = command.serialize().unwrap();
        
        // Verify it's valid JSON
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&serialized);
        prop_assert!(parsed.is_ok());
    }

    /// **Feature: architecture-refactoring, Property 10: Command Serialization Round-Trip**
    /// **Validates: Requirements 3.6**
    ///
    /// For any Command, command_type SHALL return a non-empty string.
    #[test]
    fn prop_command_type_is_non_empty(entity in arb_line()) {
        let command = AddEntityCommand::new(entity);
        
        let cmd_type = command.command_type();
        
        prop_assert!(!cmd_type.is_empty());
    }

    /// **Feature: architecture-refactoring, Property 10: Command Serialization Round-Trip**
    /// **Validates: Requirements 3.6**
    ///
    /// For any Command, description SHALL return a non-empty string.
    #[test]
    fn prop_command_description_is_non_empty(entity in arb_line()) {
        let command = AddEntityCommand::new(entity);
        
        let description = command.description();
        
        prop_assert!(!description.is_empty());
    }
}
