#!/usr/bin/env python3
from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from typing import NoReturn, cast


def fail(message: str) -> NoReturn:
    print(f"[render-perf] {message}")
    sys.exit(1)


def load_json(path: Path) -> dict[str, object]:
    if not path.exists():
        fail(f"missing report: {path}")
    try:
        payload = cast(object, json.loads(path.read_text(encoding="utf-8")))
    except json.JSONDecodeError as exc:
        fail(f"invalid json in {path}: {exc}")

    if not isinstance(payload, dict):
        fail(f"report payload must be a JSON object: {path}")

    payload_map = cast(dict[object, object], payload)
    typed_payload: dict[str, object] = {}
    for raw_key, raw_value in payload_map.items():
        if not isinstance(raw_key, str):
            fail(f"report payload keys must be strings: {path}")
        typed_payload[raw_key] = raw_value

    return typed_payload


def p95_from_samples(payload: dict[str, object]) -> float:
    samples = payload.get("samples")
    if not isinstance(samples, list):
        fail("report must contain non-empty samples[]")
    samples_list = cast(list[object], samples)
    if len(samples_list) == 0:
        fail("report must contain non-empty samples[]")

    totals: list[float] = []
    for index, sample in enumerate(samples_list):
        if not isinstance(sample, dict):
            fail(f"samples[{index}] must be an object")
        sample_map = cast(dict[object, object], sample)
        total = sample_map.get("total_ms")
        if isinstance(total, bool) or not isinstance(total, (int, float)):
            fail(f"samples[{index}].total_ms must be numeric")
        totals.append(float(total))

    totals.sort()
    rank = max(0, math.ceil(0.95 * len(totals)) - 1)
    return totals[rank]


def main() -> None:
    if len(sys.argv) not in (3, 4):
        fail(
            "usage: check_render_perf_regression.py "
            + "<baseline.json> <candidate.json> [max_regression_pct]"
        )

    baseline_path = Path(sys.argv[1])
    candidate_path = Path(sys.argv[2])
    if len(sys.argv) == 4:
        try:
            max_regression_pct = float(sys.argv[3])
        except ValueError:
            fail("max_regression_pct must be numeric")
    else:
        max_regression_pct = 8.0

    baseline = load_json(baseline_path)
    candidate = load_json(candidate_path)

    baseline_p95 = p95_from_samples(baseline)
    candidate_p95 = p95_from_samples(candidate)
    if baseline_p95 <= 0:
        fail("baseline p95 must be > 0")

    regression_pct = ((candidate_p95 - baseline_p95) / baseline_p95) * 100.0
    print(
        "[render-perf] baseline_p95={:.3f}ms candidate_p95={:.3f}ms regression={:.3f}% limit={:.3f}%".format(
            baseline_p95,
            candidate_p95,
            regression_pct,
            max_regression_pct,
        )
    )

    if regression_pct > max_regression_pct:
        fail("p95 regression exceeds budget")

    print("[render-perf] regression budget check passed")


if __name__ == "__main__":
    main()
