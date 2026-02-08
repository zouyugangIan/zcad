#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
ARTIFACT_DIR="$ROOT_DIR/artifacts/visual-regression"
MANIFEST_PATH="$ROOT_DIR/docs/visual_golden_manifest_2026.json"
REPORT_PATH="$ARTIFACT_DIR/manifest-report.json"

mkdir -p "$ARTIFACT_DIR"

echo "[visual-regression] validating golden snapshot manifest"
python3 "$ROOT_DIR/scripts/check_visual_golden_manifest.py" "$MANIFEST_PATH"

python3 - "$MANIFEST_PATH" "$REPORT_PATH" <<'PY'
import json
import sys
from datetime import datetime, timezone

manifest_path, report_path = sys.argv[1:3]
with open(manifest_path, "r", encoding="utf-8") as f:
    manifest = json.load(f)

report = {
    "generated_at": datetime.now(timezone.utc).isoformat(),
    "manifest": manifest_path,
    "schema_version": manifest.get("schema_version"),
    "drawings": list((manifest.get("drawings") or {}).keys()),
    "highlight_phases": list((manifest.get("highlight_sequence") or {}).keys()),
    "text_samples": [sample.get("label") for sample in (manifest.get("text_samples") or [])],
    "hatch_samples": [sample.get("label") for sample in (manifest.get("hatch_samples") or [])],
    "status": "ok",
}

with open(report_path, "w", encoding="utf-8") as f:
    json.dump(report, f, ensure_ascii=False, indent=2)

print(f"[visual-regression] report written: {report_path}")
PY

echo "[visual-regression] completed"
