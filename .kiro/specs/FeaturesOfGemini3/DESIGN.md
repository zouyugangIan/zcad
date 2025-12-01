# HyCAD Architecture Design Spec (Gemini 3.0)

## 1. Architectural Overview

The proposed architecture moves HyCAD towards a **Model-View-Controller (MVC)** pattern, adapted for a real-time graphics application.

### High-Level Diagram
```
[ Input Layers ]        [ Controller Layer ]           [ Model Layer ]               [ View Layer ]
Winit Events  ----> \
Plugin Msgs   ---->  | -> AppController  ---->  Command  ---->  Document (CRDT)  ---->  Render Scene
Network Msgs  ----> /          |                                    |                       |
                               |                                    v                       v
                           CmdFactory                          Persistence              WGPU / Monitor
```

## 2. Component Design

### 2.1. The Document (Model)
**Location:** `hycad-model` (New Crate or Module in Core)

The `Document` is the passive data container. It wraps the `yrs::Doc` (CRDT).

```rust
pub struct Document {
    // The raw CRDT document
    doc: yrs::Doc,
    
    // Transaction Manager for batching updates
    txn_manager: TransactionManager,
    
    // Signals for listeners (Observer Pattern)
    pub events: EventBus<DocEvent>,
}

pub enum DocEvent {
    EntityAdded(EntityId),
    EntityModified(EntityId),
    EntityRemoved(EntityId),
    LayerChanged(LayerId),
}
```

**Responsibility:** 
- Store the "Truth".
- Handle CRDT merging.
- Emit events when data changes (regardless of source: local undo, remote user, or direct command).

### 2.2. The AppController (Controller)
**Location:** `hycad-controller` (New Crate)

The "Brain" of the application. It sits between the raw OS/UI events and the Domain Model.

```rust
pub struct AppController {
    document: Arc<RwLock<Document>>,
    command_stack: CommandStack,
    selection_state: SelectionState,
    // No direct UI references!
}

impl AppController {
    pub fn dispatch_action(&mut self, action: UserAction) {
        match action {
            UserAction::DrawLine(p1, p2) => {
                let cmd = DrawLineCommand::new(p1, p2);
                self.execute(cmd);
            }
            UserAction::Undo => self.command_stack.undo(),
            _ => ...
        }
    }
}
```

### 2.3. The Reactive Scene (View Model)
**Location:** `hycad-core::Scene`

The `Scene` currently holds data. It will change to be a **Projection** of the `Document`.

- It subscribes to `Document` events.
- When `DocEvent::EntityAdded` fires, the Scene updates its GPU buffers.
- It does NOT allow public mutation methods anymore (except via internal sync mechanisms).

### 2.4. The Main Loop (Shell)
**Location:** `hycad-app-desktop/src/main.rs`

Simplified responsibility:
1. Init Window & WGPU.
2. Init `Document` & `AppController`.
3. Init `CadUI` (egui).
4. **Event Loop:**
   - Gather Input -> `controller.handle_input(input)`.
   - `controller.update()` (Process logic, physics, network sync).
   - `renderer.draw(scene)`.

## 3. Key Patterns & Flows

### 3.1. Command Execution Flow
1. **User** clicks "Red Layer" in UI.
2. **UI** emits `Action::SetLayerColor("Red")`.
3. **Controller** receives Action.
4. **Controller** constructs `ChangeLayerColorCommand`.
5. **Controller** calls `cmd.execute(&mut document)`.
6. **Command** modifies `yrs::Doc` inside `Document`.
7. **Document** emits `LayerChanged` event.
8. **Scene** listens to event -> Updates GPU Uniform buffer.
9. **UI** listens to event -> Updates Color Picker widget state.

### 3.2. Collaboration Flow
1. **Network** receives binary delta from peer.
2. **CollaborationService** calls `document.apply_update(delta)`.
3. **Document** merges CRDT.
4. **Document** emits `EntityAdded` event.
5. **Scene** adds new mesh to GPU.
6. *Note:* The Controller is NOT involved in this path (passive update), ensuring consistency.

## 4. Data Structure Migration

| Current | New |
| :--- | :--- |
| `Scene` (Source of Truth) | `Document` (Source of Truth) |
| `Command` modifies `Scene` | `Command` modifies `Document` |
| `DesktopApp` holds logic | `AppController` holds logic |
| `UIEvent` mutates state | `UIEvent` maps to `UserAction` |

## 5. Technology Stack Changes
*   **New Crate:** `hycad-controller`
*   **New Crate/Module:** `hycad-model` (extracting data definitions from core-types if needed)
*   **Dependency:** `hycad-ui-egui` will depend on `hycad-controller` (for types) but NOT `hycad-app-desktop`.

```