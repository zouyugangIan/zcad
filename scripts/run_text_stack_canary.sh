#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"

echo "[text-stack-canary] checking core with rayon feature"
cargo check --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --features rayon

echo "[text-stack-canary] running key text renderer tests"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --lib text_renderer_gpu::tests:: --quiet

echo "[text-stack-canary] running SHX fallback tests"
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --lib shx_fallback_supports_engineering_symbols --quiet
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --lib shx_fallback_respects_width_factor_and_tracking --quiet

echo "[text-stack-canary] checking wasm app integration"
cargo check --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-app-cloud

echo "[text-stack-canary] smoke benchmark for prep path"
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --features rayon --bin text_prep_bench -- --texts 2000 --iterations 2

echo "[text-stack-canary] glyph miss smoke probe"
mkdir -p "$ROOT_DIR/artifacts/text-regression"
cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p hycad-core --bin glyph_miss_probe -- "$ROOT_DIR/docs/glyph_samples_2026.json" --output "$ROOT_DIR/artifacts/text-regression/glyph-miss-canary.json"
python3 "$ROOT_DIR/scripts/check_glyph_miss_budget.py" "$ROOT_DIR/artifacts/text-regression/glyph-miss-canary.json" 0.00

echo "[text-stack-canary] done"
