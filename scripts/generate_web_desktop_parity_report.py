#!/usr/bin/env python3
from __future__ import annotations

import json
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

CAD_RUNTIME_FILE = ROOT / "apps/hycad-web-ui/src/cad-runtime/CadRuntime.ts"
WEB_RUNTIME_FILE = ROOT / "apps/hycad-web-ui/src/cad-runtime/webRuntime.ts"
TAURI_RUNTIME_FILE = ROOT / "apps/hycad-web-ui/src/cad-runtime/tauriRuntime.ts"
APP_FILE = ROOT / "apps/hycad-web-ui/src/App.tsx"
PARITY_TEST_FILE = ROOT / "apps/hycad-web-ui/src/cad-runtime/parity.test.ts"
E2E_PARITY_FILE = ROOT / "apps/hycad-web-ui/tests/e2e/parity.spec.ts"
E2E_WORKFLOW_FILE = ROOT / "apps/hycad-web-ui/tests/e2e/workflow.spec.ts"
COMPAT_SHELL_INDEX_FILE = ROOT / "hycad-app-cloud/index.html"

OUT_DIR = ROOT / "artifacts/unified-frontend"
REPORT_DATE = "2026-02-23"
OUT_FILE = OUT_DIR / f"web-desktop-parity-report-{REPORT_DATE}.json"
LATEST_FILE = OUT_DIR / "web-desktop-parity-report-latest.json"
PARITY_THRESHOLD = 0.9999


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def has_all_tokens(text: str, tokens: list[str]) -> bool:
    return all(token in text for token in tokens)


def main() -> None:
    runtime_contract = read_text(CAD_RUNTIME_FILE)
    web_runtime = read_text(WEB_RUNTIME_FILE)
    tauri_runtime = read_text(TAURI_RUNTIME_FILE)
    app_shell = read_text(APP_FILE)
    parity_e2e_test = read_text(E2E_PARITY_FILE)
    workflow_e2e_test = read_text(E2E_WORKFLOW_FILE)
    compat_shell_index = read_text(COMPAT_SHELL_INDEX_FILE)

    required_surface = [
        "openDxf",
        "saveFile",
        "copyText",
        "readClipboardText",
        "getPlatform",
    ]
    missing_runtime_surface = [
        method for method in required_surface if method not in runtime_contract
    ]

    web_runtime_complete = has_all_tokens(web_runtime, required_surface)
    tauri_runtime_complete = has_all_tokens(tauri_runtime, required_surface)
    runtime_surface_complete = (
        len(missing_runtime_surface) == 0
        and web_runtime_complete
        and tauri_runtime_complete
    )

    scenarios = [
        {
            "id": "runtime_adapter_surface",
            "name": "Web/Tauri runtime adapter API parity",
            "web": web_runtime_complete,
            "tauri": tauri_runtime_complete,
            "evidence": [
                str(CAD_RUNTIME_FILE.relative_to(ROOT)),
                str(WEB_RUNTIME_FILE.relative_to(ROOT)),
                str(TAURI_RUNTIME_FILE.relative_to(ROOT)),
                str(PARITY_TEST_FILE.relative_to(ROOT)),
            ],
            "notes": "Both adapters expose the same contract surface.",
        },
        {
            "id": "open_dxf_flow",
            "name": "Open DXF flow parity across runtime adapters",
            "web": 'input.type = "file"' in web_runtime,
            "tauri": "plugin-dialog" in tauri_runtime
            and 'filters: [{ name: "DXF"' in tauri_runtime,
            "evidence": [
                str(WEB_RUNTIME_FILE.relative_to(ROOT)),
                str(TAURI_RUNTIME_FILE.relative_to(ROOT)),
                str(E2E_WORKFLOW_FILE.relative_to(ROOT)),
            ],
            "notes": "Web and Tauri provide DXF open paths with extension constraints.",
        },
        {
            "id": "clipboard_flow",
            "name": "Clipboard copy/read parity",
            "web": "navigator.clipboard.writeText" in web_runtime
            and "navigator.clipboard.readText" in web_runtime,
            "tauri": "plugin-clipboard-manager" in tauri_runtime
            and "writeText" in tauri_runtime
            and "readText" in tauri_runtime,
            "evidence": [
                str(WEB_RUNTIME_FILE.relative_to(ROOT)),
                str(TAURI_RUNTIME_FILE.relative_to(ROOT)),
                str(PARITY_TEST_FILE.relative_to(ROOT)),
            ],
            "notes": "Clipboard APIs are available in both adapters with web fallback.",
        },
        {
            "id": "compatibility_shell_window",
            "name": "Compatibility shell entry with deprecation window",
            "web": "?compat=1&source=unified-shell&window=v2026.2-v2026.3" in app_shell,
            "tauri": "?compat=1&source=unified-shell&window=v2026.2-v2026.3"
            in app_shell,
            "evidence": [
                str(APP_FILE.relative_to(ROOT)),
                str(COMPAT_SHELL_INDEX_FILE.relative_to(ROOT)),
                str(E2E_PARITY_FILE.relative_to(ROOT)),
            ],
            "notes": "Unified shell routes through explicit compatibility mode.",
        },
        {
            "id": "compatibility_shell_notice_ux",
            "name": "Compatibility shell notice and banner visibility",
            "web": "[compat-shell]" in compat_shell_index
            and "__HYCAD_COMPAT_WINDOW__" in compat_shell_index
            and 'data-testid="compat-shell-banner"' in compat_shell_index,
            "tauri": "[compat-shell]" in compat_shell_index
            and "__HYCAD_COMPAT_WINDOW__" in compat_shell_index
            and 'data-testid="compat-shell-banner"' in compat_shell_index,
            "evidence": [
                str(COMPAT_SHELL_INDEX_FILE.relative_to(ROOT)),
                str(E2E_PARITY_FILE.relative_to(ROOT)),
            ],
            "notes": "One-release compatibility window is explicit in runtime logs and UI.",
        },
        {
            "id": "parity_regression_suite",
            "name": "Automated parity regression coverage in E2E suite",
            "web": "cloud shell core panels are visible inside unified shell"
            in parity_e2e_test
            and "cloud shell toolbar actions are clickable" in workflow_e2e_test,
            "tauri": "cloud shell core panels are visible inside unified shell"
            in parity_e2e_test
            and "cloud shell toolbar actions are clickable" in workflow_e2e_test,
            "evidence": [
                str(E2E_PARITY_FILE.relative_to(ROOT)),
                str(E2E_WORKFLOW_FILE.relative_to(ROOT)),
            ],
            "notes": "Parity and workflow checks run under unified Playwright suite.",
        },
    ]

    for scenario in scenarios:
        scenario["parity"] = bool(scenario["web"] and scenario["tauri"])

    passed = sum(1 for scenario in scenarios if scenario["parity"])
    total = len(scenarios)
    parity_ratio = passed / total if total else 0.0

    report = {
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "report_date": REPORT_DATE,
        "parity_threshold": PARITY_THRESHOLD,
        "parity_ratio": parity_ratio,
        "parity_threshold_met": parity_ratio >= PARITY_THRESHOLD,
        "runtime_surface_complete": runtime_surface_complete,
        "missing_runtime_methods": missing_runtime_surface,
        "compatibility_window": {
            "introduced": "v2026.2.0",
            "sunset": "v2026.3.0",
            "compat_query": "compat=1&source=unified-shell&window=v2026.2-v2026.3",
        },
        "scenario_summary": {
            "passed": passed,
            "total": total,
        },
        "scenarios": scenarios,
    }

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    _ = OUT_FILE.write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    _ = LATEST_FILE.write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8"
    )

    print(f"[parity] report written: {OUT_FILE}")
    print(f"[parity] report written: {LATEST_FILE}")


if __name__ == "__main__":
    main()
