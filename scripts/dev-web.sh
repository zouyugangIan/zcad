#!/usr/bin/env bash
set -euo pipefail

# Resolve from this script, so an IDE terminal's current directory is irrelevant.
frontend_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../apps/hycad-web-ui" && pwd)"
cd -- "$frontend_root"

if ! command -v bun >/dev/null 2>&1; then
    echo "error: Bun is required to start the Web workspace" >&2
    exit 127
fi

if [[ ! -x node_modules/.bin/vite ]]; then
    bun install --frozen-lockfile
fi

exec bun run dev "$@"
