# Implementation Roadmap & Tasks (Gemini 3.0)

This document tracks the progress of the architecture refactoring.

## Phase 1: Foundation & Separation
Goal: Establish the new module structure and decoupling basics without breaking the app.

- [ ] **Task 1.1: Create `hycad-model` Crate**
    - Extract basic entity types (`Entity`, `Layer`, `Point2D`) from `hycad-core-types` or re-export them.
    - Define the `Document` struct.
    - Move `CrdtSync` logic into `Document`.
- [ ] **Task 1.2: Create `hycad-controller` Crate**
    - Define `UserAction` enum (high-level intents).
    - Create basic `AppController` struct.
    - Move `CommandManager` ownership here.

## Phase 2: The Document-Scene Bridge
Goal: Make the Scene reactive to the Document.

- [ ] **Task 2.1: Event Bus Implementation**
    - Implement a lightweight Observer pattern in `Document`.
    - Events: `EntityAdded`, `EntityRemoved`, `EntityModified`, `LayerUpdated`.
- [ ] **Task 2.2: Scene Listener Adapter**
    - Modify `Scene` to accept external updates via a `sync_from_document` or event listener method.
    - *Temporary:* Keep `Scene` mutable but mark methods as "Deprecated - use Document".

## Phase 3: Controller Integration
Goal: Move logic out of `main.rs`.

- [ ] **Task 3.1: Abstract Input Handling**
    - Create an input mapper in `AppController` that takes generic input (mouse/keyboard) and produces `UserAction`.
- [ ] **Task 3.2: Refactor Desktop App**
    - Replace internal state logic in `DesktopApp` with an instance of `AppController`.
    - Route Winit events -> AppController.

## Phase 4: Command Pattern Migration
Goal: Enforce strict command usage.

- [ ] **Task 4.1: Command Trait Update**
    - Update `Command` trait: `execute(&self, doc: &mut Document)` instead of `execute(&self)`.
- [ ] **Task 4.2: Migrate Core Commands**
    - Rewrite `DrawLineCommand`, `DrawCircleCommand`, etc., to modify `Document` (CRDT) instead of `Scene`.
- [ ] **Task 4.3: Migrate Property Commands**
    - Convert direct UI mutations (Color Change, Visibility) into formal Commands.
    - Remove `UIEvent::LayerColorChanged` handling from `main.rs` and route via Controller.

## Phase 5: Loop Decoupling & Cleanup
Goal: Performance and code cleanliness.

- [ ] **Task 5.1: Split Update/Render**
    - Refactor `DesktopApp::run` (or winit event loop) to explicitly distinguish between `Update` phase and `Render` phase.
- [ ] **Task 5.2: Remove Deprecated Code**
    - Remove direct `Scene` mutation methods.
    - Remove old `CrdtSync` module if fully absorbed into `hycad-model`.

## Phase 6: Verification
- [ ] **Task 6.1: Headless Test Suite**
    - Write a test that instantiates `AppController`, draws a line, undoes it, and asserts the state—without a window.
- [ ] **Task 6.2: Collaboration Test**
    - Verify that two `Document` instances sync correctly via binary patches.
