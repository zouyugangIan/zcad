# hycad-desktop-tauri

Tauri v2 desktop shell for unified `apps/hycad-web-ui` (Vite static output).

## Prerequisites

- Bun 1.3.6+
- Rust and the `wasm32-unknown-unknown` target from the repository's `rust-toolchain.toml`
- `wasm-pack` 0.15.0 for rebuilding the shared frontend
- Tauri system dependencies (WebView2 / WKWebView / WebKitGTK)

Run the commands below from the repository root.

## Linux dependencies

Use the repository script to install GTK/WebKit/pkg-config dependencies required by `tauri` (including `gdk-3.0` / `atk`):

```bash
# preview commands
bash scripts/install_tauri_linux_deps.sh --dry-run

# install
bash scripts/install_tauri_linux_deps.sh
```

Then verify desktop shell compilation:

```bash
cargo check --locked --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml
```

## Development

```bash
bun ci --cwd apps/hycad-web-ui
bun ci --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

Tauri builds the frontend WASM, starts Vite at `http://127.0.0.1:3000`, and
opens the desktop window after Cargo finishes. Keep the command running while
using the app. Wait for the desktop window on the first build.

The desktop Cargo workspace uses LLVM so Tauri build scripts can run on
toolchains where Cranelift cannot execute `llvm.x86.sse2.pmulhu.w`.

## Build

```bash
bun run --cwd apps/hycad-desktop-tauri build
```

The build runs the Vite static output and packages `apps/hycad-web-ui/out` into desktop bundles.
