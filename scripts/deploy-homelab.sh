#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${1:-${HYCAD_SSH_TARGET:-192.168.1.10}}"
SSH_PORT="${HYCAD_SSH_PORT:-22}"
ENABLE_COLLABORATION="${HYCAD_ENABLE_COLLABORATION:-0}"

if [[ $# -ge 2 ]]; then
    archive="$2"
else
    archive=""
    if [[ -d "$ROOT_DIR/artifacts/release" ]]; then
        archive="$(find "$ROOT_DIR/artifacts/release" -maxdepth 1 -type f \( -name 'hycad-*-linux-x86_64-musl.tar.gz' -o -name 'hycad-*-linux-x86_64-gnu.tar.gz' -o -name 'hycad-*-linux-x86_64.tar.gz' \) -printf '%T@ %p\n' \
            | sort -nr \
            | sed -n '1s/^[^ ]* //p')"
    fi
fi

if [[ -z "${archive:-}" || ! -f "$archive" ]]; then
    echo "error: no release archive found; run ./scripts/package-homelab.sh first" >&2
    exit 1
fi
if [[ ! -f "$archive.sha256" ]]; then
    echo "error: checksum file is missing: $archive.sha256" >&2
    exit 1
fi

archive="$(readlink -f "$archive")"
checksum="$archive.sha256"
archive_name="$(basename "$archive")"
checksum_name="$(basename "$checksum")"
installer="$ROOT_DIR/deploy/homelab/install-release.sh"
remote_dir="/tmp/hycad-deploy-$$"

ssh_options=(
    -F /dev/null
    -p "$SSH_PORT"
    -o BatchMode=yes
    -o ConnectTimeout=10
    -o ServerAliveInterval=15
    -o ServerAliveCountMax=3
    -o StrictHostKeyChecking=accept-new
)
scp_options=(
    -F /dev/null
    -P "$SSH_PORT"
    -o BatchMode=yes
    -o ConnectTimeout=10
    -o StrictHostKeyChecking=accept-new
)

echo "==> Checking SSH access to $TARGET:$SSH_PORT"
ssh "${ssh_options[@]}" "$TARGET" "mkdir -p '$remote_dir'"

echo "==> Uploading $archive_name"
scp "${scp_options[@]}" "$archive" "$checksum" "$installer" "$TARGET:$remote_dir/"

install_args=""
if [[ "$ENABLE_COLLABORATION" == "1" ]]; then
    install_args="--enable-collaboration"
fi

echo "==> Installing release with systemd"
ssh "${ssh_options[@]}" "$TARGET" \
    "if [ \"\$(id -u)\" -eq 0 ]; then privilege=''; else privilege='sudo -n'; fi; \$privilege bash '$remote_dir/install-release.sh' '$remote_dir/$archive_name' $install_args"

echo "==> Deployment completed"
echo "Web URL: http://$(printf '%s' "$TARGET" | sed 's/^[^@]*@//'):3100/"
