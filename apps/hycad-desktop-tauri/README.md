# hycad-desktop-tauri

Tauri v2 desktop shell for unified `apps/hycad-web-ui` (Vite static output).

## Prerequisites

- Bun 1.3.6+
- Rust stable
- Tauri system dependencies (WebView2 / WKWebView / WebKitGTK)

## Linux one-click dependencies (2026)

Use the repository script to install GTK/WebKit/pkg-config dependencies required by `tauri` (including `gdk-3.0` / `atk`):

```bash
# preview commands
bash scripts/install_tauri_linux_deps.sh --dry-run

# install
bash scripts/install_tauri_linux_deps.sh
```

Then verify desktop shell compilation:

```bash
cargo check --manifest-path apps/hycad-desktop-tauri/src-tauri/Cargo.toml
```

## Development

```bash
bun install --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

## Build

```bash
bun run build
```

The build runs the Vite static output and packages `apps/hycad-web-ui/out` into desktop bundles.
