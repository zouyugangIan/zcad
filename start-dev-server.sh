#!/bin/bash
# Start HyCAD Development Server
# Usage: ./start-dev-server.sh [port] [host]

PORT=${1:-3000}
HOST=${2:-0.0.0.0}

echo -e "\033[32mStarting HyCAD Development Server...\033[0m"
echo -e "\033[36mHost: $HOST\033[0m"
echo -e "\033[36mPort: $PORT\033[0m"
echo ""

cargo run -p dev-server -- --host "$HOST" --port "$PORT"
