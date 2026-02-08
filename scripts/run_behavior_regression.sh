#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

echo "[behavior-regression] controller interaction scripts"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-controller --test interaction_behavior_regression --quiet

echo "[behavior-regression] wasm export contract"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-app-cloud --test wasm_api_contract --quiet

echo "[behavior-regression] frontend module smoke"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-app-cloud --test frontend_module_smoke --quiet

echo "[behavior-regression] completed"
