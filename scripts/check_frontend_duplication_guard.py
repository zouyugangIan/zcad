#!/usr/bin/env python3
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENTRY_APP = ROOT / "apps/hycad-web-ui/src/main.ts"
RENDER_TEST_APP = ROOT / "apps/hycad-web-ui/src/RenderTestApp.tsx"
PACKAGE_JSON = ROOT / "apps/hycad-web-ui/package.json"
VITE_CONFIG = ROOT / "apps/hycad-web-ui/vite.config.ts"
SYNC_SCRIPT = ROOT / "apps/hycad-web-ui/scripts/sync-workspace-assets.cjs"
COMMAND_WORKSPACE = ROOT / "hycad-app-cloud/index.html"
WEB_ERROR_HANDLER = ROOT / "hycad-app-cloud/src/web_error_handler.rs"
WASM_DRAWING_API = ROOT / "hycad-app-cloud/src/wasm_api/drawing.rs"


def fail(message: str) -> None:
    print(f"[frontend-guard] {message}")
    sys.exit(1)


def read(path: Path) -> str:
    if not path.is_file():
        fail(f"missing required architecture file: {path.relative_to(ROOT)}")
    return path.read_text(encoding="utf-8")


def require_all(label: str, text: str, tokens: tuple[str, ...]) -> None:
    missing = [token for token in tokens if token not in text]
    if missing:
        fail(f"{label} is missing required tokens: {', '.join(missing)}")


def reject_all(label: str, text: str, tokens: tuple[str, ...]) -> None:
    present = [token for token in tokens if token in text]
    if present:
        fail(f"{label} contains retired pipeline tokens: {', '.join(present)}")


def main() -> None:
    entry_app = read(ENTRY_APP)
    render_test_app = read(RENDER_TEST_APP)
    package_json = read(PACKAGE_JSON)
    vite_config = read(VITE_CONFIG)
    sync_script = read(SYNC_SCRIPT)
    command_workspace = read(COMMAND_WORKSPACE)
    web_runtime = read(WEB_ERROR_HANDLER) + read(WASM_DRAWING_API)

    require_all(
        "distribution entry",
        entry_app,
        (
            './workspace/index.html?source=canonical-workspace',
            'RENDER_TEST_SURFACE = "render-test"',
            "window.location.replace(COMMAND_WORKSPACE_SRC)",
            'import("./render-test-main")',
        ),
    )
    require_all(
        "render diagnostics",
        render_test_app,
        (
            'data-testid="render-test-shell"',
            './workspace/index.html?source=render-test-return',
        ),
    )
    require_all(
        "command workspace",
        command_workspace,
        (
            'id="ribbon-toolbar"',
            'id="command-input"',
            'id="cad-canvas"',
            "app.needs_render()",
        ),
    )
    require_all(
        "workspace packaging",
        package_json + vite_config + sync_script,
        (
            '"sync:workspace"',
            'const workspaceRoute = "/workspace/"',
            'path.join(projectRoot, "public", "workspace")',
        ),
    )

    active_entry_sources = "\n".join(
        (entry_app, render_test_app, package_json, vite_config, sync_script)
    )
    reject_all(
        "active frontend entry/build sources",
        active_entry_sources,
        ("cloud-shell", "compat=1", "compat-shell", "sync:cloud-shell"),
    )
    reject_all(
        "command workspace",
        command_workspace,
        (
            "__HYCAD_COMPAT_WINDOW__",
            "[compat-shell]",
            'data-testid="compat-shell-banner"',
            ".fillText(",
            ".strokeText(",
            "mobile-web-app-capable",
            "apple-mobile-web-app-status-bar-style",
        ),
    )
    reject_all(
        "web runtime",
        web_runtime,
        (
            "setup_offline_support",
            '"serviceWorker"',
            '"sw.js"',
            "pub fn update_preview",
            "pub fn clear_preview",
        ),
    )

    retired_text_files = (
        ROOT / "hycad-core/src/text_renderer_canvas.rs",
        ROOT / "hycad-core/src/text_gpu_renderer.rs",
        ROOT / "hycad-core/src/text_atlas.rs",
        ROOT / "hycad-core/src/shaders/sdf_text.wgsl",
        ROOT / "hycad-core/shaders/text.wgsl",
        ROOT / "hycad-app-cloud/manifest.json",
        ROOT / "hycad-app-cloud/sw.js",
        ROOT / "hycad-app-cloud/src/web_file_handler.rs",
        ROOT / "apps/hycad-web-ui/public/fonts",
    )
    remaining = [str(path.relative_to(ROOT)) for path in retired_text_files if path.exists()]
    if remaining:
        fail("retired text-render paths still exist: " + ", ".join(remaining))

    print(
        "[frontend-guard] OK "
        "(default=command-workspace, diagnostics=explicit, text-renderer=single-wgpu)"
    )


if __name__ == "__main__":
    main()
