#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

cargo test -p hycad-commands --no-run

latest_bin=""
for candidate in $(ls -t target-linux/debug/deps/hycad_commands-* 2>/dev/null || true); do
  if [[ -f "$candidate" && -x "$candidate" ]]; then
    latest_bin="$candidate"
    break
  fi
done

if [[ -z "$latest_bin" ]]; then
  echo "ERROR: hycad-commands test binary not found under target-linux/debug/deps" >&2
  exit 1
fi

link_path="target-linux/debug/deps/hycad_commands_latest"
ln -sfn "$(basename "$latest_bin")" "$link_path"
echo "Prepared: $ROOT_DIR/$link_path -> $(basename "$latest_bin")"
