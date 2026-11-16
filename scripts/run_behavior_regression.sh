#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

# The font/geometry dependencies use SIMD intrinsics unavailable in Cranelift.
# Keep the project default intact and select LLVM only for this native suite.
export CARGO_PROFILE_DEV_CODEGEN_BACKEND="${CARGO_PROFILE_DEV_CODEGEN_BACKEND:-llvm}"
export CARGO_PROFILE_TEST_CODEGEN_BACKEND="${CARGO_PROFILE_TEST_CODEGEN_BACKEND:-llvm}"

echo "[behavior-regression] shared document and command runtime"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-runtime --test editing --quiet

echo "[behavior-regression] wasm export contract"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-app-cloud --test wasm_api_contract --quiet

echo "[behavior-regression] frontend module smoke"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-app-cloud --test frontend_module_smoke --quiet

echo "[behavior-regression] completed"
