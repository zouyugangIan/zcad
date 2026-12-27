# HyCAD

**English** · [简体中文](README.zh-CN.md)

HyCAD is a 2D CAD editor for the browser and desktop. Open local DXF and DWG
drawings, edit geometry with the ribbon or command line, and save your work as
DXF. Both versions share a Rust engine compiled to WebAssembly and use wgpu
to render drawings. The desktop app runs the web workspace in Tauri v2.

## Quick start

Install Bun 1.3.6 or later and rustup. The repository's
[`rust-toolchain.toml`](rust-toolchain.toml) selects Rust stable and the
`wasm32-unknown-unknown` target. Run all commands from the repository root.

Install the required version of `wasm-pack` once, then start the web app.

```bash
cargo install wasm-pack --locked --version 0.15.0
bash scripts/dev-web.sh
```

The script installs missing frontend dependencies and builds the engine and
DWG decoder. Keep the terminal open. When Vite prints `Local`, visit
[http://127.0.0.1:3000](http://127.0.0.1:3000/).

### Open a drawing

Press **Ctrl+O** (**⌘O** on macOS) or drop a file into the browser. Try
[test_colors.dxf](test_colors.dxf) from the repository root. You should see
six horizontal lines and two circles on colored layers.

| Format | Input limit | What to expect |
| --- | ---: | --- |
| DXF | 256 MiB | Open, edit, save and reopen the drawing. |
| [DWG sample](hycad-dwg/tests/fixtures/dimassoc-perpendicular.dwg) | 64 MiB | A worker decodes the file locally. Review the compatibility report and save edits as a DXF copy. |

**HyCAD cannot write DWG files.** See the [DWG compatibility notes](docs/benchmarks/dwg-open-2026-11.md)
for tested versions, conversion limits and benchmarks.

## Other ways to run HyCAD

### Desktop

Stop any development server on port 3000 first. Tauri starts its own Vite
server and opens a window when the Rust build finishes. On Linux, install
GTK and WebKitGTK with `bash scripts/install_tauri_linux_deps.sh`.
See the [desktop guide](apps/hycad-desktop-tauri/README.md) for platform
requirements and packaging.

```bash
bun ci --cwd apps/hycad-web-ui
bun ci --cwd apps/hycad-desktop-tauri
bun run --cwd apps/hycad-desktop-tauri dev
```

### Local static server

```bash
bun ci --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui serve
```

Wait for `Server listening` before opening [http://127.0.0.1:3100](http://127.0.0.1:3100/).
To reuse the existing `apps/hycad-web-ui/out-local/` build, run
`bun run --cwd apps/hycad-web-ui serve:prepared`.

To share the running app temporarily, install `cloudflared` and run this in
another terminal. The [Quick Tunnel](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)
prints a public `trycloudflare.com` URL.

```bash
cloudflared tunnel --url http://127.0.0.1:3100
```

## Deployment

Both builds write archives and SHA-256 checksums to `artifacts/release/`.

### Cloudflare Workers Static Assets

Every push to `main` triggers Cloudflare Workers Builds. After deployment, open
[HyCAD](https://hycad.q276238590.workers.dev/) and check the
[deployed commit](https://hycad.q276238590.workers.dev/version.json).

For manual deployment, use Node.js 22.12 or later to build and validate the package locally.

```bash
./scripts/deploy-cloudflare.sh --dry-run
```

After the check passes, sign in, verify the account and publish the same build.
See the [Cloudflare guide](deploy/cloudflare/README.md) for local preview and
deployment checks.

```bash
./scripts/wrangler.sh login
./scripts/wrangler.sh whoami
./scripts/deploy-cloudflare.sh --skip-build
```

### Self-hosted Linux server

The default package includes a static x86-64 musl server, web assets and a
systemd unit. Follow the [homelab guide](deploy/homelab/README.md) to prepare
the host, then replace `user@192.168.1.10` with your SSH destination.

```bash
./scripts/package-homelab.sh
HYCAD_SSH_PORT=22 ./scripts/deploy-homelab.sh user@192.168.1.10
```

## Developer guides

The following guides are in Chinese.

| Guide | Topics |
| --- | --- |
| [Web development](apps/hycad-web-ui/README.md) | Vite, build outputs, unit tests and browser tests |
| [Architecture](docs/ARCHITECTURE.md) | How `hycad-runtime` uses the pinned CADCraft core for documents, commands and undo history |
| [Roadmap](docs/UPGRADE.md) | Editing priorities, CADCraft comparison and the proposed GPUI desktop app |
| [Licensing](LICENSING.md) | Project licenses, commercial modules, fonts and third-party code |
