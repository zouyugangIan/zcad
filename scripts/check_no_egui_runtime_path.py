#!/usr/bin/env python3
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover
    tomllib = None


ROOT = Path(__file__).resolve().parents[1]

ROOT_CARGO = ROOT / "Cargo.toml"
START_SH = ROOT / "start-dev-server.sh"
START_PS1 = ROOT / "start-dev-server.ps1"
TAURI_CARGO = ROOT / "apps/hycad-desktop-tauri/src-tauri/Cargo.toml"
TAURI_CONF = ROOT / "apps/hycad-desktop-tauri/src-tauri/tauri.conf.json"
CLOUD_CARGO = ROOT / "hycad-app-cloud/Cargo.toml"

BLOCKED_WORKSPACE_MEMBERS = {"hycad-ui-egui", "hycad-app-desktop"}
BLOCKED_DEPENDENCIES = {"hycad-ui-egui", "egui", "egui-winit", "eframe"}


def fail(message: str) -> None:
    print(f"[no-egui-runtime] {message}")
    sys.exit(1)


def read_workspace_members(path: Path) -> list[str]:
    text = path.read_text(encoding="utf-8")

    if tomllib is not None:
        data = tomllib.loads(text)
        workspace = data.get("workspace", {})
        members = workspace.get("members", [])
        if isinstance(members, list) and all(isinstance(x, str) for x in members):
            return [x.strip() for x in members]

    match = re.search(r"members\s*=\s*\[(.*?)\]", text, flags=re.S)
    if not match:
        fail(f"cannot parse workspace members from {path}")
    raw = match.group(1)
    return [item.strip().strip('"') for item in raw.split(",") if item.strip()]


def ensure_default_unified(path: Path, expected_fragment: str) -> None:
    text = path.read_text(encoding="utf-8")
    if expected_fragment not in text:
        fail(f"default unified entry missing in {path}")


def read_dependency_keys(path: Path) -> set[str]:
    text = path.read_text(encoding="utf-8")
    if tomllib is None:
        keys: set[str] = set()
        in_deps = False
        for raw_line in text.splitlines():
            line = raw_line.strip()
            if line.startswith("[") and line.endswith("]"):
                in_deps = line == "[dependencies]"
                continue
            if not in_deps or not line or line.startswith("#") or "=" not in line:
                continue
            key = line.split("=", 1)[0].strip()
            if key:
                keys.add(key)
        return keys

    parsed = tomllib.loads(text)
    deps = parsed.get("dependencies", {})
    if not isinstance(deps, dict):
        fail(f"invalid dependencies table in {path}")
    keys = set()
    for key in deps.keys():
        if isinstance(key, str):
            keys.add(key)
    return keys


def ensure_no_blocked_dependencies(path: Path) -> None:
    keys = read_dependency_keys(path)
    blocked = sorted(name for name in keys if name in BLOCKED_DEPENDENCIES)
    if blocked:
        fail(f"blocked dependencies in {path}: {', '.join(blocked)}")


def ensure_tauri_reuses_canonical_frontend(path: Path) -> None:
    payload = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(payload, dict):
        fail(f"invalid tauri config payload: {path}")

    build = payload.get("build")
    if not isinstance(build, dict):
        fail(f"missing build config in {path}")

    frontend_dist = build.get("frontendDist")
    if frontend_dist != "../../hycad-web-ui/out":
        fail(
            "tauri frontendDist must point to canonical web output "
            f"(got {frontend_dist!r})"
        )

    before_build = build.get("beforeBuildCommand")
    before_dev = build.get("beforeDevCommand")
    if not isinstance(before_build, str) or "hycad-web-ui" not in before_build:
        fail("beforeBuildCommand must build canonical frontend (hycad-web-ui)")
    if not isinstance(before_dev, str) or "hycad-web-ui" not in before_dev:
        fail("beforeDevCommand must run canonical frontend dev server (hycad-web-ui)")


def main() -> None:
    members = set(read_workspace_members(ROOT_CARGO))
    blocked_members = sorted(
        name for name in members if name in BLOCKED_WORKSPACE_MEMBERS
    )
    if blocked_members:
        fail(
            "blocked workspace members detected: "
            + ", ".join(blocked_members)
            + " (keep code on disk but out of canonical build path)"
        )

    ensure_default_unified(START_SH, "ENTRY=${HYCAD_FRONTEND_ENTRY:-unified}")
    ensure_default_unified(
        START_PS1,
        '$entry = if ($env:HYCAD_FRONTEND_ENTRY) { $env:HYCAD_FRONTEND_ENTRY } else { "unified" }',
    )

    ensure_no_blocked_dependencies(TAURI_CARGO)
    ensure_no_blocked_dependencies(CLOUD_CARGO)
    ensure_tauri_reuses_canonical_frontend(TAURI_CONF)

    print(
        "[no-egui-runtime] OK canonical cloud/desktop runtime path is egui-free "
        "and desktop reuses hycad-web-ui"
    )


if __name__ == "__main__":
    main()
