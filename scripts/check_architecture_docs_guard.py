#!/usr/bin/env python3
from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

CORE_PATH_PREFIXES = (
    "apps/hycad-web-ui/src/cad-domain/",
    "apps/hycad-web-ui/src/cad-runtime/",
    "hycad-core/src/renderer.rs",
    "hycad-core/src/buffer_manager.rs",
    "hycad-core/src/render_bundle_cache.rs",
    "hycad-app-cloud/src/cloud_app/",
    "hycad-app-cloud/index.html",
)

DOC_PATH_PREFIXES = (
    "docs/adr/",
    "docs/unified_frontend_architecture_2026.md",
    "docs/release/",
    "docs/telemetry/",
)


def fail(message: str) -> None:
    print(f"[adr-guard] {message}")
    sys.exit(1)


def run_git(args: list[str]) -> str:
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def resolve_changed_files() -> list[str]:
    if os.getenv("ALLOW_CORE_CHANGE_WITHOUT_ADR") == "1":
        print("[adr-guard] bypass enabled by ALLOW_CORE_CHANGE_WITHOUT_ADR=1")
        return []

    base_ref = os.getenv("GITHUB_BASE_REF", "").strip()
    if base_ref:
        subprocess.check_call(
            ["git", "fetch", "origin", base_ref, "--depth=1"],
            cwd=ROOT,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        out = run_git(["diff", "--name-only", f"origin/{base_ref}...HEAD"])
        return [line for line in out.splitlines() if line.strip()]

    # Local fallback: staged diff + working tree diff + untracked files.
    out = run_git(["diff", "--name-only", "--cached"])
    files = [line for line in out.splitlines() if line.strip()]

    out = run_git(["diff", "--name-only"])
    files.extend(line for line in out.splitlines() if line.strip())

    out = run_git(["ls-files", "--others", "--exclude-standard"])
    files.extend(line for line in out.splitlines() if line.strip())

    # stable de-dup order
    seen = set()
    unique: list[str] = []
    for item in files:
        if item in seen:
            continue
        seen.add(item)
        unique.append(item)
    return unique


def has_prefix(path: str, prefixes: tuple[str, ...]) -> bool:
    return any(path.startswith(prefix) for prefix in prefixes)


def main() -> None:
    try:
        changed_files = resolve_changed_files()
    except subprocess.CalledProcessError as exc:
        fail(f"failed to resolve changed files: {exc}")

    if not changed_files:
        print("[adr-guard] no relevant changed files detected")
        return

    core_changed = [
        path for path in changed_files if has_prefix(path, CORE_PATH_PREFIXES)
    ]
    if not core_changed:
        print("[adr-guard] no core-architecture files changed")
        return

    docs_changed = [
        path for path in changed_files if has_prefix(path, DOC_PATH_PREFIXES)
    ]
    if docs_changed:
        print(
            "[adr-guard] OK core changes accompanied by architecture docs: "
            + ", ".join(docs_changed)
        )
        return

    fail(
        "core architecture files changed without ADR/architecture docs update. "
        f"core files: {', '.join(core_changed)}"
    )


if __name__ == "__main__":
    main()
