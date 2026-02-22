#!/usr/bin/env python3
import json
import math
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"[render-perf] {message}")
    sys.exit(1)


def load_json(path: Path) -> dict:
    if not path.exists():
        fail(f"missing report: {path}")
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        fail(f"invalid json in {path}: {exc}")


def p95_from_samples(payload: dict) -> float:
    samples = payload.get("samples")
    if not isinstance(samples, list) or not samples:
        fail("report must contain non-empty samples[]")

    totals: list[float] = []
    for index, sample in enumerate(samples):
        if not isinstance(sample, dict):
            fail(f"samples[{index}] must be an object")
        total = sample.get("total_ms")
        if not isinstance(total, (int, float)):
            fail(f"samples[{index}].total_ms must be numeric")
        totals.append(float(total))

    totals.sort()
    rank = max(0, math.ceil(0.95 * len(totals)) - 1)
    return totals[rank]


def main() -> None:
    if len(sys.argv) not in (3, 4):
        fail("usage: check_render_perf_regression.py <baseline.json> <candidate.json> [max_regression_pct]")

    baseline_path = Path(sys.argv[1])
    candidate_path = Path(sys.argv[2])
    max_regression_pct = float(sys.argv[3]) if len(sys.argv) == 4 else 8.0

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
