# Design Document: Architecture Refactoring (Gemini 3.0)

## Overview

This design document describes the architectural refactoring of HyCAD to achieve a clean separation of concerns, unified data model, and testable architecture. The refactoring introduces two new crates (`hycad-model` and `hycad-controller`) and establishes clear data flow patterns.

### Goals

1. Single source of truth via CRDT-based Document
2. Strict command pattern for all state mutations
3. Headless operation for testing
4. Reactive Scene updates from Document changes
5. Persistent selection state for editing commands

## Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        Application Layer                         │
│  ┌─────────────────┐  ┌─────────────────┐  ┌─────────────────┐  │
│  │  CloudApp       │  │  DesktopApp     │  │  CLI App        │  │
│  │  (WASM)         │  │  (Native)       │  │  (Headless)     │  │
│  └────────┬────────┘  └────────┬────────┘  └────────┬────────┘  │
│           │                    │                    │            │
│           └────────────────────┼────────────────────┘            │
│                                ▼                                 │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                     AppController                            ││
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────┐  ││
│  │  │ Document    │  │ Selection   │  │ CommandManager      │  ││
│  │  │ (CRDT)      │  │ State       │  │ (Undo/Redo)         │  ││
│  │  └──────┬──────┘  └─────────────┘  └─────────────────────┘  ││
│  │         │                                                    ││
│  │         │ Events                                             ││
│  │         ▼                                                    ││
│  │  ┌─────────────────────────────────────────────────────────┐││
│  │  │              Scene (Read-Only View)                     │││
│  │  │  - Reactive cache of Document                           │││
│  │  │  - Optimized for rendering                              │││
│  │  └─────────────────────────────────────────────────────────┘││
│  └─────────────────────────────────────────────────────────────┘│
│                                │                                 │
│                                ▼                                 │
│  ┌─────────────────────────────────────────────────────────────┐│
│  │                     CadRenderer                              ││
│  │  - WebGPU/WGPU rendering                                     ││
│  │  - Selection highlighting                                    ││
│  └─────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────┘
```

### Data Flow

```
User Input → UserAction → AppController → Command → Document → Event → Scene → Renderer
                              ↓
                        SelectionState
                              ↓
                        CommandManager (Undo/Redo)
```

## Components and Interfaces

### 1. hycad-model Crate

New crate containing the Document model and CRDT synchronization.

```rust
// hycad-model/src/lib.rs

/// The single source of truth for all CAD data
pub struct Document {
    /// CRDT-based entity storage
    entities: CrdtMap<EntityId, Entity>,
    /// Layer definitions
    layers: CrdtMap<String, Layer>,
    /// Document metadata
    metadata: DocumentMetadata,
    /// Event listeners
    listeners: Vec<Box<dyn DocumentListener>>,
}

impl Document {
    pub fn new() -> Self;
    
    /// Add an entity to the document
    pub fn add_entity(&mut self, entity: Entity) -> EntityId;
    
    /// Remove an entity from the document
    pub fn remove_entity(&mut self, id: EntityId) -> Option<Entity>;
    
    /// Modify an entity in the document
    pub fn modify_entity(&mut self, id: EntityId, f: impl FnOnce(&mut Entity));
    
    /// Get an entity by ID (read-only)
    pub fn get_entity(&self, id: EntityId) -> Option<&Entity>;
    
    /// Get all entities (read-only iterator)
    pub fn entities(&self) -> impl Iterator<Item = &Entity>;
    
    /// Register a listener for document changes
    pub fn add_listener(&mut self, listener: Box<dyn DocumentListener>);
    
    /// Apply a CRDT patch from remote peer
    pub fn apply_patch(&mut self, patch: &[u8]) -> Result<(), DocumentError>;
    
    /// Generate a CRDT patch for synchronization
    pub fn generate_patch(&self, since: Version) -> Vec<u8>;
}

/// Events emitted by Document
pub enum DocumentEvent {
    EntityAdded(EntityId),
    EntityRemoved(EntityId),
    EntityModified(EntityId),
    LayerAdded(String),
    LayerRemoved(String),
    LayerModified(String),
}

/// Listener trait for Document changes
pub trait DocumentListener: Send + Sync {
    fn on_document_event(&mut self, event: &DocumentEvent);
}
```

### 2. hycad-controller Crate

New crate containing the AppController and user action handling.

```rust
// hycad-controller/src/lib.rs

/// High-level user intents
pub enum UserAction {
    // Selection actions
    SelectAtPoint { x: f64, y: f64, mode: SelectionModifier },
    SelectInBox { start: Point2D, end: Point2D },
    ClearSelection,
    SelectAll,
    
    // Drawing actions
    DrawLine { start: Point2D, end: Point2D },
    DrawCircle { center: Point2D, radius: f64 },
    DrawArc { center: Point2D, radius: f64, start_angle: f64, end_angle: f64 },
    
    // Editing actions
    MoveSelection { offset: Vector2D },
    CopySelection { offset: Vector2D },
    DeleteSelection,
    RotateSelection { center: Point2D, angle: f64 },
    ScaleSelection { center: Point2D, factor: f64 },
    
    // Undo/Redo
    Undo,
    Redo,
}

/// Selection modifier keys
pub enum SelectionModifier {
    Replace,  // Replace current selection
    Add,      // Add to current selection (Shift)
    Toggle,   // Toggle selection state (Ctrl)
}

/// Central application controller
pub struct AppController {
    /// The document (single source of truth)
    document: Document,
    /// Current selection state
    selection: SelectionState,
    /// Command manager for undo/redo
    command_manager: CommandManager,
    /// Scene view (reactive cache)
    scene: Scene,
}

impl AppController {
    /// Create a new controller (headless-compatible)
    pub fn new() -> Self;
    
    /// Create with an existing document
    pub fn with_document(document: Document) -> Self;
    
    /// Process a user action
    pub fn handle_action(&mut self, action: UserAction) -> Result<(), ControllerError>;
    
    /// Get the current selection
    pub fn selection(&self) -> &SelectionState;
    
    /// Get the document (read-only)
    pub fn document(&self) -> &Document;
    
    /// Get the scene for rendering
    pub fn scene(&self) -> &Scene;
    
    /// Check if undo is available
    pub fn can_undo(&self) -> bool;
    
    /// Check if redo is available
    pub fn can_redo(&self) -> bool;
}
```

### 3. SelectionState

Persistent selection state that editing commands can read.

```rust
// hycad-controller/src/selection.rs

/// Selection mode (Window vs Crossing)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    /// Window: left-to-right, entities must be fully enclosed
    Window,
    /// Crossing: right-to-left, entities touching or enclosed
    Crossing,
}

/// Persistent selection state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionState {
    /// Set of selected entity IDs
    selected_ids: HashSet<EntityId>,
    /// Current selection mode
    mode: SelectionMode,
    /// Selection filter (optional)
    filter: Option<SelectionFilter>,
}

impl SelectionState {
    pub fn new() -> Self;
    
    /// Add an entity to selection
    pub fn add(&mut self, id: EntityId);
    
    /// Remove an entity from selection
    pub fn remove(&mut self, id: EntityId);
    
    /// Toggle an entity's selection state
    pub fn toggle(&mut self, id: EntityId);
    
    /// Clear all selections
    pub fn clear(&mut self);
    
    /// Check if an entity is selected
    pub fn contains(&self, id: &EntityId) -> bool;
    
    /// Get all selected entity IDs
    pub fn selected_ids(&self) -> &HashSet<EntityId>;
    
    /// Get the count of selected entities
    pub fn count(&self) -> usize;
    
    /// Check if selection is empty
    pub fn is_empty(&self) -> bool;
    
    /// Set selection mode
    pub fn set_mode(&mut self, mode: SelectionMode);
    
    /// Get current selection mode
    pub fn mode(&self) -> SelectionMode;
}
```

### 4. Updated Command Trait

Commands now operate on Document instead of Scene.

```rust
// hycad-commands/src/command_trait.rs (updated)

/// Core trait that all CAD commands must implement
pub trait Command: Send + Sync {
    /// Execute the command on the document
    fn execute(&self, doc: &mut Document) -> Result<(), CommandError>;
    
    /// Undo the command on the document
    fn undo(&self, doc: &mut Document) -> Result<(), CommandError>;
    
    /// Get a human-readable description
    fn description(&self) -> String;
    
    /// Get the command type identifier
    fn command_type(&self) -> &'static str;
    
    /// Serialize the command to JSON
    fn serialize(&self) -> Result<String, CommandError>;
}
```

### 5. Scene as Reactive View

Scene becomes a read-only view that updates from Document events.

```rust
// hycad-core/src/scene.rs (updated)

impl Scene {
    /// Sync scene from document (called on document events)
    pub fn sync_from_document(&mut self, doc: &Document, event: &DocumentEvent) {
        match event {
            DocumentEvent::EntityAdded(id) => {
                if let Some(entity) = doc.get_entity(*id) {
                    self.add_entity_internal(entity.clone());
                }
            }
            DocumentEvent::EntityRemoved(id) => {
                self.remove_entity_internal(*id);
            }
            DocumentEvent::EntityModified(id) => {
                if let Some(entity) = doc.get_entity(*id) {
                    self.update_entity_internal(*id, entity.clone());
                }
            }
            // ... handle layer events
        }
        self.mark_dirty();
    }
    
    /// Full sync from document (initial load or reconciliation)
    pub fn full_sync(&mut self, doc: &Document) {
        self.clear_internal();
        for entity in doc.entities() {
            self.add_entity_internal(entity.clone());
        }
        self.mark_dirty();
    }
}
```

## Data Models

### EntityId

```rust
pub type EntityId = uuid::Uuid;
```

### SelectionFilter

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionFilter {
    pub layers: Option<HashSet<String>>,
    pub entity_types: Option<HashSet<EntityType>>,
    pub colors: Option<HashSet<Color>>,
}
```

### DocumentMetadata

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
    pub version: u64,
}
```

## Correctness Properties

*A property is a characteristic or behavior that should hold true across all valid executions of a system-essentially, a formal statement about what the system should do. Properties serve as the bridge between human-readable specifications and machine-verifiable correctness guarantees.*

### Property 1: Document-Scene Consistency

*For any* Document and its associated Scene, after any sequence of Document modifications, the Scene SHALL contain exactly the same entities as the Document.

**Validates: Requirements 1.1, 1.3**

### Property 2: CRDT Convergence

*For any* two Documents that receive the same set of operations (in any order), they SHALL converge to identical state.

**Validates: Requirements 1.2**

### Property 3: Selection Persistence

*For any* SelectionState, after adding entity IDs, those IDs SHALL remain in the selection until explicitly removed or cleared.

**Validates: Requirements 2.1**

### Property 4: Point Selection Correctness

*For any* point (x, y) and entity at that location, performing point selection SHALL result in that entity being in the SelectionState.

**Validates: Requirements 2.2**

### Property 5: Box Selection Mode Correctness

*For any* selection box and set of entities, Window mode SHALL select only fully enclosed entities, while Crossing mode SHALL select all touching or enclosed entities.

**Validates: Requirements 2.3, 2.5**

### Property 6: Selection Clear

*For any* non-empty SelectionState, after clearing, the SelectionState SHALL be empty.

**Validates: Requirements 2.4**

### Property 7: Command-Only Mutation

*For any* Document modification, the modification SHALL only occur through Command execution, not through direct Scene mutation.

**Validates: Requirements 3.1, 3.2**

### Property 8: Undo Stack Management

*For any* successfully executed Command, the undo stack size SHALL increase by one.

**Validates: Requirements 3.4**

### Property 9: Undo Reversal

*For any* Command that modifies Document state, executing then undoing SHALL restore the Document to its previous state.

**Validates: Requirements 3.5**

### Property 10: Command Serialization Round-Trip

*For any* Command, serializing then deserializing SHALL produce an equivalent Command.

**Validates: Requirements 3.6**

### Property 11: UserAction to Command Translation

*For any* UserAction, the AppController SHALL generate the appropriate Command(s) without error.

**Validates: Requirements 4.2**

### Property 12: Document Event Propagation

*For any* Document modification, the registered listeners SHALL receive the corresponding event.

**Validates: Requirements 4.5, 5.1, 5.2**

### Property 13: Move Command Correctness

*For any* non-empty SelectionState and offset, executing Move SHALL translate all selected entities by the offset.

**Validates: Requirements 6.1**

### Property 14: Copy Command Correctness

*For any* non-empty SelectionState and offset, executing Copy SHALL create duplicates of all selected entities at the offset positions.

**Validates: Requirements 6.2**

### Property 15: Delete Command Correctness

*For any* non-empty SelectionState, executing Delete SHALL remove all selected entities from the Document.

**Validates: Requirements 6.3**

### Property 16: Empty Selection Error

*For any* editing command (Move, Copy, Delete) with empty SelectionState, the command SHALL return an error without modifying the Document.

**Validates: Requirements 6.5**

### Property 17: Selection Highlight Toggle

*For any* entity, when selected the renderer highlight state SHALL be true, and when deselected it SHALL be false.

**Validates: Requirements 8.1, 8.2**

### Property 18: SelectionState Serialization Round-Trip

*For any* SelectionState, serializing to JSON then deserializing SHALL produce an equivalent SelectionState with all entity IDs and mode preserved.

**Validates: Requirements 9.1, 9.2, 9.3, 9.4**

## Error Handling

### ControllerError

```rust
#[derive(Debug, thiserror::Error)]
pub enum ControllerError {
    #[error("No entities selected")]
    EmptySelection,
    
    #[error("Entity not found: {0}")]
    EntityNotFound(EntityId),
    
    #[error("Command execution failed: {0}")]
    CommandFailed(#[from] CommandError),
    
    #[error("Document error: {0}")]
    DocumentError(#[from] DocumentError),
}
```

### DocumentError

```rust
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error("Entity not found: {0}")]
    EntityNotFound(EntityId),
    
    #[error("Layer not found: {0}")]
    LayerNotFound(String),
    
    #[error("CRDT sync error: {0}")]
    CrdtError(String),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
}
```

## Testing Strategy

### Dual Testing Approach

This design requires both unit tests and property-based tests:

1. **Unit Tests**: Verify specific examples and edge cases
2. **Property-Based Tests**: Verify universal properties across all inputs

### Property-Based Testing Framework

- **Library**: `proptest` (Rust)
- **Minimum Iterations**: 100 per property test
- **Test Annotation Format**: `// **Feature: architecture-refactoring, Property N: <property_text>**`

### Test Categories

#### 1. Document Tests
- Entity CRUD operations
- CRDT convergence
- Event emission

#### 2. SelectionState Tests
- Add/remove/toggle operations
- Clear operation
- Serialization round-trip

#### 3. Command Tests
- Execute/undo symmetry
- Serialization round-trip
- Error handling for invalid state

#### 4. AppController Tests
- UserAction handling
- Selection integration with editing commands
- Headless instantiation

#### 5. Integration Tests
- Full workflow: select → edit → undo
- Document-Scene synchronization
- Multi-user collaboration simulation

### Test Utilities

```rust
// Test helper for creating documents with entities
pub fn create_test_document(entities: Vec<Entity>) -> Document {
    let mut doc = Document::new();
    for entity in entities {
        doc.add_entity(entity);
    }
    doc
}

// Test helper for creating selection with IDs
pub fn create_test_selection(ids: Vec<EntityId>) -> SelectionState {
    let mut selection = SelectionState::new();
    for id in ids {
        selection.add(id);
    }
    selection
}

// Proptest strategy for generating random entities
pub fn arb_entity() -> impl Strategy<Value = Entity> {
    prop_oneof![
        arb_line(),
        arb_circle(),
        arb_arc(),
    ]
}
```
