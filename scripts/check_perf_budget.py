#!/usr/bin/env python3
import json
import math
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
    }
    return mapping.get(key)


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
        "peak_rss_mb",
    ]

    failures = []
    for metric in metrics:
        base = get_metric(baseline, metric)
        cur = get_metric(candidate, metric)
        if base is None or cur is None:
            continue
        if not (math.isfinite(base) and math.isfinite(cur)):
            continue
        if base <= 0:
            continue

        if metric.endswith("_ms") and base < MIN_BASE_FOR_RELATIVE_MS:
            abs_delta = cur - base
            print(
                f"[perf] {metric}: base={base:.3f}, cur={cur:.3f}, abs_delta={abs_delta:.3f}ms (tiny-base mode)"
            )
            if abs_delta > MAX_ABS_REGRESSION_FOR_TINY_MS:
                failures.append((metric, abs_delta))
            continue

        delta = (cur - base) / base
        print(f"[perf] {metric}: base={base:.3f}, cur={cur:.3f}, delta={format_pct(delta)}")
        if delta > budget:
            failures.append((metric, delta))

    if failures:
        print("[perf] regression budget exceeded:", file=sys.stderr)
        for metric, delta in failures:
            if metric.endswith("_ms") and isinstance(delta, float) and delta > 0 and delta < 1:
                print(f"  - {metric}: +{delta:.3f}ms", file=sys.stderr)
            else:
                print(f"  - {metric}: {format_pct(delta)}", file=sys.stderr)
        return 1

    print("[perf] all metrics within budget")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
