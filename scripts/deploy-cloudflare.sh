#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FRONTEND_DIR="$ROOT_DIR/apps/hycad-web-ui"
skip_build=false
dry_run=false

usage() {
    cat <<'EOF'
Usage: ./scripts/deploy-cloudflare.sh [--skip-build] [--dry-run]

Build, verify and deploy the browser CAD to Cloudflare Workers Static Assets.
  --skip-build  Reuse an existing package only if its manifest is still valid.
  --dry-run     Validate Wrangler packaging without uploading or deploying.
EOF
}

for argument in "$@"; do
    case "$argument" in
        --skip-build) skip_build=true ;;
        --dry-run) dry_run=true ;;
        --help|-h) usage; exit 0 ;;
        *) echo "error: unknown argument: $argument" >&2; usage >&2; exit 1 ;;
    esac
done

if [[ "$skip_build" == false ]]; then
    "$ROOT_DIR/scripts/package-cloudflare.sh"
fi

for command in node; do
    if ! command -v "$command" >/dev/null 2>&1; then
        echo "error: required command not found: $command" >&2
        exit 1
    fi
done

wrangler_cli="$FRONTEND_DIR/node_modules/wrangler/bin/wrangler.js"
if [[ ! -f "$wrangler_cli" ]]; then
    echo "error: install the locked frontend dependencies before deploying: bun ci --cwd apps/hycad-web-ui" >&2
    exit 1
fi

cd "$FRONTEND_DIR"
node scripts/verify-cloudflare-build.cjs

cd "$ROOT_DIR"
deploy_arguments=(deploy --config "$ROOT_DIR/wrangler.jsonc")
if [[ "$dry_run" == true ]]; then
    deploy_arguments+=(--dry-run)
fi

# Credentials come from Wrangler login or the deployment environment, never files
# in the release archive. Fail clearly instead of starting an interactive login.
CI=true WRANGLER_SEND_METRICS=false node "$wrangler_cli" "${deploy_arguments[@]}"
