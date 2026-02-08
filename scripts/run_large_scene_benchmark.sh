#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
ARTIFACT_DIR="$ROOT_DIR/artifacts/perf-large-scenes"
mkdir -p "$ARTIFACT_DIR"

if [[ -n "${HYCAD_PERF_SCENE_COUNTS:-}" ]]; then
  # shellcheck disable=SC2206
  COUNTS=(${HYCAD_PERF_SCENE_COUNTS})
else
  COUNTS=(100000 500000 1000000)
fi
ITERATIONS="${1:-5}"

if ! [[ "$ITERATIONS" =~ ^[0-9]+$ ]] || [[ "$ITERATIONS" -lt 1 ]]; then
  echo "[perf-large] iterations must be a positive integer" >&2
  exit 1
fi

TIMESTAMP="$(date +%Y%m%d-%H%M%S)"

for COUNT in "${COUNTS[@]}"; do
  DXF_PATH="$ARTIFACT_DIR/synthetic-${COUNT}.dxf"
  REPORT_PATH="$ARTIFACT_DIR/report-${COUNT}-${TIMESTAMP}.json"

  echo "[perf-large] generating synthetic DXF (${COUNT})"
  python3 "$ROOT_DIR/scripts/generate_synthetic_dxf.py" "$COUNT" "$DXF_PATH"

  echo "[perf-large] running baseline for ${COUNT} entities"
  bash "$ROOT_DIR/scripts/run_perf_baseline.sh" "$DXF_PATH" "$ITERATIONS" "$REPORT_PATH"
done

echo "[perf-large] completed, reports in $ARTIFACT_DIR"
