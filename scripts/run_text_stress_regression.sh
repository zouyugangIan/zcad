#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "Usage: scripts/run_text_stress_regression.sh <input.dxf> [iterations] [output.json]" >&2
  exit 1
fi

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
INPUT="$1"
ITERATIONS="${2:-5}"
OUTPUT="${3:-}"

if ! [[ "$ITERATIONS" =~ ^[0-9]+$ ]] || [[ "$ITERATIONS" -lt 1 ]]; then
  echo "[text-regression] iterations must be a positive integer" >&2
  exit 1
fi

if [[ ! -f "$INPUT" ]]; then
  echo "[text-regression] input file not found: $INPUT" >&2
  exit 1
fi

INPUT_ABS="$(realpath "$INPUT")"

TIMESTAMP="$(date +%Y%m%d-%H%M%S)"
ARTIFACT_DIR="$ROOT_DIR/artifacts/text-regression"
mkdir -p "$ARTIFACT_DIR"

PERF_JSON="$ARTIFACT_DIR/perf-${TIMESTAMP}.json"
TEXT_PREP_BENCH_JSON="$ARTIFACT_DIR/text-prep-${TIMESTAMP}.json"
GLYPH_MISS_JSON="$ARTIFACT_DIR/glyph-miss-${TIMESTAMP}.json"
REPORT_JSON="${OUTPUT:-$ARTIFACT_DIR/report-${TIMESTAMP}.json}"

if [[ -n "$OUTPUT" ]]; then
  REPORT_JSON="$(realpath -m "$OUTPUT")"
  mkdir -p "$(dirname "$REPORT_JSON")"
fi

echo "[text-regression] running perf baseline"
bash "$ROOT_DIR/scripts/run_perf_baseline.sh" "$INPUT_ABS" "$ITERATIONS" "$PERF_JSON"

echo "[text-regression] validating text stability invariants"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --lib text_layout_cache::tests::active_layouts_survive_the_cache_limit --quiet
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --lib text_renderer_gpu::tests::priority_class_prefers_dimension_then_selection --quiet
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-parser --lib test_parse_mtext_controls_extracts_overrides --quiet
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-parser --lib test_extract_text_style_prefers_mtext_override --quiet

echo "[text-regression] benchmarking text prepare serial/parallel"
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --features rayon --bin text_prep_bench -- --texts 6000 --iterations "$ITERATIONS" --output "$TEXT_PREP_BENCH_JSON"

echo "[text-regression] probing glyph miss samples"
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --bin glyph_miss_probe -- "$ROOT_DIR/docs/glyph_samples_2026.json" --output "$GLYPH_MISS_JSON"
python3 "$ROOT_DIR/scripts/check_glyph_miss_budget.py" "$GLYPH_MISS_JSON" 0.00

python3 - "$INPUT_ABS" "$PERF_JSON" "$TEXT_PREP_BENCH_JSON" "$GLYPH_MISS_JSON" "$REPORT_JSON" <<'PY'
import json
import os
import sys
from datetime import datetime, timezone

input_path, perf_path, text_prep_bench_path, glyph_miss_path, report_path = sys.argv[1:6]

with open(perf_path, "r", encoding="utf-8") as f:
    perf = json.load(f)

text_prep_bench = None
if os.path.exists(text_prep_bench_path):
    with open(text_prep_bench_path, "r", encoding="utf-8") as f:
        text_prep_bench = json.load(f)

glyph_miss_report = None
if os.path.exists(glyph_miss_path):
    with open(glyph_miss_path, "r", encoding="utf-8") as f:
        glyph_miss_report = json.load(f)

summary = perf.get("summary", {})
memory = perf.get("memory", {})

report = {
    "generated_at": datetime.now(timezone.utc).isoformat(),
    "input": os.path.abspath(input_path),
    "perf_report": os.path.abspath(perf_path),
    "text_prep_bench_report": os.path.abspath(text_prep_bench_path),
    "glyph_miss_report": os.path.abspath(glyph_miss_path),
    "text_regression": {
        "headless_metrics_available": False,
        "blank_frame_count": None,
        "key_text_visibility_ratio": None,
        "atlas_full_events": None,
        "invariant_checks": {
            "active_layout_retention": "pass",
            "priority_class_order": "pass",
            "mtext_control_parser": "pass",
            "style_override_pipeline": "pass",
        },
    },
    "text_prepare_parallel_benchmark": text_prep_bench,
    "glyph_miss_summary": glyph_miss_report,
    "perf_summary": {
        "parse_ms": summary.get("parse_avg_ms"),
        "snapshot_encode_ms": summary.get("snapshot_encode_avg_ms"),
        "snapshot_decode_ms": summary.get("snapshot_decode_avg_ms"),
        "first_frame_ms": summary.get("first_frame_prep_avg_ms"),
        "total_ms": summary.get("total_avg_ms"),
        "peak_rss_mb": memory.get("peak_rss_mb"),
    },
    "notes": [
        "Headless pipeline validates deterministic invariants, baseline timing, and text prepare parallel speedup.",
        "Interactive browser replay is still required for blank-frame and key-text visibility metrics.",
    ],
}

with open(report_path, "w", encoding="utf-8") as f:
    json.dump(report, f, ensure_ascii=False, indent=2)

print(f"[text-regression] report written: {report_path}")
PY
