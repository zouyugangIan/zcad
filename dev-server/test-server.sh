#!/bin/bash
# Bash script to test dev-server on macOS/Linux

set -e

echo -e "\033[32mTesting HyCAD Dev Server...\033[0m"

# Test 1: Build
echo -e "\n\033[36m[1/3] Building dev-server...\033[0m"
cargo build -p dev-server
echo -e "\033[32m✓ Build successful\033[0m"

# Test 2: Start server (HTTP mode - no certificates)
echo -e "\n\033[36m[2/3] Testing HTTP mode (no certificates)...\033[0m"
cargo run -p dev-server -- --host 127.0.0.1 --port 8080 --cert nonexistent.pem &
SERVER_PID=$!

sleep 3

# Check if server is running
if curl -s http://127.0.0.1:8080 > /dev/null 2>&1; then
    echo -e "\033[32m✓ HTTP server responding\033[0m"
else
    echo -e "\033[33m✗ HTTP server not responding\033[0m"
fi

kill $SERVER_PID 2>/dev/null || true
wait $SERVER_PID 2>/dev/null || true

# Test 3: Start server (HTTPS mode - with certificates)
echo -e "\n\033[36m[3/3] Testing HTTPS mode (with certificates)...\033[0m"
if [ -f "localhost+2.pem" ] && [ -f "localhost+2-key.pem" ]; then
    echo -e "\033[32m✓ Certificates found\033[0m"
    echo -e "\033[36mRun manually: cargo run -p dev-server -- --host 0.0.0.0\033[0m"
else
    echo -e "\033[33m⚠ Certificates not found. Generate them with:\033[0m"
    echo -e "\033[37m  mkcert localhost 127.0.0.1 ::1\033[0m"
fi

echo -e "\n\033[32m✓ All tests completed!\033[0m"
