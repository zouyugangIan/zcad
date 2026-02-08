#!/usr/bin/env python3
import json
import math
import sys


def load(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def get_metric(report, key):
    summary = report.get("summary", {})
    return summary.get(key)


def format_pct(value):
    return f"{value * 100:.2f}%"


def main():
    if len(sys.argv) < 3:
        print(
            "Usage: scripts/check_crdt_perf_budget.py <baseline.json> <candidate.json> [max_regression_percent]",
            file=sys.stderr,
        )
        return 2

    baseline = load(sys.argv[1])
    candidate = load(sys.argv[2])
    budget = float(sys.argv[3]) / 100.0 if len(sys.argv) > 3 else 0.10

    metrics = [
        "rkyv_serialize_avg_ns",
        "rkyv_deserialize_avg_ns",
        "crdt_add_avg_ns",
        "crdt_modify_avg_ns",
        "crdt_batch_1000_avg_us",
    ]

    failures = []
    for metric in metrics:
        base = get_metric(baseline, metric)
        cur = get_metric(candidate, metric)
        if base is None or cur is None:
            continue
        try:
            base = float(base)
            cur = float(cur)
        except (TypeError, ValueError):
            continue
        if not (math.isfinite(base) and math.isfinite(cur)):
            continue
        if base <= 0:
            continue

        delta = (cur - base) / base
        print(f"[crdt-perf] {metric}: base={base:.3f}, cur={cur:.3f}, delta={format_pct(delta)}")
        if delta > budget:
            failures.append((metric, delta))

    # Sanity regression gate: rkyv should stay faster than json in both dimensions.
    base_ser = get_metric(baseline, "serialize_speedup_x")
    cur_ser = get_metric(candidate, "serialize_speedup_x")
    base_de = get_metric(baseline, "deserialize_speedup_x")
    cur_de = get_metric(candidate, "deserialize_speedup_x")

    for key, base, cur in (
        ("serialize_speedup_x", base_ser, cur_ser),
        ("deserialize_speedup_x", base_de, cur_de),
    ):
        if base is None or cur is None:
            continue
        try:
            base = float(base)
            cur = float(cur)
        except (TypeError, ValueError):
            continue
        if not (math.isfinite(base) and math.isfinite(cur)):
            continue

        print(f"[crdt-perf] {key}: base={base:.3f}x, cur={cur:.3f}x")
        if cur < 1.0:
            failures.append((key, -1.0))

    if failures:
        print("[crdt-perf] regression budget exceeded:", file=sys.stderr)
        for metric, delta in failures:
            if delta == -1.0:
                print(f"  - {metric}: dropped below 1.0x", file=sys.stderr)
            else:
                print(f"  - {metric}: {format_pct(delta)}", file=sys.stderr)
        return 1

    print("[crdt-perf] all metrics within budget")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
