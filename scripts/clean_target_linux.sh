#!/usr/bin/env bash
set -euo pipefail

SCRIPT_NAME=$(basename "$0")
TARGET_DIR="target-linux"
DRY_RUN=0
YES=0
SCOPE_INCREMENTAL=1
SCOPE_DEBUG=0
SCOPE_RELEASE=0
SCOPE_ALL=0

usage() {
  cat <<USAGE
$SCRIPT_NAME - clean Rust build cache under target-linux

Usage:
  bash scripts/clean_target_linux.sh [options]

Options:
  --target-dir <path>   Target directory (default: target-linux)
  --incremental         Remove only incremental caches (default)
  --debug               Remove debug profile cache/output
  --release             Remove release profile cache/output
  --all                 Remove entire target directory
  --dry-run             Show what would be removed
  --yes                 Skip confirmation prompt
  -h, --help            Show this help

Examples:
  bash scripts/clean_target_linux.sh --dry-run
  bash scripts/clean_target_linux.sh --incremental --yes
  bash scripts/clean_target_linux.sh --release --yes
  bash scripts/clean_target_linux.sh --all --yes
USAGE
}

log() {
  printf '[clean-target] %s\n' "$1"
}

fail() {
  printf '[clean-target] ERROR: %s\n' "$1" >&2
  exit 1
}

abs_path() {
  local p="$1"
  if command -v realpath >/dev/null 2>&1; then
    realpath -m "$p"
  else
    python3 - <<PY
import os
print(os.path.abspath(${p@Q}))
PY
  fi
}

safe_target_guard() {
  local target_abs="$1"
  [[ -n "$target_abs" ]] || fail "empty target path"
  [[ "$target_abs" != "/" ]] || fail "refuse to operate on /"
  [[ "$target_abs" != "/home" ]] || fail "refuse to operate on /home"
  [[ "$target_abs" != "/home/zyg" ]] || fail "refuse to operate on /home/zyg"
}

confirm_or_abort() {
  if [[ "$YES" -eq 1 || "$DRY_RUN" -eq 1 ]]; then
    return 0
  fi

  if [[ ! -t 0 ]]; then
    fail "non-interactive shell; rerun with --yes"
  fi

  read -r -p "Proceed with deletion? [y/N] " answer
  case "$answer" in
    y|Y|yes|YES)
      return 0
      ;;
    *)
      log "cancelled"
      exit 0
      ;;
  esac
}

print_size() {
  local p="$1"
  if [[ -e "$p" ]]; then
    du -sh "$p" 2>/dev/null || true
  else
    printf '0\t%s\n' "$p"
  fi
}

run_rm() {
  local p="$1"
  if [[ "$DRY_RUN" -eq 1 ]]; then
    printf '[dry-run] rm -rf %q\n' "$p"
    return 0
  fi

  rm -rf "$p"
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target-dir)
      [[ $# -ge 2 ]] || fail "--target-dir requires a value"
      TARGET_DIR="$2"
      shift 2
      ;;
    --incremental)
      SCOPE_INCREMENTAL=1
      shift
      ;;
    --debug)
      SCOPE_DEBUG=1
      SCOPE_INCREMENTAL=0
      shift
      ;;
    --release)
      SCOPE_RELEASE=1
      SCOPE_INCREMENTAL=0
      shift
      ;;
    --all)
      SCOPE_ALL=1
      SCOPE_INCREMENTAL=0
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --yes)
      YES=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      fail "unknown option: $1"
      ;;
  esac
done

TARGET_ABS=$(abs_path "$TARGET_DIR")
safe_target_guard "$TARGET_ABS"

if [[ ! -e "$TARGET_ABS" ]]; then
  log "target directory does not exist: $TARGET_ABS"
  exit 0
fi

log "target: $TARGET_ABS"
log "size before:"
print_size "$TARGET_ABS"

declare -a TO_DELETE=()
if [[ "$SCOPE_ALL" -eq 1 ]]; then
  TO_DELETE+=("$TARGET_ABS")
else
  if [[ "$SCOPE_INCREMENTAL" -eq 1 ]]; then
    TO_DELETE+=("$TARGET_ABS/debug/incremental" "$TARGET_ABS/release/incremental")
  fi
  if [[ "$SCOPE_DEBUG" -eq 1 ]]; then
    TO_DELETE+=("$TARGET_ABS/debug")
  fi
  if [[ "$SCOPE_RELEASE" -eq 1 ]]; then
    TO_DELETE+=("$TARGET_ABS/release")
  fi
fi

if [[ "${#TO_DELETE[@]}" -eq 0 ]]; then
  fail "nothing selected for deletion"
fi

log "paths selected:"
for p in "${TO_DELETE[@]}"; do
  print_size "$p"
done

confirm_or_abort

for p in "${TO_DELETE[@]}"; do
  run_rm "$p"
done

if [[ "$SCOPE_ALL" -eq 1 ]]; then
  mkdir -p "$TARGET_ABS"
fi

log "size after:"
print_size "$TARGET_ABS"
log "done"
