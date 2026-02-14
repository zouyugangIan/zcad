#!/usr/bin/env python3
import json
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"[perf-budget] {message}")
    sys.exit(1)


if len(sys.argv) != 2:
    fail("usage: check_unified_frontend_perf_budget.py <baseline-json>")

path = Path(sys.argv[1])
if not path.exists():
    fail(f"missing baseline file: {path}")

payload = json.loads(path.read_text(encoding="utf-8"))
samples = payload.get("samples")
if not isinstance(samples, list) or len(samples) < 3:
    fail("baseline must include >= 3 samples")

required = {"small", "medium", "large"}
seen = {item.get("name") for item in samples if isinstance(item, dict)}
missing = sorted(required - seen)
if missing:
    fail(f"missing sample tiers: {missing}")

for sample in samples:
    for key in ("open_ms", "first_render_ms", "fps"):
        value = sample.get(key)
        if not isinstance(value, (int, float)):
            fail(f"sample {sample.get('name')} missing numeric {key}")

print("[perf-budget] unified frontend baseline shape is valid")
