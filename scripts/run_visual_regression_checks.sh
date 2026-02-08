#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

echo "[visual-regression] validating golden snapshot manifest"
python3 "$ROOT_DIR/scripts/check_visual_golden_manifest.py" "$ROOT_DIR/docs/visual_golden_manifest_2026.json"

echo "[visual-regression] completed"
