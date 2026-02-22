#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
WEB_DIR="$ROOT_DIR/apps/hycad-web-ui"

echo "[selection-replay] running canonical stress replay suite"
npm --prefix "$WEB_DIR" run test -- \
  src/cad-domain/selection/selectionConsistency.test.ts \
  src/cad-domain/selection/selectionReplay.test.ts \
  src/cad-domain/command/selectionBridge.test.ts
