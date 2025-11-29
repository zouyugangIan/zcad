# Hy-CAD Project Structure

## Workspace Organization

```
zcad/
├── hycad-core-types/     # Shared type definitions (Entity, Color, Layer, etc.)
├── hycad-core/           # GPU rendering engine (WGPU-based)
├── hycad-parser/         # DXF file parsing and export
├── hycad-commands/       # Command pattern implementation (undo/redo)
├── hycad-ui-egui/        # egui-based UI components
├── hycad-plugin-api/     # Plugin system API
├── hycad-plugin-designer/# Parametric design plugin
├── hycad-app-cloud/      # WebAssembly web application
├── hycad-app-desktop/    # Native desktop application
└── dev-server/           # Rust-based HTTPS development server
```

## Crate Dependencies (Bottom-Up)

```
hycad-core-types          # Foundation - no internal deps
       ↓
hycad-parser              # Depends on core-types
hycad-core                # Depends on core-types
       ↓
hycad-commands            # Depends on core-types
hycad-ui-egui             # Depends on core-types, commands
       ↓
hycad-plugin-api          # Depends on core-types
       ↓
hycad-app-cloud           # Depends on all above
hycad-app-desktop         # Depends on all above
```

## Key Module Responsibilities

### hycad-core-types
- `geometry.rs` - Entity types (Line, Circle, Arc, Text, etc.)
- `layer_index.rs` - Layer management types
- `linetype.rs` - Line pattern definitions
- `font_mapper.rs` - CAD font to system font mapping
- `error.rs` - Common error types

### hycad-core
- `renderer.rs` - Main CadRenderer, ViewTransform
- `batch_manager.rs` - Geometry batching for GPU
- `spatial_index.rs` - R-tree spatial queries
- `gpu_culling.rs`, `gpu_tessellation.rs` - GPU compute
- `color_resolver.rs`, `lineweight_resolver.rs` - Style resolution
- `shaders/` - WGSL shader files

### hycad-parser
- `dxf_parser.rs` - DXF file reading
- `dxf_exporter.rs` - DXF file writing
- `streaming.rs` - Progressive/chunked loading
- `hatch_parser.rs` - Hatch pattern parsing
- `error_recovery.rs` - Graceful error handling

### hycad-commands
- `command_trait.rs` - Command interface
- `command_manager.rs` - Undo/redo stack
- `drawing_commands.rs` - Line, Circle, Arc, etc.
- `editing_commands.rs` - Move, Copy, Delete
- `selection_system.rs` - Entity selection logic

### hycad-app-cloud
- `lib.rs` - WASM entry point, JavaScript bindings
- `web_canvas.rs` - Canvas/WebGPU integration
- `viewport_interaction.rs` - Pan, zoom, mouse handling
- `progressive_loader.rs` - Chunked file loading
- `*.html` - Test and demo pages

## Conventions

- Each crate re-exports `hycad_core_types::*` for convenience
- Public APIs exposed via `pub use` in `lib.rs`
- Tests in `tests/` use property-based testing (proptest)
- Shaders in `.wgsl` format under `src/shaders/`
