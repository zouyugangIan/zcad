#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

TARGET="${HYCAD_TARGET:-x86_64-unknown-linux-musl}"
TARGET_CPU="${HYCAD_TARGET_CPU:-x86-64}"
OUTPUT_DIR="${HYCAD_RELEASE_DIR:-$ROOT_DIR/artifacts/release}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT_DIR/target-linux}"

require_command() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "error: required command not found: $1" >&2
        exit 1
    fi
}

for command in git cargo rustc rustup bun wasm-pack tar sha256sum; do
    require_command "$command"
done

case "$TARGET" in
    x86_64-unknown-linux-musl)
        require_command musl-gcc
        require_command ar
        platform="linux-x86_64-musl"
        native_linker="$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
        linker_label="rust-lld (Rust toolchain)"
        if [[ ! -x "$native_linker" ]]; then
            echo "error: Rust LLD linker not found: $native_linker" >&2
            exit 1
        fi
        export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="$native_linker"
        export CC_x86_64_unknown_linux_musl=musl-gcc
        export AR_x86_64_unknown_linux_musl=ar
        native_link_args="-C target-feature=+crt-static"
        ;;
    x86_64-unknown-linux-gnu)
        require_command clang
        require_command ld.lld
        platform="linux-x86_64-gnu"
        native_linker="clang"
        linker_label="clang + ld.lld"
        export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$native_linker"
        native_link_args="-C link-arg=-fuse-ld=lld"
        ;;
    *)
        echo "error: supported HYCAD_TARGET values are x86_64-unknown-linux-musl and x86_64-unknown-linux-gnu" >&2
        exit 1
        ;;
esac

if ! rustup target list --installed | grep -Fxq "$TARGET"; then
    echo "error: Rust target is not installed: $TARGET" >&2
    echo "       run: rustup target add $TARGET" >&2
    exit 1
fi

if [[ "$(wasm-pack --version)" != "wasm-pack 0.15.0" ]]; then
    echo "error: wasm-pack 0.15.0 is required by the frontend build" >&2
    exit 1
fi

revision="$(git rev-parse HEAD)"
short_revision="$(git rev-parse --short=12 HEAD)"
version="${HYCAD_VERSION:-$(git describe --tags --always)}"
dirty="false"
if [[ -n "$(git status --porcelain --untracked-files=normal)" ]]; then
    dirty="true"
    version="${version}-dirty-$(date -u +%Y%m%d%H%M%S)"
fi
version="$(printf '%s' "$version" | tr -c 'A-Za-z0-9._+-' '-')"
release_name="hycad-${version}-${platform}"
stage_dir="$OUTPUT_DIR/.stage-$release_name"
release_dir="$stage_dir/$release_name"
archive="$OUTPUT_DIR/$release_name.tar.gz"

rm -rf "$stage_dir"
mkdir -p "$release_dir/bin" "$release_dir/web" "$release_dir/systemd" "$release_dir/config"

export CARGO_TARGET_DIR="$TARGET_DIR"
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_CODEGEN_BACKEND=llvm
export CARGO_PROFILE_RELEASE_OPT_LEVEL=3
export CARGO_PROFILE_RELEASE_LTO=fat
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_PANIC=abort
export CARGO_PROFILE_RELEASE_STRIP=symbols

echo "==> Installing locked frontend dependencies"
bun ci --cwd apps/hycad-web-ui

echo "==> Building WebAssembly and frontend with LLVM"
bun run --cwd apps/hycad-web-ui build

echo "==> Building native servers with LLVM fat LTO and LLD"
native_rustflags="$native_link_args -C target-cpu=$TARGET_CPU"
if [[ -n "${RUSTFLAGS:-}" ]]; then
    native_rustflags="$RUSTFLAGS $native_rustflags"
fi
RUSTFLAGS="$native_rustflags" cargo build --locked --release --target "$TARGET" \
    -p dev-server -p hycad-collaboration-server

install -m 0755 "$TARGET_DIR/$TARGET/release/dev-server" \
    "$release_dir/bin/hycad-web-server"
install -m 0755 "$TARGET_DIR/$TARGET/release/hycad-collaboration-server" \
    "$release_dir/bin/hycad-collaboration-server"
cp -a apps/hycad-web-ui/out/. "$release_dir/web/"
install -m 0644 deploy/homelab/systemd/*.service "$release_dir/systemd/"
install -m 0644 deploy/homelab/config/*.example "$release_dir/config/"
install -m 0644 deploy/homelab/README.md "$release_dir/HOMELAB.md"
install -m 0755 deploy/homelab/install-release.sh "$release_dir/install-release.sh"

build_time="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
rustc_version="$(rustc -V | tr '"' "'")"
llvm_version="$(rustc -Vv | sed -n 's/^LLVM version: //p' | tr '"' "'")"
cat >"$release_dir/RELEASE.json" <<EOF
{
  "name": "hycad",
  "version": "$version",
  "git_revision": "$revision",
  "git_dirty": $dirty,
  "built_at_utc": "$build_time",
  "target": "$TARGET",
  "target_cpu": "$TARGET_CPU",
  "rustc": "$rustc_version",
  "llvm": "$llvm_version",
  "linker": "$linker_label",
  "profile": "release: opt-level=3, fat-lto, codegen-units=1, panic=abort, stripped"
}
EOF
printf '%s\n' "$version" >"$release_dir/VERSION"

(
    cd "$release_dir"
    find . -type f ! -name SHA256SUMS -print0 \
        | sort -z \
        | xargs -0 sha256sum >SHA256SUMS
)

mkdir -p "$OUTPUT_DIR"
rm -f "$archive" "$archive.sha256"
source_date_epoch="$(git show -s --format=%ct HEAD)"
tar --sort=name --mtime="@$source_date_epoch" --owner=0 --group=0 --numeric-owner \
    -czf "$archive" -C "$stage_dir" "$release_name"
(
    cd "$OUTPUT_DIR"
    sha256sum "$(basename "$archive")" >"$(basename "$archive").sha256"
)
rm -rf "$stage_dir"

echo
echo "Release package: $archive"
echo "Checksum:        $archive.sha256"
du -h "$archive"
sha256sum "$archive"
