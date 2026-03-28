#!/usr/bin/env python3
from __future__ import annotations

import json
import re
from pathlib import Path
from typing import NoReturn, cast

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover
    tomllib = None


ROOT = Path(__file__).resolve().parents[1]

ROOT_CARGO = ROOT / "Cargo.toml"
TAURI_CARGO = ROOT / "apps/hycad-desktop-tauri/src-tauri/Cargo.toml"
TAURI_CONF = ROOT / "apps/hycad-desktop-tauri/src-tauri/tauri.conf.json"
CLOUD_CARGO = ROOT / "hycad-app-cloud/Cargo.toml"

BLOCKED_WORKSPACE_MEMBERS = {"hycad-ui-egui", "hycad-app-desktop"}
BLOCKED_DEPENDENCIES = {"hycad-ui-egui", "egui", "egui-winit", "eframe"}


def fail(message: str) -> NoReturn:
    print(f"[no-egui-runtime] {message}")
    raise SystemExit(1)


def require_string_key_dict(value: object, *, label: str) -> dict[str, object]:
    if not isinstance(value, dict):
        fail(f"invalid {label}")

    typed: dict[str, object] = {}
    mapping = cast(dict[object, object], value)
    for key, item in mapping.items():
        if not isinstance(key, str):
            fail(f"{label} contains non-string key: {key!r}")
        typed[key] = item

    return typed


def maybe_string_list(value: object) -> list[str] | None:
    if not isinstance(value, list):
        return None

    items: list[str] = []
    raw_items = cast(list[object], value)
    for item in raw_items:
        if not isinstance(item, str):
            return None
        items.append(item)

    return items


def read_workspace_members(path: Path) -> list[str]:
    text = path.read_text(encoding="utf-8")

    if tomllib is not None:
        data = require_string_key_dict(
            cast(object, tomllib.loads(text)),
            label=f"TOML document in {path}",
        )
        workspace = data.get("workspace")
        if workspace is not None:
            workspace_table = require_string_key_dict(
                workspace,
                label=f"workspace table in {path}",
            )
            members = maybe_string_list(workspace_table.get("members"))
            if members is not None:
                return [member.strip() for member in members]

    match = re.search(r"members\s*=\s*\[(.*?)\]", text, flags=re.S)
    if match is None:
        fail(f"cannot parse workspace members from {path}")
    raw = match.group(1)
    return [item.strip().strip('"') for item in raw.split(",") if item.strip()]


def read_dependency_keys(path: Path) -> set[str]:
    text = path.read_text(encoding="utf-8")
    if tomllib is None:
        fallback_dependency_keys: set[str] = set()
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
                fallback_dependency_keys.add(key)
        return fallback_dependency_keys

    parsed = require_string_key_dict(
        cast(object, tomllib.loads(text)),
        label=f"TOML document in {path}",
    )
    deps = parsed.get("dependencies")
    if deps is None:
        fail(f"invalid dependencies table in {path}")
    deps_table = require_string_key_dict(
        deps,
        label=f"dependencies table in {path}",
    )
    parsed_dependency_keys: set[str] = set()
    for key in deps_table:
        parsed_dependency_keys.add(key)
    return parsed_dependency_keys


def ensure_no_blocked_dependencies(path: Path) -> None:
    keys = read_dependency_keys(path)
    blocked = sorted(name for name in keys if name in BLOCKED_DEPENDENCIES)
    if blocked:
        fail(f"blocked dependencies in {path}: {', '.join(blocked)}")


def ensure_tauri_reuses_canonical_frontend(path: Path) -> None:
    payload = require_string_key_dict(
        cast(object, json.loads(path.read_text(encoding="utf-8"))),
        label=f"tauri config payload: {path}",
    )
    build = require_string_key_dict(
        payload.get("build"),
        label=f"build config in {path}",
    )

    frontend_dist = build.get("frontendDist")
    if frontend_dist != "../../hycad-web-ui/out":
        fail(
            f"tauri frontendDist must point to canonical web output (got {frontend_dist!r})"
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

    ensure_no_blocked_dependencies(TAURI_CARGO)
    ensure_no_blocked_dependencies(CLOUD_CARGO)
    ensure_tauri_reuses_canonical_frontend(TAURI_CONF)

    print(
        "[no-egui-runtime] OK canonical cloud/desktop runtime path is egui-free and desktop reuses hycad-web-ui"
    )


if __name__ == "__main__":
    main()
