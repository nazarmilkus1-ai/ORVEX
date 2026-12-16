#!/usr/bin/env bash
set -euo pipefail

BINARY="${1:-target/debug/orvex-vps-mcp}"
if [[ ! -x "$BINARY" ]]; then
  printf 'MCP binary is missing or not executable: %s\n' "$BINARY" >&2
  exit 1
fi

PORT="$(python3 - <<'PY'
import socket
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    print(sock.getsockname()[1])
PY
)"

LOG_FILE="${RUNNER_TEMP:-/tmp}/orvex-vps-mcp-smoke-$$.log"
TOKEN_FILE="${RUNNER_TEMP:-/tmp}/orvex-vps-mcp-token-$$"
SERVER_PID=""

printf '%064d' 0 > "$TOKEN_FILE"

cleanup() {
  if [[ -n "$SERVER_PID" ]]; then
    kill -TERM "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -f "$LOG_FILE" "$TOKEN_FILE"
}
trap cleanup EXIT

ORVEX_MCP_BIND="127.0.0.1:${PORT}" \
ORVEX_MCP_AUTH_TOKEN_FILE="$TOKEN_FILE" \
  "$BINARY" >"$LOG_FILE" 2>&1 &
SERVER_PID=$!

ready=0
for _ in $(seq 1 30); do
  if curl --fail --silent "http://127.0.0.1:${PORT}/health/live" >/dev/null; then
    ready=1
    break
  fi
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then
    cat "$LOG_FILE" >&2
    printf 'MCP server exited before becoming healthy.\n' >&2
    exit 1
  fi
  sleep 0.2
done

if [[ "$ready" != "1" ]]; then
  cat "$LOG_FILE" >&2
  printf 'MCP server did not become healthy in time.\n' >&2
  exit 1
fi

HEALTH_BODY="$(curl --fail --silent "http://127.0.0.1:${PORT}/health/live")"
if [[ "$HEALTH_BODY" != "ok" ]]; then
  printf 'Unexpected health response: %s\n' "$HEALTH_BODY" >&2
  exit 1
fi

MISSING_AUTH_STATUS="$(curl --silent --output /dev/null --write-out '%{http_code}' \
  -X POST "http://127.0.0.1:${PORT}/mcp" \
  -H 'content-type: application/json' --data '{}')"
if [[ "$MISSING_AUTH_STATUS" != "401" ]]; then
  printf 'Unauthenticated MCP request should return 401, received %s.\n' "$MISSING_AUTH_STATUS" >&2
  exit 1
fi

AUTHORIZED_AUTH_STATUS="$(curl --silent --output /dev/null --write-out '%{http_code}' \
  -X POST "http://127.0.0.1:${PORT}/mcp" \
  -H 'content-type: application/json' \
  -H "X-Orvex-Internal-Key: $(cat "$TOKEN_FILE")" \
  --data '{}')"
if [[ "$AUTHORIZED_AUTH_STATUS" == "401" ]]; then
  printf 'Authenticated MCP request was rejected.\n' >&2
  exit 1
fi

if ORVEX_MCP_BIND="0.0.0.0:${PORT}" \
  ORVEX_MCP_AUTH_TOKEN_FILE="$TOKEN_FILE" \
  "$BINARY" >"$LOG_FILE" 2>&1; then
  printf 'MCP server unexpectedly accepted a non-loopback bind.\n' >&2
  exit 1
fi
if ! grep -Fq 'must bind to a loopback address' "$LOG_FILE"; then
  cat "$LOG_FILE" >&2
  printf 'MCP server rejected the non-loopback bind for an unexpected reason.\n' >&2
  exit 1
fi

kill -TERM "$SERVER_PID"
if ! wait "$SERVER_PID"; then
  cat "$LOG_FILE" >&2
  printf 'MCP server did not exit cleanly after SIGTERM.\n' >&2
  exit 1
fi
SERVER_PID=""

printf 'ORVEX VPS MCP smoke test passed: loopback health, internal-key enforcement, public-bind rejection, SIGTERM shutdown.\n'
