#!/usr/bin/env python3
from __future__ import annotations

import json
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"[parity-gate] {message}")
    sys.exit(1)


def to_float(value: object, field: str) -> float:
    if not isinstance(value, (int, float)):
        fail(f"{field} must be numeric")
    return float(value)


def main() -> None:
    if len(sys.argv) not in {2, 3}:
        fail("usage: check_web_desktop_parity_report.py <report-json> [threshold]")

    report_path = Path(sys.argv[1])
    if not report_path.exists():
        fail(f"missing report: {report_path}")

    threshold = float(sys.argv[2]) if len(sys.argv) == 3 else 0.9999
    payload = json.loads(report_path.read_text(encoding="utf-8"))

    parity_ratio = to_float(payload.get("parity_ratio"), "parity_ratio")
    runtime_surface_complete = payload.get("runtime_surface_complete")
    if runtime_surface_complete is not True:
        fail("runtime surface parity is incomplete")

    scenarios = payload.get("scenarios")
    if not isinstance(scenarios, list) or len(scenarios) == 0:
        fail("scenarios must be a non-empty array")

    failed = []
    for scenario in scenarios:
        if not isinstance(scenario, dict):
            fail("scenario entries must be objects")
        if scenario.get("parity") is not True:
            failed.append(str(scenario.get("id", "<unknown>")))

    if failed:
        fail(f"scenario parity failures: {failed}")

    if parity_ratio < threshold:
        fail(f"parity_ratio below threshold ({parity_ratio:.5f} < {threshold:.5f})")

    print(
        "[parity-gate] OK "
        f"ratio={parity_ratio:.5f} threshold={threshold:.5f} scenarios={len(scenarios)}"
    )


if __name__ == "__main__":
    main()
