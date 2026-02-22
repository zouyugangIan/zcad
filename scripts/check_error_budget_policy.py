#!/usr/bin/env python3
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
POLICY_FILE = ROOT / "docs/release/error_budget_policy_2026.md"
TELEMETRY_FILE = ROOT / "docs/telemetry/render_selection_events_2026.md"


def fail(message: str) -> None:
    print(f"[error-budget-gate] {message}")
    sys.exit(1)


def require_tokens(path: Path, tokens: list[str]) -> None:
    if not path.exists():
        fail(f"missing required file: {path}")
    text = path.read_text(encoding="utf-8")
    missing = [token for token in tokens if token not in text]
    if missing:
        fail(f"{path} missing required markers: {missing}")


def main() -> None:
    require_tokens(
        POLICY_FILE,
        [
            "Error Budget",
            "Canary",
            "Rollback",
            "Freeze",
            "black_frame_rate",
            "command_failure_rate",
            "50,000",
        ],
    )

    require_tokens(
        TELEMETRY_FILE,
        [
            "render.blank_frame_suspect",
            "render.cache_stale_mismatch",
            "selection.no_hit",
            "runtime.export_degraded",
            "runtime.backend_fallback",
            "release.canary_blocked",
        ],
    )

    print("[error-budget-gate] OK policy and telemetry contracts are present")


if __name__ == "__main__":
    main()
