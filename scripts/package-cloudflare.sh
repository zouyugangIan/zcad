#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

for command in bun node cargo rustc wasm-pack git tar sha256sum; do
    command -v "$command" >/dev/null || { echo "error: required command not found: $command" >&2; exit 1; }
done

# Force the production settings even when a development shell overrides Cargo.
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_CODEGEN_BACKEND=llvm
export CARGO_PROFILE_RELEASE_OPT_LEVEL=3
export CARGO_PROFILE_RELEASE_LTO=fat
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_PANIC=abort
export CARGO_PROFILE_RELEASE_STRIP=symbols
# Avoid memory spikes during LLVM compilation on developer machines.
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"

bun ci --cwd apps/hycad-web-ui
bun run --cwd apps/hycad-web-ui typecheck
bun run --cwd apps/hycad-web-ui build
printf '.cloudflare-build.json\n' > apps/hycad-web-ui/out/.assetsignore
node apps/hycad-web-ui/scripts/verify-cloudflare-build.cjs --write

release_dir="$ROOT_DIR/artifacts/release"
mkdir -p "$release_dir"
archive="$release_dir/hycad-cloudflare.tar.gz"
tar -czf "$archive" -C apps/hycad-web-ui/out .
(
    cd "$release_dir"
    sha256sum hycad-cloudflare.tar.gz > hycad-cloudflare.tar.gz.sha256
)
printf '\nCloudflare package: %s\n' "$archive"
