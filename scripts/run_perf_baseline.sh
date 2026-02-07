#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "Usage: scripts/run_perf_baseline.sh <input.dxf> [iterations] [output.json]"
  exit 1
fi

INPUT="$1"
ITERATIONS="${2:-5}"
OUTPUT="${3:-}"

CMD=(cargo run -p hycad-parser --bin perf_baseline -- "$INPUT" --iterations "$ITERATIONS")
if [[ -n "$OUTPUT" ]]; then
  CMD+=(--output "$OUTPUT")
fi

echo "[perf] running baseline: ${CMD[*]}"
"${CMD[@]}"
