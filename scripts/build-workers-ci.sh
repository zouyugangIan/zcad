#!/usr/bin/env bash
set -euo pipefail

# Workers Builds supplies Node and Bun. Bootstrap only the Linux WASM toolchain.
cd "$(dirname "${BASH_SOURCE[0]}")/.."
tools="$(mktemp -d)"
trap 'rm -rf "$tools"' EXIT
export PATH="$tools:${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
export RUSTUP_TOOLCHAIN=1.100.1
export CARGO_BUILD_JOBS=2

download() {
    curl --fail --silent --show-error --location --retry 3 --connect-timeout 15 \
        --output "$tools/$1" "$2"
    printf '%s  %s\n' "$3" "$tools/$1" | sha256sum --check
}

if ! command -v rustup >/dev/null; then
    download rustup-init \
        https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-unknown-linux-gnu/rustup-init \
        dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
    chmod +x "$tools/rustup-init"
    "$tools/rustup-init" -y --no-modify-path --default-toolchain none
fi
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --target wasm32-unknown-unknown --no-self-update

# Use verified release binaries instead of compiling the CLIs on every push.
install_wasm_tool() {
    local archive="$1-$2-x86_64-unknown-linux-musl"
    download "$archive.tar.gz" "https://github.com/wasm-bindgen/$1/releases/download/$2/$archive.tar.gz" "$3"
    tar -xzf "$tools/$archive.tar.gz" -C "$tools" --strip-components=1 "$archive/$1"
}
install_wasm_tool wasm-pack v0.15.0 c09f971ecaed9a2efc80fdcea7a00ef6b53c7fadc8c57d1f61b53a6aa66b668a
install_wasm_tool wasm-bindgen 0.2.113 0366bf5936d5e2578b06fc318a5696ddecfb66382e671e51f469b83f3494712f

# Native Binaryen keeps both WASM optimizations within the cold build budget.
download binaryen.tar.gz \
    https://github.com/WebAssembly/binaryen/releases/download/version_132/binaryen-version_132-x86_64-linux.tar.gz \
    195ddc94f9bc89f45abdabb0b9eea86023d727ba90eac8b35b80f2544fc30572
tar -xzf "$tools/binaryen.tar.gz" -C "$tools" --strip-components=2 binaryen-version_132/bin/wasm-opt
export HYCAD_WASM_OPT="$tools/wasm-opt"

./scripts/package-cloudflare.sh
