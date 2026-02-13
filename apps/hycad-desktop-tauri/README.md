# hycad-desktop-tauri

Tauri v2 desktop shell for the unified `apps/hycad-web-ui` frontend.

## Prerequisites

- Node.js 20+
- Rust stable toolchain
- Tauri system dependencies (WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS)

## Development

```bash
npm install
npm run dev
```

`tauri dev` starts Vite from `../hycad-web-ui` and opens the desktop shell.

## Build

```bash
npm run build
```

The release build first runs the web build and then packages the desktop app.
