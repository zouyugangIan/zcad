# Hy-CAD Detailed Implementation Roadmap

## Phase 1: The Perfect Viewer (Current Focus)

**Goal**: Create a world-class, high-performance DXF/DWG viewer that runs in the browser.

### 1. Core Architecture & Rendering
- [x] 1.1 Set up project structure and core data types
  - [x] Create Cargo workspace configuration
  - [x] Implement core geometry data structures (`GeometryData`, `Entity`, `Layer`)
  - [x] Define error handling types (`CadError`, `RenderError`)
  - _Requirements: 2.1, 2.2, 2.3_

- [x] 1.2 Implement WGPU rendering foundation
  - [x] Basic WGPU renderer setup (Device, Queue, Surface)
  - [x] Geometry rendering pipeline (Shaders, Buffers)
  - [x] Advanced 2D geometry kernel (Adaptive precision)
  - [x] Performance optimizations (Spatial Indexing, Batching)
  - _Requirements: 5.1, 5.2, 5.3_

- [x] 1.3 Fix Critical Rendering Bugs
  - [x] 1.3.1 Fix MSAA texture size synchronization
    - **Problem**: MSAA texture (2048x958) does not match Surface texture (2560x1198) on resize.
    - **Action**:
      - Implement `resize()` handler in `renderer.rs` to recreate `msaa_texture`.
      - Add check in `render()`: `if surface_config.width != msaa_texture.width { recreate() }`.
    - _Requirements: 5.2_
  - [x] 1.3.2 Fix render loop initialization
    - **Problem**: Blank screen on start until devtools opened.
    - **Action**:
      - Add explicit `request_redraw()` call after Wasm initialization in `lib.rs`.
      - Verify `requestAnimationFrame` loop in `index.html` starts immediately.
    - _Requirements: 1.1_
  - [x] 1.3.3 Fix line flickering (Z-fighting)
    - **Problem**: Lines flicker at certain zoom levels due to depth precision.
    - **Action**:
      - Implement "Logarithmic Depth Buffer" in `line.wgsl` vertex shader.
      - Tune `wgpu::DepthBias` state in pipeline configuration.
    - _Requirements: 5.3_

### 2. File Parsing & Data
- [x] 2.1 Develop DXF file parsing system
  - [x] Core DXF parser (streaming)
  - [x] File loading optimizations (Progressive loading)
  - [x] Comprehensive entity support (Lines, Circles, Arcs, Polylines)
  - [x] Color system implementation (ACI, True Color, ByLayer)
  - _Requirements: 1.1, 1.4, 9.1-9.10_

- [ ] 2.2 Enhance File Support
  - [ ] 2.2.1 Implement DWG support (Read-only)
    - Create `hycad-dwg-parser` crate.
    - Integrate `libopencad` (C++ lib) via `bindgen` or use ODA SDK (if licensed).
    - Implement `DwgParser` struct implementing `FileParser` trait.
    - Map DWG entity types to `hycad-core-types::Entity`.
    - _Requirements: 1.1_
  - [ ] 2.2.2 Add Export Capabilities
    - Implement `DxfWriter` trait in `hycad-parser`.
    - Add `export_to_pdf` function using `printpdf` crate.
    - Add `export_to_svg` function for web embedding.
    - _Requirements: 1.5_

### 3. User Interface & Tools
- [x] 3.1 Build egui-based user interface
  - [x] Main application layout
  - [x] Viewport transformation system (Pan/Zoom)
  - [x] Layer management UI
  - [x] Selection tools (Window, Crossing)
  - _Requirements: 1.4, 3.2_

- [x] 3.2 Implement Command System
  - [x] Command pattern infrastructure (Undo/Redo)
  - [x] Basic drawing commands (Line, Circle)
  - [x] Modification commands (Move, Copy, Rotate)
  - [x] Precision input (Snaps, Ortho, Polar)
  - _Requirements: 3.1, 3.3, 3.4_

- [x] 3.3 Modern Text Rendering
  - [x] WebFont integration (Google Fonts)
  - [x] Canvas 2D text overlay
  - [x] Accurate text measurement
  - _Requirements: 7.1-7.5, 8.1-8.5_

## Phase 2: Cloud Native Foundation (The "Figma" Shift)

**Goal**: Transform the file-based viewer into a database-centric, real-time collaborative platform.

### 4. Cloud Infrastructure (Backend)
- [ ] 4.1 Initialize Server Crate (`hycad-server`)
  - [ ] Create new crate `hycad-server` in workspace.
  - [ ] Set up `axum` 0.7+ web framework with `tokio` runtime.
  - [ ] Configure `tracing-subscriber` for structured JSON logging.
  - [ ] Implement `GET /health` and `GET /metrics` endpoints.
  - _Requirements: 10.5_

- [ ] 4.2 Database Design & Setup
  - [ ] Provision PostgreSQL 15+ database (AWS RDS / Supabase).
  - [ ] Design & Apply Schema using `sqlx` migrations:
    - `CREATE TABLE users (id UUID PRIMARY KEY, email VARCHAR, password_hash VARCHAR, ...)`
    - `CREATE TABLE teams (id UUID PRIMARY KEY, name VARCHAR, ...)`
    - `CREATE TABLE projects (id UUID PRIMARY KEY, team_id UUID, ...)`
    - `CREATE TABLE commits (id UUID PRIMARY KEY, project_id UUID, parent_hash CHAR(64), ...)`
    - `CREATE TABLE snapshots (id UUID PRIMARY KEY, commit_id UUID, s3_key VARCHAR)`
  - [ ] Implement `DbClient` struct wrapping `sqlx::PgPool`.
  - _Requirements: 10.3, 10.5_

- [ ] 4.3 Authentication System
  - [ ] Implement `AuthService` struct.
  - [ ] Add `POST /api/auth/register` (Argon2 password hashing).
  - [ ] Add `POST /api/auth/login` (Issue JWT with 24h expiry).
  - [ ] Implement `AuthMiddleware` for Axum to validate JWT header.
  - _Requirements: 10.5_

- [ ] 4.4 Object Storage Integration
  - [ ] Add `aws-sdk-s3` dependency.
  - [ ] Implement `BlobStore` trait:
    - `async fn put(&self, key: &str, data: &[u8]) -> Result<()>`
    - `async fn get(&self, key: &str) -> Result<Vec<u8>>`
  - [ ] Implement `S3BlobStore` struct using AWS SDK.
  - _Requirements: 10.3, 10.5_

### 5. Data Layer Transformation ("No-Files")
- [ ] 5.1 Define Internal Binary Format
  - [ ] Create `hycad-format` crate.
  - [ ] Define `Chunk` struct using `flatbuffers` for zero-copy deserialization.
  - [ ] Implement `serialize_entity` and `deserialize_entity` functions.
  - [ ] Create benchmarks comparing `bincode` vs `flatbuffers` size/speed.
  - _Requirements: 10.3_

- [ ] 5.2 Implement "Import Pipeline"
  - [ ] Create `ImportWorker` struct in `hycad-server`.
  - [ ] Implement `parse_dxf_to_chunks` function.
  - [ ] Logic: Upload DXF -> Parse -> Split into 1000-entity Chunks -> Upload to S3 -> Create Commit.
  - _Requirements: 10.3, 10.4_

- [ ] 5.3 Build Version Control Logic (The "Git" Layer)
  - [ ] Implement `Commit` logic:
    - `fn create_commit(parent: Hash, changes: Vec<Op>) -> Hash`
  - [ ] Implement `Branch` logic:
    - `fn create_branch(name: &str, commit_hash: Hash)`
  - [ ] Implement `Checkout` API:
    - `GET /api/projects/:id/checkout?commit=HASH` -> Returns list of Chunk IDs.
  - _Requirements: 10.4_

### 6. Real-time Collaboration Engine
- [ ] 6.1 WebSocket Infrastructure
  - [ ] Add `GET /ws` endpoint in Axum with `axum::extract::ws::WebSocketUpgrade`.
  - [ ] Define binary protocol using `bincode`:
    - `enum ClientMsg { JoinRoom(UUID), Op(Vec<u8>), CursorMove(Pos) }`
    - `enum ServerMsg { Sync(Vec<u8>), PeerCursor(ID, Pos) }`
  - [ ] Implement `RoomManager` actor (using `tokio::sync::broadcast`).
  - _Requirements: 10.1_

- [ ] 6.2 CRDT Integration (Conflict Resolution)
  - [ ] Add `yrs` (Yjs Rust port) dependency.
  - [ ] Create `DocumentState` struct wrapping `yrs::Doc`.
  - [ ] Map `GeometryData` to `yrs::Map` (Layers) and `yrs::Array` (Entities).
  - [ ] Implement `apply_update` and `encode_state_vector` for sync.
  - _Requirements: 10.1_

- [ ] 6.3 Presence System
  - [ ] Define `UserPresence` struct:
    - `pub struct UserPresence { user_id: UUID, cursor: Point2D, selection: Vec<EntityId>, color: Color }`
  - [ ] Implement ephemeral broadcast loop (30Hz throttle).
  - [ ] Update `hycad-app-cloud` to render `RemoteCursor` entities.
  - _Requirements: 10.2_

## Phase 3: Intelligence & Expansion

**Goal**: Introduce AI capabilities and specialized domain tools.

### 7. AI & Automation
- [ ] 7.1 AI Infrastructure
  - [ ] Create `hycad-ai` crate.
  - [ ] Implement `LlmClient` trait.
  - [ ] Implement `OpenAIAdapter` and `GeminiAdapter` structs.
  - [ ] Create server-side proxy `POST /api/ai/completion` to hide API keys.
  - _Requirements: 11.1_

- [ ] 7.2 "Copilot" Command Interface
  - [ ] Design System Prompt for Intent Classification:
    - "Input: 'Draw a 10x10 box' -> Output: `Command::Rect { w: 10, h: 10 }`"
  - [ ] Implement `ChatWidget` in `hycad-ui-egui`.
  - [ ] Connect `ChatWidget` output to `CommandManager::execute_script`.
  - [ ] Implement "Context Injection": Send current selection + layer names in prompt.
  - _Requirements: 11.1_

- [ ] 7.3 Generative Design Engine
  - [ ] Create `ConstraintSolver` struct (using `cassowary` or custom).
  - [ ] Define `Constraint` enum: `Equal, GreaterThan, Distance(p1, p2, d)`.
  - [ ] Implement `LayoutGenerator` using Wave Function Collapse (WFC).
  - [ ] Create UI for defining constraints (e.g., "Room Area > 20m²").
  - _Requirements: 11.2_

### 8. Advanced Ecosystem
- [ ] 8.1 Plugin System Expansion
  - [ ] Finalize `hycad-plugin-api` with stable Wasm ABI (WIT).
  - [ ] Implement `PluginRuntime` using `wasmtime` for sandboxed execution.
  - [ ] Create `PluginRegistry` API (`GET /api/plugins`).
  - _Requirements: 2.5_

- [ ] 8.2 3D & BIM Capabilities
  - [ ] Update `GeometryData` to support 3D:
    - `enum Entity { ..., Box3D, Sphere, Mesh }`
  - [ ] Implement `Camera3D` controller (Orbit, Pan, Zoom).
  - [ ] Integrate `ifc-rs` for IFC file parsing.
  - _Requirements: 1.2 (Future)_
