#!/usr/bin/env python3
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COMPAT_SHELL_INDEX = ROOT / "hycad-app-cloud/index.html"
CANONICAL_SRC = ROOT / "apps/hycad-web-ui/src"

# Baseline captured when ADR-0005 governance guard was introduced.
# This guard prevents *new* compatibility-shell decode duplication.
COMPAT_MAP_DECODE_BASELINE = 60


def fail(message: str) -> None:
    print(f"[dup-guard] {message}")
    sys.exit(1)


def count_pattern(path: Path, pattern: str) -> int:
    text = path.read_text(encoding="utf-8")
    return len(re.findall(pattern, text))


def main() -> None:
    if not COMPAT_SHELL_INDEX.exists():
        fail(f"missing compatibility shell index: {COMPAT_SHELL_INDEX}")
    if not CANONICAL_SRC.exists():
        fail(f"missing canonical source root: {CANONICAL_SRC}")

    compat_map_decode = count_pattern(COMPAT_SHELL_INDEX, r"instanceof\s+Map")
    if compat_map_decode > COMPAT_MAP_DECODE_BASELINE:
        fail(
            "compatibility-shell Map-decode branching increased "
            f"({compat_map_decode} > {COMPAT_MAP_DECODE_BASELINE})"
        )

    canonical_map_decode = 0
    for path in CANONICAL_SRC.rglob("*"):
        if path.suffix not in {".ts", ".tsx", ".js", ".jsx"}:
            continue
        canonical_map_decode += count_pattern(path, r"instanceof\s+Map")

    if canonical_map_decode != 0:
        fail(
            "canonical frontend must keep typed bridge semantics; "
            f"found {canonical_map_decode} `instanceof Map` branches"
        )

    print(
        "[dup-guard] OK "
        f"(compat_map_decode={compat_map_decode}, canonical_map_decode={canonical_map_decode})"
    )


if __name__ == "__main__":
    main()
