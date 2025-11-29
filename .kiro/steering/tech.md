# Hy-CAD Technology Stack

## Language & Runtime

- Rust (edition 2021, requires 1.70+)
- WebAssembly (wasm32 target for web)
- Native binaries for desktop

## Build System

- Cargo workspace with multiple crates
- wasm-pack for WebAssembly builds
- Resolver version 2

## Core Dependencies

| Category | Library | Version |
|----------|---------|---------|
| Graphics | wgpu | 27 |
| Windowing | winit | 0.30 |
| UI | egui, egui-wgpu | 0.33 |
| Math | glam | 0.30 |
| Serialization | serde, serde_json | 1.0 |
| DXF Parsing | dxf | 0.6 |
| Text Rendering | glyphon | git (main) |
| Spatial Index | rstar | 0.12 |
| Async (server) | tokio | 1.x |
| HTTP (server) | warp | 0.3 |

## Web-Specific Dependencies

- wasm-bindgen, wasm-bindgen-futures
- web-sys, js-sys
- console_error_panic_hook, console_log

## Common Commands

```bash
# Build all workspace members
cargo build --release

# Build WebAssembly (from hycad-app-cloud directory)
cd hycad-app-cloud
wasm-pack build --target web --release

# Run desktop application
cargo run --package hycad-app-desktop --release

# Run development server
cargo run -p dev-server -- --host 0.0.0.0 --port 3000

# Run all tests
cargo test

# Run specific package tests
cargo test --package hycad-parser
cargo test --package hycad-core

# Run benchmarks
cd hycad-core && cargo bench

# Code quality
cargo clippy --all-targets --all-features
cargo fmt --all

# Generate documentation
cargo doc --open --no-deps
```

## Feature Flags

- `hycad-core`: `performance-tests`, `rayon` (parallel processing)
- `hycad-app-cloud`: `webgl` feature enabled on wgpu

## Testing

- Unit tests in each crate
- Property-based tests using `proptest`
- Integration tests in `tests/` directories
- Performance benchmarks using `criterion`
