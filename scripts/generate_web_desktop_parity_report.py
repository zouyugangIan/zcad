#!/usr/bin/env python3
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNTIME_FILE = ROOT / "apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts"
PAGE_FILE = ROOT / "apps/hycad-web-ui/app/page.tsx"
OUT_FILE = ROOT / "artifacts/unified-frontend/web-desktop-parity-report-2026-02-14.json"

runtime_text = RUNTIME_FILE.read_text(encoding="utf-8")
page_text = PAGE_FILE.read_text(encoding="utf-8")

required_surface = [
    "openDxf",
    "saveFile",
    "copyText",
    "readClipboardText",
    "getPlatform",
]

missing = [name for name in required_surface if name not in runtime_text]
report = {
    "generated_at": "2026-02-14",
    "runtime_surface_complete": len(missing) == 0,
    "missing_methods": missing,
    "ui_markers": {
        "platform": "data-testid=\"platform-value\"" in page_text,
        "parallel_mode": "data-testid=\"parallel-mode\"" in page_text,
        "overlay_mode": "data-testid=\"overlay-mode\"" in page_text,
    },
}

OUT_FILE.parent.mkdir(parents=True, exist_ok=True)
OUT_FILE.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
print(f"[parity] report written: {OUT_FILE}")
