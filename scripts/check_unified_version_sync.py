#!/usr/bin/env python3
from __future__ import annotations

import json
import sys
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover
    tomllib = None


ROOT = Path(__file__).resolve().parents[1]


def fail(message: str) -> None:
    print(f"[version-sync] {message}")
    sys.exit(1)


def read_json_version(path: Path) -> str:
    payload = json.loads(path.read_text(encoding="utf-8"))
    version = payload.get("version")
    if not isinstance(version, str) or not version.strip():
        fail(f"missing version in {path}")
    return version.strip()


def read_cargo_package_version(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    if tomllib is not None:
        parsed = tomllib.loads(text)
        package = parsed.get("package", {})
        version = package.get("version")
        if isinstance(version, str) and version.strip():
            return version.strip()
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("version") and "=" in stripped:
            value = stripped.split("=", 1)[1].strip().strip('"')
            if value:
                return value
    fail(f"missing package.version in {path}")
    raise AssertionError("unreachable")


def main() -> None:
    web_pkg = ROOT / "apps/hycad-web-ui/package.json"
    desktop_pkg = ROOT / "apps/hycad-desktop-tauri/package.json"
    tauri_conf = ROOT / "apps/hycad-desktop-tauri/src-tauri/tauri.conf.json"
    tauri_cargo = ROOT / "apps/hycad-desktop-tauri/src-tauri/Cargo.toml"

    versions = {
        str(web_pkg): read_json_version(web_pkg),
        str(desktop_pkg): read_json_version(desktop_pkg),
        str(tauri_conf): read_json_version(tauri_conf),
        str(tauri_cargo): read_cargo_package_version(tauri_cargo),
    }

    unique_versions = sorted(set(versions.values()))
    if len(unique_versions) != 1:
        detail = ", ".join(f"{path}={version}" for path, version in versions.items())
        fail(f"version mismatch detected: {detail}")

    print(f"[version-sync] OK unified version: {unique_versions[0]}")


if __name__ == "__main__":
    main()
