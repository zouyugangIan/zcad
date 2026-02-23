#!/usr/bin/env python3
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import NoReturn, cast


def fail(message: str) -> NoReturn:
    print(f"[parity-gate] {message}")
    sys.exit(1)


def read_json_object(path: Path) -> dict[str, object]:
    try:
        payload = cast(object, json.loads(path.read_text(encoding="utf-8")))
    except json.JSONDecodeError as error:
        fail(f"invalid json: {error}")

    if not isinstance(payload, dict):
        fail("report payload must be a JSON object")

    payload_map = cast(dict[object, object], payload)
    typed_payload: dict[str, object] = {}
    for raw_key, raw_value in payload_map.items():
        if not isinstance(raw_key, str):
            fail("report payload keys must be strings")
        typed_payload[raw_key] = raw_value

    return typed_payload


def to_float(value: object, field: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        fail(f"{field} must be numeric")
    return float(value)


def main() -> None:
    if len(sys.argv) not in {2, 3}:
        fail("usage: check_web_desktop_parity_report.py <report-json> [threshold]")

    report_path = Path(sys.argv[1])
    if not report_path.exists():
        fail(f"missing report: {report_path}")

    threshold = float(sys.argv[2]) if len(sys.argv) == 3 else 0.9999
    payload = read_json_object(report_path)

    parity_ratio = to_float(payload.get("parity_ratio"), "parity_ratio")
    runtime_surface_complete = payload.get("runtime_surface_complete")
    if runtime_surface_complete is not True:
        fail("runtime surface parity is incomplete")

    scenarios = payload.get("scenarios")
    if not isinstance(scenarios, list):
        fail("scenarios must be a non-empty array")
    scenarios_list = cast(list[object], scenarios)
    if len(scenarios_list) == 0:
        fail("scenarios must be a non-empty array")

    failed: list[str] = []
    for scenario in scenarios_list:
        if not isinstance(scenario, dict):
            fail("scenario entries must be objects")
        scenario_obj = cast(dict[object, object], scenario)
        parity_value = scenario_obj.get("parity")
        if parity_value is not True:
            scenario_id = scenario_obj.get("id", "<unknown>")
            failed.append(str(scenario_id))

    if failed:
        fail(f"scenario parity failures: {failed}")

    if parity_ratio < threshold:
        fail(f"parity_ratio below threshold ({parity_ratio:.5f} < {threshold:.5f})")

    print(
        f"[parity-gate] OK ratio={parity_ratio:.5f} "
        + f"threshold={threshold:.5f} scenarios={len(scenarios_list)}"
    )


if __name__ == "__main__":
    main()
