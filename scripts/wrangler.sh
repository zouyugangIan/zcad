#!/usr/bin/env bash
set -euo pipefail

root_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
wrangler_cli="$root_dir/apps/hycad-web-ui/node_modules/wrangler/bin/wrangler.js"
if [[ ! -f "$wrangler_cli" ]]; then
    echo "error: install the locked frontend dependencies first: bun ci --cwd apps/hycad-web-ui" >&2
    exit 1
fi

# A Bun installation can put a node shim ahead of Node.js. Miniflare needs
# Node.js's undici request dispatch to reach its local workerd server.
while IFS= read -r node_bin; do
    if "$node_bin" -e '
        const [major, minor] = process.versions.node.split(".").map(Number);
        const supported = !process.versions.bun && (major > 22 || (major === 22 && minor >= 12));
        process.exit(supported ? 0 : 1);
    ' >/dev/null 2>&1; then
        cd "$root_dir"
        exec "$node_bin" "$wrangler_cli" "$@"
    fi
done < <(type -aP node)

echo "error: Wrangler requires Node.js 22.12 or later on PATH. Install Node.js and try again." >&2
exit 1
