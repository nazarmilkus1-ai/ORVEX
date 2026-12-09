#!/usr/bin/env bash
set -Eeuo pipefail

BASE_URL="${ORVEX_SMOKE_BASE_URL:-http://127.0.0.1:8088}"
ORIGIN="$(sed -n 's/^ORVEX_PUBLIC_BASE_URL=//p' .env | tail -n 1)"
if [[ -z "$ORIGIN" ]]; then
  echo "ORVEX_PUBLIC_BASE_URL is missing from .env." >&2
  exit 1
fi
COMPOSE=(docker compose --env-file .env -f compose.yml)
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

EMAIL="orvex-smoke-${GITHUB_RUN_ID:-local}-${GITHUB_RUN_ATTEMPT:-1}@example.invalid"
PASSWORD="$(openssl rand -base64 30 | tr -d '\n')"
DISPLAY_NAME="ORVEX CI"
ACCOUNT_NAME="ORVEX CI Smoke"

request_status() {
  local output_file="$1"
  shift
  curl --silent --show-error --output "$output_file" --write-out '%{http_code}' "$@"
}

expect_status() {
  local actual="$1"
  local expected="$2"
  local operation="$3"
  if [[ "$actual" != "$expected" ]]; then
    printf 'Expected HTTP %s for %s, received %s.\n' "$expected" "$operation" "$actual" >&2
    if [[ -f "$TMP_DIR/response.json" ]]; then
      jq -c '{error: .error.code}' "$TMP_DIR/response.json" >&2 || true
    fi
    exit 1
  fi
}

register_payload="$(jq -n \
  --arg email "$EMAIL" \
  --arg password "$PASSWORD" \
  --arg display_name "$DISPLAY_NAME" \
  --arg account_name "$ACCOUNT_NAME" \
  '{email:$email,password:$password,display_name:$display_name,account_name:$account_name}')"

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/auth/register" \
  --header 'Content-Type: application/json' \
  --data "$register_payload")"
expect_status "$status" 202 "account registration"

verification_token="$("${COMPOSE[@]}" exec -T postgres \
  psql -U orvex -d orvex -At \
  -c "SELECT payload->>'verification_token' FROM outbox_events WHERE event_type = 'identity.email_verification_requested' AND payload->>'email' = '$EMAIL' ORDER BY created_at DESC LIMIT 1;")"
if [[ ! "$verification_token" =~ ^[a-fA-F0-9]{32}$ ]]; then
  echo "Registration did not create a valid one-time verification event." >&2
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/auth/verify-email" \
  --header 'Content-Type: application/json' \
  --data "$(jq -n --arg token "$verification_token" '{token:$token}')")"
expect_status "$status" 204 "email verification"

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/auth/register" \
  --header 'Content-Type: application/json' \
  --data "$register_payload")"
expect_status "$status" 409 "duplicate registration"

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/auth/login" \
  --header 'Content-Type: application/json' \
  --header "Origin: $ORIGIN" \
  --data "$(jq -n --arg email "$EMAIL" --arg password "$PASSWORD" '{email:$email,password:$password}')")"
expect_status "$status" 200 "password login"

access_token="$(jq -er '.access_token | select(type == "string" and length > 20)' "$TMP_DIR/response.json")"
account_id="$(jq -er '.account_id' "$TMP_DIR/response.json")"

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/me" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "authenticated identity"
jq -e --arg account_id "$account_id" '.account_id == $account_id and (.permissions | index("servers.manage") != null)' \
  "$TMP_DIR/response.json" >/dev/null

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data '{"name":"CI Smoke Paper"}')"
expect_status "$status" 201 "server creation"

server_id="$(jq -er '.id' "$TMP_DIR/response.json")"
pairing_token="$(jq -er '.pairing_token | select(type == "string" and length == 64)' "$TMP_DIR/response.json")"

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/agent/pair" \
  --header 'Content-Type: application/json' \
  --data "$(jq -n --arg pairing_token "$pairing_token" '{pairing_token:$pairing_token}')")"
expect_status "$status" 200 "Paper agent pairing"

jq -e --arg server_id "$server_id" \
  '.server_id == $server_id and (.credential | test("^[a-fA-F0-9]{64}$")) and .protocol_version == 1' \
  "$TMP_DIR/response.json" >/dev/null

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/agent/pair" \
  --header 'Content-Type: application/json' \
  --data "$(jq -n --arg pairing_token "$pairing_token" '{pairing_token:$pairing_token}')")"
if [[ "$status" == "200" ]]; then
  echo "A consumed pairing token was accepted a second time." >&2
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "server listing"
jq -e --arg server_id "$server_id" 'any(.[]; .id == $server_id)' \
  "$TMP_DIR/response.json" >/dev/null

status="$(request_status "$TMP_DIR/response.json" \
  --request DELETE "$BASE_URL/api/v1/servers/$server_id/agent-credential" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 204 "agent credential revocation"

printf 'Staging functional smoke test passed: registration, email verification, login, authorization, server creation, one-time pairing, server listing and credential revocation.\n'
