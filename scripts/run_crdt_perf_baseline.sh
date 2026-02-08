#!/usr/bin/env bash
set -euo pipefail

ITERATIONS="${1:-10}"
OUTPUT_PATH="${2:-artifacts/crdt-perf/crdt-perf-report.json}"

mkdir -p "$(dirname "$OUTPUT_PATH")"

cargo run -p hycad-core --bin crdt_perf_baseline -- --iterations "$ITERATIONS" --output "$OUTPUT_PATH"

echo "[crdt-perf] wrote report to $OUTPUT_PATH"
