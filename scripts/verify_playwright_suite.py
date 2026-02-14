#!/usr/bin/env python3
import sys
from pathlib import Path


def fail(message: str) -> None:
    print(f"[playwright-verify] {message}")
    sys.exit(1)


if len(sys.argv) != 3:
    fail("usage: verify_playwright_suite.py <config-path> <test-dir>")

config_path = Path(sys.argv[1])
test_dir = Path(sys.argv[2])

if not config_path.exists():
    fail(f"missing config: {config_path}")
if not test_dir.exists() or not test_dir.is_dir():
    fail(f"missing test dir: {test_dir}")

suite_files = sorted(
    path
    for path in test_dir.rglob("*.spec.*")
    if path.suffix in {".ts", ".js", ".mjs"}
)
if not suite_files:
    fail("no spec files discovered")

for path in suite_files:
    text = path.read_text(encoding="utf-8")
    if "test(" not in text:
        fail(f"missing test() call in {path}")

print(f"[playwright-verify] config ok: {config_path}")
print(f"[playwright-verify] suite files: {len(suite_files)}")
