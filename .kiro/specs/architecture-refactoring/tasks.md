# Implementation Plan

## Phase 1: Foundation - hycad-model Crate

- [x] 1. Create hycad-model crate structure


  - [x] 1.1 Create Cargo.toml with dependencies (serde, uuid, thiserror)


    - Define crate metadata and dependencies
    - Add hycad-core-types as dependency
    - _Requirements: 1.1_
  - [x] 1.2 Implement Document struct with entity storage


    - Create Document struct with HashMap<EntityId, Entity>
    - Implement add_entity, remove_entity, modify_entity, get_entity methods
    - Implement entities() iterator
    - _Requirements: 1.1_

  - [x] 1.3 Write property test for Document entity operations

    - **Property 1: Document-Scene Consistency** (partial - Document side)
    - **Validates: Requirements 1.1**
  - [x] 1.4 Implement DocumentEvent enum and listener system


    - Define EntityAdded, EntityRemoved, EntityModified events
    - Implement add_listener and event emission
    - _Requirements: 5.1_

  - [x] 1.5 Write property test for Document event emission

    - **Property 12: Document Event Propagation**
    - **Validates: Requirements 4.5, 5.1, 5.2**
  - [x] 1.6 Implement DocumentError enum

    - Define EntityNotFound, LayerNotFound, SerializationError variants
    - _Requirements: 1.1_

- [x] 2. Checkpoint - Ensure all tests pass


  - Ensure all tests pass, ask the user if questions arise.

## Phase 2: Selection State



- [x] 3. Implement SelectionState in hycad-controller

  - [x] 3.1 Create hycad-controller crate structure

    - Create Cargo.toml with dependencies
    - Add hycad-model, hycad-commands as dependencies
    - _Requirements: 4.1_

  - [x] 3.2 Implement SelectionState struct


    - Create SelectionState with HashSet<EntityId> and SelectionMode
    - Implement add, remove, toggle, clear, contains methods
    - Implement selected_ids, count, is_empty methods
    - _Requirements: 2.1, 2.4_

  - [x] 3.3 Write property test for SelectionState persistence

    - **Property 3: Selection Persistence**
    - **Validates: Requirements 2.1**

  - [x] 3.4 Write property test for SelectionState clear

    - **Property 6: Selection Clear**
    - **Validates: Requirements 2.4**
  - [x] 3.5 Implement SelectionState serialization

    - Derive Serialize, Deserialize for SelectionState
    - Include mode in serialized format
    - _Requirements: 9.1, 9.2, 9.4_


  - [x] 3.6 Write property test for SelectionState serialization round-trip

    - **Property 18: SelectionState Serialization Round-Trip**
    - **Validates: Requirements 9.1, 9.2, 9.3, 9.4**

- [x] 4. Checkpoint - Ensure all tests pass


  - Ensure all tests pass, ask the user if questions arise.

## Phase 3: Selection Geometry




- [x] 5. Implement selection geometry operations

  - [x] 5.1 Implement point selection logic

    - Create select_at_point function using spatial index
    - Return entity ID at given coordinates
    - _Requirements: 2.2_

  - [x] 5.2 Write property test for point selection

    - **Property 4: Point Selection Correctness**
    - **Validates: Requirements 2.2**


  - [x] 5.3 Implement box selection with Window/Crossing modes

    - Create select_in_box function with SelectionMode parameter
    - Window mode: fully enclosed entities only
    - Crossing mode: touching or enclosed entities
    - _Requirements: 2.3, 2.5_
  - [x] 5.4 Write property test for box selection modes
    - **Property 5: Box Selection Mode Correctness**

    - **Validates: Requirements 2.3, 2.5**

- [x] 6. Checkpoint - Ensure all tests pass


  - Ensure all tests pass, ask the user if questions arise.

## Phase 4: Command Pattern Update

- [x] 7. Update Command trait to operate on Document


  - [x] 7.1 Modify Command trait signature

    - Change execute(&self) to execute(&self, doc: &mut Document)
    - Change undo(&self) to undo(&self, doc: &mut Document)
    - _Requirements: 3.2, 3.3_

  - [x] 7.2 Update CommandManager to pass Document reference


    - Modify execute_command to accept Document reference
    - Modify undo/redo to pass Document reference

    - _Requirements: 3.4, 3.5_
  - [x] 7.3 Write property test for undo stack management

    - **Property 8: Undo Stack Management**
    - **Validates: Requirements 3.4**


  - [x] 7.4 Write property test for undo reversal

    - **Property 9: Undo Reversal**
    - **Validates: Requirements 3.5**

  - [x] 7.5 Implement Command serialization


    - Ensure all commands implement serialize/deserialize
    - _Requirements: 3.6_
  - [x] 7.6 Write property test for Command serialization round-trip


    - **Property 10: Command Serialization Round-Trip**
    - **Validates: Requirements 3.6**

- [x] 8. Checkpoint - Ensure all tests pass


  - Ensure all tests pass, ask the user if questions arise.

## Phase 5: Editing Commands Integration



- [x] 9. Implement editing commands that use SelectionState

  - [x] 9.1 Implement MoveCommand with SelectionState integration

    - Read entity IDs from SelectionState
    - Translate all selected entities by offset
    - Store original positions for undo
    - _Requirements: 6.1_
  - [x] 9.2 Write property test for Move command

    - **Property 13: Move Command Correctness**
    - **Validates: Requirements 6.1**

  - [x] 9.3 Implement CopyCommand with SelectionState integration


    - Read entity IDs from SelectionState
    - Duplicate selected entities at offset
    - Update SelectionState to new entities
    - _Requirements: 6.2_

  - [x] 9.4 Write property test for Copy command

    - **Property 14: Copy Command Correctness**

    - **Validates: Requirements 6.2**
  - [x] 9.5 Implement DeleteCommand with SelectionState integration

    - Read entity IDs from SelectionState
    - Remove selected entities from Document
    - Clear SelectionState after delete

    - _Requirements: 6.3_


  - [x] 9.6 Write property test for Delete command
    - **Property 15: Delete Command Correctness**

    - **Validates: Requirements 6.3**
  - [x] 9.7 Implement empty selection error handling

    - Return ControllerError::EmptySelection when selection is empty
    - Do not modify Document state on error

    - _Requirements: 6.5_

  - [x] 9.8 Write property test for empty selection error
    - **Property 16: Empty Selection Error**

    - **Validates: Requirements 6.5**

- [x] 10. Checkpoint - Ensure all tests pass

  - Ensure all tests pass, ask the user if questions arise.

## Phase 6: AppController Implementation



- [x] 11. Implement AppController

  - [x] 11.1 Create AppController struct

    - Own Document, SelectionState, CommandManager
    - Create new() constructor (headless-compatible)
    - Create with_document() constructor
    - _Requirements: 4.1, 4.3_

  - [x] 11.2 Implement UserAction enum


    - Define SelectAtPoint, SelectInBox, ClearSelection variants
    - Define MoveSelection, CopySelection, DeleteSelection variants
    - Define Undo, Redo variants

    - _Requirements: 4.2_
  - [x] 11.3 Implement handle_action method

    - Translate UserAction to appropriate Command(s)
    - Execute Command via CommandManager
    - Update SelectionState as needed
    - _Requirements: 4.2_
  - [x] 11.4 Write property test for UserAction to Command translation


    - **Property 11: UserAction to Command Translation**
    - **Validates: Requirements 4.2**
  - [x] 11.5 Implement listener propagation


    - Register Scene as Document listener

    - Propagate events to all registered listeners
    - _Requirements: 4.5_

- [x] 12. Checkpoint - Ensure all tests pass

  - Ensure all tests pass, ask the user if questions arise.




## Phase 7: Document-Scene Bridge

- [x] 13. Implement Scene reactive updates
  - [x] 13.1 Implement DocumentListener for Scene


    - Create SceneListener adapter
    - Implement on_document_event method
    - _Requirements: 5.2_

  - [x] 13.2 Implement sync_from_document method

    - Handle EntityAdded: add to render data
    - Handle EntityRemoved: remove from render data
    - Handle EntityModified: update render data
    - _Requirements: 1.3, 5.2_
  - [x] 13.3 Write property test for Document-Scene consistency


    - **Property 1: Document-Scene Consistency**



    - **Validates: Requirements 1.1, 1.3**
  - [x] 13.4 Implement dirty flag mechanism
    - Add dirty flag to Scene
    - Set dirty on any update
    - Clear dirty after render
    - _Requirements: 5.3_

- [x] 14. Checkpoint - Ensure all tests pass


  - Ensure all tests pass, ask the user if questions arise.

## Phase 8: Selection Highlighting





- [x] 15. Implement selection highlighting in renderer
  - [x] 15.1 Add selection highlight state to renderer

    - Store set of highlighted entity IDs
    - Define highlight color constant
    - _Requirements: 8.1_
  - [x] 15.2 Implement set_selection_highlight method

    - Update highlight state for entity
    - Mark affected batches as dirty


    - _Requirements: 8.1, 8.2_



  - [x] 15.3 Write property test for selection highlight toggle
    - **Property 17: Selection Highlight Toggle**
    - **Validates: Requirements 8.1, 8.2**




  - [x] 15.4 Implement incremental highlight update
    - Only update highlight data, not full geometry
    - Avoid full scene rebuild
    - _Requirements: 8.3_

- [x] 16. Checkpoint - Ensure all tests pass
  - Ensure all tests pass, ask the user if questions arise.

## Phase 9: CloudApp Integration

- [x] 17. Integrate AppController into CloudApp
  - [x] 17.1 Replace direct Scene mutation with AppController
    - Create AppController instance in CloudApp
    - Route user inputs through AppController
    - _Requirements: 3.1_
  - [x] 17.2 Write property test for command-only mutation
    - **Property 7: Command-Only Mutation**
    - **Validates: Requirements 3.1, 3.2**
  - [x] 17.3 Connect selection to JavaScript API
    - Expose get_selection() method
    - Expose select_at_point() method
    - Expose box_select() method
    - _Requirements: 2.2, 2.3_
  - [x] 17.4 Connect editing commands to JavaScript API
    - Expose move_selection() method
    - Expose copy_selection() method
    - Expose delete_selection() method
    - _Requirements: 6.1, 6.2, 6.3_

- [x] 18. Checkpoint - Ensure all tests pass
  - Ensure all tests pass, ask the user if questions arise.


## Phase 10: Headless Testing Infrastructure



- [x] 19. Create headless test utilities
  - [x] 19.1 Implement test helper functions
    - create_test_document() with predefined entities
    - create_test_selection() with predefined IDs
    - arb_entity() proptest strategy
    - _Requirements: 7.3_
  - [x] 19.2 Write headless integration test
    - Instantiate AppController without GUI
    - Execute draw → select → move → undo workflow
    - Assert Document state at each step
    - _Requirements: 7.1, 7.2, 7.4_

- [x] 20. Final Checkpoint - Ensure all tests pass
  - Ensure all tests pass, ask the user if questions arise.
