# Requirements Document

## Introduction

This document specifies the requirements for the "Gemini 3.0" architectural refactoring of HyCAD. The primary goal is to transition from a functional prototype structure to a production-grade, scalable, and testable architecture. The refactoring focuses on three core areas:

1. **Unified Data Model**: Establishing a single source of truth using CRDTs for seamless collaboration
2. **Strict Command Pattern**: Enforcing all state mutations through the Command interface
3. **Headless Operation**: Decoupling core logic from UI/rendering for testability

### Current Architecture Problems

- **Split Source of Truth**: `Scene` (rendering) and `CrdtSync` (collaboration) exist independently
- **God Class Anti-Pattern**: `CloudApp` manages everything from events to rendering
- **Leaky Abstractions**: UI events directly mutate Scene, bypassing Command system
- **Missing Selection State**: Selection results are not persisted in Rust, breaking editing commands

## Glossary

- **Document**: The single source of truth containing all CAD data (entities, layers, styles)
- **Scene**: A read-only reactive view of the Document optimized for rendering
- **AppController**: The central controller that processes user actions and dispatches commands
- **Command**: An encapsulated operation that modifies the Document and supports undo/redo
- **UserAction**: A high-level user intent (e.g., "select entities", "move selection")
- **SelectionState**: The set of currently selected entity IDs with selection mode
- **GeometryDelta**: A description of changes to geometry (added, removed, modified entities)
- **CRDT**: Conflict-free Replicated Data Type for real-time collaboration

## Requirements

### Requirement 1: Unified Document Model

**User Story:** As a developer, I want a single source of truth for all CAD data, so that local and collaborative modes share the same implementation.

#### Acceptance Criteria

1. THE Document SHALL store all geometric entities, layers, and styles in a single data structure
2. THE Document SHALL use CRDT-based storage to support real-time collaboration natively
3. WHEN the Document changes, THE Scene SHALL update reactively without direct mutation
4. THE Scene SHALL act as a read-only cache derived from the Document
5. IF the Document and Scene become inconsistent, THEN THE system SHALL reconcile them automatically

### Requirement 2: Selection State Management

**User Story:** As a user, I want my entity selections to persist across operations, so that I can perform editing commands on selected entities.

#### Acceptance Criteria

1. THE SelectionState SHALL store the set of selected entity IDs persistently
2. WHEN a user performs point selection, THE SelectionState SHALL update to contain the selected entity
3. WHEN a user performs box selection, THE SelectionState SHALL update to contain all entities within the selection area
4. WHEN a user clears selection, THE SelectionState SHALL become empty
5. THE SelectionState SHALL support Window mode (left-to-right, fully enclosed) and Crossing mode (right-to-left, touching)
6. WHEN selection changes, THE system SHALL notify the renderer to update visual highlighting

### Requirement 3: Strict Command Pattern

**User Story:** As a developer, I want all state mutations to go through the Command system, so that undo/redo and collaboration work correctly.

#### Acceptance Criteria

1. THE system SHALL route all state mutations through the Command interface
2. WHEN a Command executes, THE Command SHALL modify the Document (not Scene directly)
3. THE Command interface SHALL accept a mutable Document reference as parameter
4. WHEN a Command executes successfully, THE system SHALL add it to the undo stack
5. WHEN the user triggers undo, THE system SHALL reverse the last Command's effects
6. THE Command SHALL be serializable for network transmission and persistence

### Requirement 4: AppController Architecture

**User Story:** As a developer, I want a central controller that handles user actions, so that the application logic is testable without a GUI.

#### Acceptance Criteria

1. THE AppController SHALL own the Document, SelectionState, and CommandManager
2. WHEN the AppController receives a UserAction, THE AppController SHALL translate it to appropriate Commands
3. THE AppController SHALL be instantiable without a windowing system or GPU context
4. THE AppController SHALL expose methods for programmatic testing
5. WHEN Commands execute, THE AppController SHALL propagate Document changes to registered listeners

### Requirement 5: Document-Scene Bridge

**User Story:** As a developer, I want the Scene to automatically reflect Document changes, so that rendering stays synchronized.

#### Acceptance Criteria

1. THE Document SHALL emit events when entities are added, removed, or modified
2. WHEN the Document emits an event, THE Scene listener SHALL update the corresponding render data
3. THE Scene update mechanism SHALL use dirty flags for incremental updates
4. THE synchronization overhead SHALL not exceed 5% of total frame time for 100K entities

### Requirement 6: Editing Commands Integration

**User Story:** As a user, I want to move, copy, and delete selected entities, so that I can edit my CAD drawings.

#### Acceptance Criteria

1. WHEN the user invokes Move command, THE system SHALL read entity IDs from SelectionState
2. WHEN the user invokes Copy command, THE system SHALL duplicate selected entities at the specified offset
3. WHEN the user invokes Delete command, THE system SHALL remove selected entities from the Document
4. WHEN an editing command completes, THE SelectionState SHALL update appropriately
5. IF no entities are selected, THEN THE editing command SHALL report an error without modifying state

### Requirement 7: Headless Testing Support

**User Story:** As a developer, I want to test CAD operations without a GUI, so that I can write automated tests.

#### Acceptance Criteria

1. THE AppController SHALL be testable by instantiating it directly in test code
2. WHEN a test executes Commands, THE test SHALL be able to assert Document state changes
3. THE test framework SHALL support creating Documents with predefined entities
4. THE test framework SHALL support simulating user actions programmatically

### Requirement 8: Selection Highlighting

**User Story:** As a user, I want to see visual feedback for selected entities, so that I know which entities are selected.

#### Acceptance Criteria

1. WHEN an entity is selected, THE renderer SHALL display it with a distinct highlight color
2. WHEN an entity is deselected, THE renderer SHALL restore its original appearance
3. THE highlight rendering SHALL not require full scene rebuild
4. WHEN selection changes, THE visual update SHALL complete within 16ms for up to 1000 selected entities

### Requirement 9: Selection Serialization

**User Story:** As a developer, I want selection state to be serializable, so that it can be synchronized in collaborative sessions.

#### Acceptance Criteria

1. THE SelectionState SHALL implement serialization to JSON format
2. THE SelectionState SHALL implement deserialization from JSON format
3. WHEN serializing and deserializing SelectionState, THE round-trip SHALL preserve all selected entity IDs
4. THE serialized format SHALL include selection mode information
