#!/bin/bash
# Start HyCAD Development Server
# Usage: ./start-dev-server.sh [port] [host]

PORT=${1:-3000}
HOST=${2:-0.0.0.0}
ENTRY=${HYCAD_FRONTEND_ENTRY:-unified}

if [ "$ENTRY" = "unified" ]; then
  SERVE_DIR="apps/hycad-web-ui/out"
else
  SERVE_DIR="hycad-app-cloud"
fi

echo -e "\033[32mStarting HyCAD Development Server...\033[0m"
echo -e "\033[36mHost: $HOST\033[0m"
echo -e "\033[36mPort: $PORT\033[0m"
echo -e "\033[36mEntry: $ENTRY\033[0m"
echo -e "\033[36mServe dir: $SERVE_DIR\033[0m"
echo ""

SERVE_DIR="$SERVE_DIR" cargo run -p dev-server -- --host "$HOST" --port "$PORT"
