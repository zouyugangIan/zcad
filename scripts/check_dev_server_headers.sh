#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-3900}"
HOST="127.0.0.1"

cleanup() {
  if [[ -n "${SERVER_PID:-}" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    kill "$SERVER_PID" >/dev/null 2>&1 || true
    wait "$SERVER_PID" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

HYCAD_COOP=same-origin \
HYCAD_COEP=require-corp \
HYCAD_CORP=cross-origin \
HYCAD_CSP="default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; style-src-elem 'self'; script-src 'self'; connect-src 'self' https: http: ws: wss:; worker-src 'self' blob:" \
HYCAD_CSP_REPORT_ONLY="default-src 'self'; style-src 'self' 'unsafe-inline'; style-src-elem 'self'; report-to csp-endpoint" \
cargo run -p dev-server -- --host "$HOST" --port "$PORT" > /tmp/hycad-dev-server.log 2>&1 &
SERVER_PID=$!

if [[ -f "localhost+3.pem" && -f "localhost+3-key.pem" ]]; then
  SCHEME="https"
  CURL_FLAGS=( -k )
else
  SCHEME="http"
  CURL_FLAGS=()
fi

ready=0
for _ in $(seq 1 60); do
  if curl -sSf "${CURL_FLAGS[@]}" "$SCHEME://$HOST:$PORT" >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 0.2
done

if [[ "$ready" -ne 1 ]]; then
  echo "[headers] dev-server did not become ready in time" >&2
  if [[ -f /tmp/hycad-dev-server.log ]]; then
    tail -n 120 /tmp/hycad-dev-server.log >&2 || true
  fi
  exit 1
fi

headers=$(curl -sSI "${CURL_FLAGS[@]}" "$SCHEME://$HOST:$PORT")

echo "$headers" | grep -qi "Cross-Origin-Opener-Policy: same-origin"
echo "$headers" | grep -qi "Cross-Origin-Embedder-Policy: require-corp"
echo "$headers" | grep -qi "Cross-Origin-Resource-Policy: cross-origin"
echo "$headers" | grep -qi "Content-Security-Policy:"
echo "$headers" | grep -qi "style-src 'self' 'unsafe-inline'"
echo "$headers" | grep -qi "style-src-elem 'self'"
echo "$headers" | grep -qi "Content-Security-Policy-Report-Only:"

echo "[headers] dev-server security headers are present ($SCHEME)"
