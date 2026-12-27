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

cd "$FRONTEND_DIR"
node scripts/verify-cloudflare-build.cjs

cd "$ROOT_DIR"
deploy_arguments=(deploy --config "$ROOT_DIR/wrangler.jsonc")
if [[ "$dry_run" == true ]]; then
    deploy_arguments+=(--dry-run)
elif [[ "${WORKERS_CI:-}" == 1 ]]; then
    # A queued build or a manual retry must not replace a newer main revision.
    revision="$(git rev-parse HEAD)"
    if [[ "${WORKERS_CI_BRANCH:-}" != main || "${WORKERS_CI_COMMIT_SHA:-}" != "$revision" ]]; then
        echo "error: Workers Builds can only deploy its checked-out main commit" >&2
        exit 1
    fi
    main_ref="$(GIT_TERMINAL_PROMPT=0 git ls-remote --exit-code origin refs/heads/main)"
    if [[ "${main_ref%%[[:space:]]*}" != "$revision" ]]; then
        echo "Skipping superseded build $revision. A newer commit is on main."
        exit 0
    fi
    deploy_arguments+=(--message "main $revision")
fi

# Credentials come from Wrangler login or the deployment environment, never files
# in the release archive. Fail clearly instead of starting an interactive login.
CI=true WRANGLER_SEND_METRICS=false "$ROOT_DIR/scripts/wrangler.sh" "${deploy_arguments[@]}"
