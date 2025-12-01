# HyCAD Architecture Refactoring Requirements (Gemini 3.0)

## 1. Introduction
This document outlines the requirements for the "Gemini 3.0" architectural refactoring of HyCAD. The primary goal is to transition the codebase from a functional prototype structure to a production-grade, scalable, and testable architecture. The core focus is on unifying the data model for seamless collaboration, enforcing a strict command pattern for state management, and decoupling the UI from the core logic.

## 2. Problem Statement (Current State)
Analysis of the codebase reveals several critical architectural debts:
*   **Split Source of Truth:** The rendering state (`Scene`) and the collaboration state (`CrdtSync`) exist independently. This requires dual maintenance of state logic and makes the "Local" vs. "Online" modes fundamentally different implementations.
*   **"God Class" Anti-Pattern:** The `DesktopApp` struct in `hycad-app-desktop` manages everything from low-level window events to high-level application logic, making it nearly impossible to test unit logic without a GUI environment.
*   **Leaky Abstractions:** UI Events directly mutate the Scene in some cases (e.g., layer color changes), bypassing the Command system. This breaks Undo/Redo functionality and synchronization capabilities.
*   **Coupled Render/Update Loops:** Logic processing and rendering happen sequentially in the same loop, meaning expensive logic blocks the UI, and low frame rates slow down logic processing.

## 3. Functional Requirements

### 3.1. Unified Document Model
*   **REQ-001:** The system MUST use a single source of truth for all geometric and non-geometric data.
*   **REQ-002:** The data model MUST be based on CRDTs (Conflict-free Replicated Data Types) to support real-time collaboration natively.
*   **REQ-003:** The rendering scene (`Scene`) MUST act strictly as a reactive cache/view of the CRDT Document. It must not be mutated directly by user inputs.

### 3.2. Strict Command System
*   **REQ-004:** ALL state mutations (geometry addition, property changes, layer modifications) MUST occur via the `Command` interface.
*   **REQ-005:** The system MUST support a global Undo/Redo stack that tracks all Commands.
*   **REQ-006:** Commands MUST be serializable to support saving, network transmission, and macro recording.

### 3.3. Headless Operation
*   **REQ-007:** The core application logic (loading files, executing commands, modifying geometry) MUST be runnable without a windowing system (Winit) or GPU context.
*   **REQ-008:** Integration tests MUST be able to instantiate an `AppController` and assert state changes programmatically.

### 3.4. Loop Separation
*   **REQ-009:** The application MUST separate the "Game Loop" (Logic Update) from the "Render Loop".
*   **REQ-010:** Input processing and command execution SHOULD NOT be blocked by rendering performance.

## 4. Non-Functional Requirements

### 4.1. Maintainability
*   **REQ-N01:** Architecture must adhere to the **Dependency Rule**: Inner layers (Core/Model) must not know about outer layers (UI/Desktop).
*   **REQ-N02:** `main.rs` files should be thin "Compositions Roots" that only wire up dependencies.

### 4.2. Performance
*   **REQ-N03:** The overhead of CRDT synchronization mapping to the Render Scene must be minimized (e.g., using dirty flags or incremental updates).
*   **REQ-N04:** The refactoring must NOT regress the current rendering performance (FPS).

### 4.3. Extensibility
*   **REQ-N05:** The new architecture must support future distinct frontends (e.g., a pure CLI version, a WASM-based Web version, or a different GUI framework) without changing the core logic.
