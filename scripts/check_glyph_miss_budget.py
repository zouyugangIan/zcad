#!/usr/bin/env python3
import json
import math
import sys


def load(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def main():
    if len(sys.argv) < 2:
        print(
            "Usage: scripts/check_glyph_miss_budget.py <glyph-miss-report.json> [max_miss_rate]",
            file=sys.stderr,
        )
        return 2

    report = load(sys.argv[1])
    budget = float(sys.argv[2]) if len(sys.argv) > 2 else 0.0

    miss_count = report.get("glyph_miss_count", 0)
    miss_rate = report.get("glyph_miss_rate", 0.0)
    resolve_miss_count = report.get("glyph_resolve_miss_count", 0)
    resolve_miss_rate = report.get("glyph_resolve_miss_rate", miss_rate)

    if not math.isfinite(miss_rate):
        print("[glyph-miss] invalid miss rate", file=sys.stderr)
        return 2
    if not math.isfinite(resolve_miss_rate):
        print("[glyph-miss] invalid resolve miss rate", file=sys.stderr)
        return 2

    print(
        "[glyph-miss] "
        f"samples={report.get('sample_count', 0)}, "
        f"miss_count={miss_count}, miss_rate={miss_rate:.6f}, "
        f"resolve_miss_count={resolve_miss_count}, resolve_miss_rate={resolve_miss_rate:.6f}, "
        f"budget={budget:.6f}"
    )

    if miss_rate > budget or resolve_miss_rate > budget:
        print("[glyph-miss] miss rate exceeded budget", file=sys.stderr)
        samples = report.get("glyph_miss_samples", [])
        if samples:
            print("[glyph-miss] sample misses:", file=sys.stderr)
            for sample in samples[:10]:
                char = sample.get("character", "")
                codepoint = sample.get("codepoint", "")
                family = sample.get("font_family", "")
                fallback = ",".join(sample.get("fallback_chain", []))
                print(
                    f"  - {codepoint} '{char}' font={family} fallback=[{fallback}]",
                    file=sys.stderr,
                )

        suspects = report.get("suspect_inputs", [])
        if suspects:
            print("[glyph-miss] suspect sample inputs:", file=sys.stderr)
            for sample in suspects[:10]:
                print(
                    f"  - label={sample.get('label')} scene={sample.get('scene')} text={sample.get('text')}",
                    file=sys.stderr,
                )
        return 1

    print("[glyph-miss] report is within budget")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
