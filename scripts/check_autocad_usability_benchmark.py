#!/usr/bin/env python3
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import NoReturn, cast


def fail(message: str) -> NoReturn:
    print(f"[usability-benchmark] {message}")
    sys.exit(1)


def read_json_object(path: Path) -> dict[str, object]:
    try:
        payload = cast(object, json.loads(path.read_text(encoding="utf-8")))
    except json.JSONDecodeError as error:
        fail(f"invalid json: {error}")

    if not isinstance(payload, dict):
        fail("benchmark payload must be a JSON object")

    payload_map = cast(dict[object, object], payload)
    typed_payload: dict[str, object] = {}
    for raw_key, raw_value in payload_map.items():
        if not isinstance(raw_key, str):
            fail("benchmark payload must use string keys")
        typed_payload[raw_key] = raw_value
    return typed_payload


def as_number(container: dict[str, object], key: str) -> float:
    value = container.get(key)
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        fail(f"missing numeric field: {key}")
    return float(value)


def main() -> None:
    if len(sys.argv) != 2:
        fail("usage: check_autocad_usability_benchmark.py <benchmark.json>")

    path = Path(sys.argv[1])
    if not path.exists():
        fail(f"missing benchmark file: {path}")

    payload = read_json_object(path)
    if payload.get("schema_version") != "usability.selection.v1":
        fail("schema_version must be usability.selection.v1")

    metrics = payload.get("metrics")
    thresholds = payload.get("thresholds")
    if not isinstance(metrics, dict):
        fail("metrics must be an object")
    metrics_map = cast(dict[object, object], metrics)
    metrics_obj: dict[str, object] = {}
    for raw_key, raw_value in metrics_map.items():
        if not isinstance(raw_key, str):
            fail("metrics keys must be strings")
        metrics_obj[raw_key] = raw_value

    if not isinstance(thresholds, dict):
        fail("thresholds must be an object")
    thresholds_map = cast(dict[object, object], thresholds)
    thresholds_obj: dict[str, object] = {}
    for raw_key, raw_value in thresholds_map.items():
        if not isinstance(raw_key, str):
            fail("thresholds keys must be strings")
        thresholds_obj[raw_key] = raw_value

    dense_pick_success_rate = as_number(metrics_obj, "dense_pick_success_rate")
    cycling_success_rate = as_number(metrics_obj, "cycling_success_rate")
    median_pick_latency_ms = as_number(metrics_obj, "median_pick_latency_ms")
    p95_pick_latency_ms = as_number(metrics_obj, "p95_pick_latency_ms")
    average_steps_to_target = as_number(metrics_obj, "average_steps_to_target")

    dense_pick_success_rate_min = as_number(
        thresholds_obj, "dense_pick_success_rate_min"
    )
    cycling_success_rate_min = as_number(thresholds_obj, "cycling_success_rate_min")
    median_pick_latency_ms_max = as_number(thresholds_obj, "median_pick_latency_ms_max")
    p95_pick_latency_ms_max = as_number(thresholds_obj, "p95_pick_latency_ms_max")
    average_steps_to_target_max = as_number(
        thresholds_obj, "average_steps_to_target_max"
    )

    if dense_pick_success_rate < dense_pick_success_rate_min:
        fail("dense_pick_success_rate is below threshold")
    if cycling_success_rate < cycling_success_rate_min:
        fail("cycling_success_rate is below threshold")
    if median_pick_latency_ms > median_pick_latency_ms_max:
        fail("median_pick_latency_ms exceeds threshold")
    if p95_pick_latency_ms > p95_pick_latency_ms_max:
        fail("p95_pick_latency_ms exceeds threshold")
    if average_steps_to_target > average_steps_to_target_max:
        fail("average_steps_to_target exceeds threshold")

    print("[usability-benchmark] benchmark check passed")


if __name__ == "__main__":
    main()
