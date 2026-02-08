#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

echo "[fault-injection] validating parser for injected surface errors"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core selection_mask_tests::injected_surface_error_parser_covers_supported_values --quiet

echo "[fault-injection] validating recovery path compiles with injected env"
HYCAD_FAULT_INJECT_SURFACE_ERROR=timeout \
HYCAD_FAULT_INJECT_PERIOD=1 \
cargo check --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core

echo "[fault-injection] checks completed"
