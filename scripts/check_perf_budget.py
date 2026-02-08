#!/usr/bin/env python3
import json
import math
import os
import sys


MIN_BASE_FOR_RELATIVE_MS = 0.05
MAX_ABS_REGRESSION_FOR_TINY_MS = 0.05


def load(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def get_metric(report, key):
    summary = report.get("summary", {})
    # New baseline schema stores memory in "memory".
    # Keep "system" fallback for older reports.
    memory = report.get("memory", report.get("system", {}))
    mapping = {
        "parse_ms": summary.get("parse_avg_ms"),
        "snapshot_encode_ms": summary.get("snapshot_encode_avg_ms"),
        "snapshot_decode_ms": summary.get("snapshot_decode_avg_ms"),
        "first_frame_ms": summary.get("first_frame_prep_avg_ms"),
        "total_ms": summary.get("total_avg_ms"),
        "peak_rss_mb": memory.get("peak_rss_mb"),
        "p95_total_ms": percentile_from_samples(report, "total_ms", 0.95),
        "fps_low_1": fps_percentile_from_samples(report, 0.01),
    }
    return mapping.get(key)


def percentile(values, p):
    if not values:
        return None
    if p <= 0:
        return min(values)
    if p >= 1:
        return max(values)
    sorted_values = sorted(values)
    idx = int((len(sorted_values) - 1) * p)
    return sorted_values[max(0, min(len(sorted_values) - 1, idx))]


def percentile_from_samples(report, sample_key, p):
    samples = report.get("samples", [])
    values = []
    for item in samples:
        value = item.get(sample_key)
        if value is None:
            continue
        try:
            value = float(value)
        except (TypeError, ValueError):
            continue
        if math.isfinite(value):
            values.append(value)
    return percentile(values, p)


def fps_percentile_from_samples(report, p):
    p_ms = percentile_from_samples(report, "total_ms", p)
    if p_ms is None or p_ms <= 0:
        return None
    return 1000.0 / p_ms


def format_pct(delta):
    return f"{delta * 100:.2f}%"


def main():
    if len(sys.argv) < 3:
        print(
            "Usage: scripts/check_perf_budget.py <baseline.json> <candidate.json> [max_regression_percent]",
            file=sys.stderr,
        )
        return 2

    baseline = load(sys.argv[1])
    candidate = load(sys.argv[2])
    budget = float(sys.argv[3]) / 100.0 if len(sys.argv) > 3 else 0.10

    metrics = [
        "parse_ms",
        "snapshot_encode_ms",
        "snapshot_decode_ms",
        "first_frame_ms",
        "total_ms",
        "p95_total_ms",
        "fps_low_1",
        "peak_rss_mb",
    ]

    failures = []
    higher_is_better = {"fps_low_1"}

    for metric in metrics:
        base = get_metric(baseline, metric)
        cur = get_metric(candidate, metric)
        if base is None or cur is None:
            continue
        if not (math.isfinite(base) and math.isfinite(cur)):
            continue
        if base <= 0:
            continue

        if metric in higher_is_better:
            delta = (base - cur) / base
            print(f"[perf] {metric}: base={base:.3f}, cur={cur:.3f}, regression={format_pct(delta)}")
            if delta > budget:
                failures.append((metric, delta, "drop"))
            continue

        if metric.endswith("_ms") and base < MIN_BASE_FOR_RELATIVE_MS:
            abs_delta = cur - base
            print(
                f"[perf] {metric}: base={base:.3f}, cur={cur:.3f}, abs_delta={abs_delta:.3f}ms (tiny-base mode)"
            )
            if abs_delta > MAX_ABS_REGRESSION_FOR_TINY_MS:
                failures.append((metric, abs_delta, "abs"))
            continue

        delta = (cur - base) / base
        print(f"[perf] {metric}: base={base:.3f}, cur={cur:.3f}, delta={format_pct(delta)}")
        if delta > budget:
            failures.append((metric, delta, "ratio"))

    hard_gate_ms = None
    if "HYCAD_PERF_HARD_GATE_MS" in os.environ:
        try:
            hard_gate_ms = float(os.environ["HYCAD_PERF_HARD_GATE_MS"])
        except ValueError:
            hard_gate_ms = None

    if hard_gate_ms is not None:
        candidate_p95 = get_metric(candidate, "p95_total_ms")
        if candidate_p95 is not None and candidate_p95 > hard_gate_ms:
            failures.append(("p95_total_ms", candidate_p95 - hard_gate_ms, "hard_gate"))
            print(
                f"[perf] hard gate failed: p95_total_ms={candidate_p95:.3f}ms > {hard_gate_ms:.3f}ms",
                file=sys.stderr,
            )

    if failures:
        print("[perf] regression budget exceeded:", file=sys.stderr)
        for metric, delta, failure_kind in failures:
            if failure_kind == "hard_gate":
                print(f"  - {metric}: exceeded hard gate by +{delta:.3f}ms", file=sys.stderr)
                continue
            if metric.endswith("_ms") and isinstance(delta, float) and delta > 0 and delta < 1:
                print(f"  - {metric}: +{delta:.3f}ms", file=sys.stderr)
            elif failure_kind == "drop":
                print(f"  - {metric}: dropped by {format_pct(delta)}", file=sys.stderr)
            else:
                print(f"  - {metric}: {format_pct(delta)}", file=sys.stderr)
        return 1

    print("[perf] all metrics within budget")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
