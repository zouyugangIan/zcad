# hycad-desktop-tauri

Tauri v2 desktop shell for unified `apps/hycad-web-ui` (Next 16 static export).

## Prerequisites

- Node.js 20.9+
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
cd apps/hycad-desktop-tauri
npm install
npm run dev
```

## Build

```bash
npm run build
```

The build runs Next static export and packages `apps/hycad-web-ui/out` into desktop bundles.
