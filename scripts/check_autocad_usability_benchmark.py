#!/usr/bin/env python3
import json
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"[usability-benchmark] {message}")
    sys.exit(1)


def as_number(container: dict, key: str) -> float:
    value = container.get(key)
    if not isinstance(value, (int, float)):
        fail(f"missing numeric field: {key}")
    return float(value)


def main() -> None:
    if len(sys.argv) != 2:
        fail("usage: check_autocad_usability_benchmark.py <benchmark.json>")

    path = Path(sys.argv[1])
    if not path.exists():
        fail(f"missing benchmark file: {path}")

    payload = json.loads(path.read_text(encoding="utf-8"))
    if payload.get("schema_version") != "usability.selection.v1":
        fail("schema_version must be usability.selection.v1")

    metrics = payload.get("metrics")
    thresholds = payload.get("thresholds")
    if not isinstance(metrics, dict) or not isinstance(thresholds, dict):
        fail("metrics and thresholds must be objects")

    dense_pick_success_rate = as_number(metrics, "dense_pick_success_rate")
    cycling_success_rate = as_number(metrics, "cycling_success_rate")
    median_pick_latency_ms = as_number(metrics, "median_pick_latency_ms")
    p95_pick_latency_ms = as_number(metrics, "p95_pick_latency_ms")
    average_steps_to_target = as_number(metrics, "average_steps_to_target")

    dense_pick_success_rate_min = as_number(thresholds, "dense_pick_success_rate_min")
    cycling_success_rate_min = as_number(thresholds, "cycling_success_rate_min")
    median_pick_latency_ms_max = as_number(thresholds, "median_pick_latency_ms_max")
    p95_pick_latency_ms_max = as_number(thresholds, "p95_pick_latency_ms_max")
    average_steps_to_target_max = as_number(thresholds, "average_steps_to_target_max")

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
