#!/usr/bin/env python3
import pathlib
import sys


ALLOW_MARKER = "#[allow(json_in_hot_path)]"
NEEDLE = "serde_json::"
HOT_PATH_ROOTS = [
    pathlib.Path("hycad-core/src"),
    pathlib.Path("hycad-model/src"),
    pathlib.Path("hycad-parser/src"),
]
SKIP_PARTS = {"bin", "tests", "generated"}


def should_skip(path: pathlib.Path) -> bool:
    return any(part in SKIP_PARTS for part in path.parts)


def find_violations() -> list[tuple[pathlib.Path, int, str]]:
    violations: list[tuple[pathlib.Path, int, str]] = []
    for root in HOT_PATH_ROOTS:
        if not root.exists():
            continue
        for file_path in root.rglob("*.rs"):
            if should_skip(file_path):
                continue

            lines = file_path.read_text(encoding="utf-8").splitlines()
            for idx, line in enumerate(lines):
                if NEEDLE not in line:
                    continue
                if "serde_json::Error" in line:
                    continue

                window_start = max(0, idx - 10)
                window = lines[window_start : idx + 1]
                if any(ALLOW_MARKER in candidate for candidate in window):
                    continue

                violations.append((file_path, idx + 1, line.strip()))
    return violations


def main() -> int:
    violations = find_violations()
    if not violations:
        print("[serialization-lint] no unapproved serde_json usage in hot paths")
        return 0

    print("[serialization-lint] serde_json usage found in hot paths without whitelist:", file=sys.stderr)
    for path, line_no, snippet in violations:
        print(f"  - {path}:{line_no}: {snippet}", file=sys.stderr)
    print(
        f"[serialization-lint] add '{ALLOW_MARKER}' above approved cases or migrate to rkyv/protobuf",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
