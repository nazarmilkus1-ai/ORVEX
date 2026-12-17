#!/usr/bin/env bash
set -Eeuo pipefail

STEP="initialization"
report_error() {
  local exit_code=$?
  printf "Smoke test failed: step=%s line=%s exit=%s command=%s\\n" "$STEP" "$LINENO" "$exit_code" "$BASH_COMMAND" >&2
  if [[ -f "${TMP_DIR:-}/paper.log" ]]; then
    tail -n 80 "$TMP_DIR/paper.log" >&2 || true
  fi
  exit "$exit_code"
}
trap report_error ERR

BASE_URL="${ORVEX_SMOKE_BASE_URL:-http://127.0.0.1:8088}"
ORIGIN="${ORVEX_SMOKE_ORIGIN:-$(sed -n 's/^ORVEX_PUBLIC_BASE_URL=//p' .env | tail -n 1)}"
PAPER_JAR="${ORVEX_PAPER_JAR:-}"
PLUGIN_JAR="${ORVEX_PLUGIN_JAR:-}"
if [[ -z "$ORIGIN" || ! -f "$PAPER_JAR" || ! -f "$PLUGIN_JAR" ]]; then
  echo "Origin, Paper server JAR or ORVEX plugin JAR is missing." >&2
  exit 1
fi
COMPOSE=(docker compose --profile ci --env-file .env -f compose.yml)
TMP_DIR="$(mktemp -d)"
PAPER_PID=""
cleanup() {
  if [[ -n "$PAPER_PID" ]] && kill -0 "$PAPER_PID" 2>/dev/null; then
    kill "$PAPER_PID" 2>/dev/null || true
    wait "$PAPER_PID" 2>/dev/null || true
  fi
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT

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
    if [[ -f "$TMP_DIR/paper.log" ]]; then
      tail -n 80 "$TMP_DIR/paper.log" >&2 || true
    fi
    exit 1
  fi
}

STEP="identity registration"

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

STEP="email verification"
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

STEP="password login and authorization"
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

STEP="server creation and pairing token"
status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data '{"name":"CI Paper Integration"}')"
expect_status "$status" 201 "server creation"

server_id="$(jq -er '.id' "$TMP_DIR/response.json")"
pairing_token="$(jq -er '.pairing_token | select(type == "string" and length == 64)' "$TMP_DIR/response.json")"

STEP="Paper startup and plugin pairing"
PAPER_DIR="$TMP_DIR/paper"
mkdir -p "$PAPER_DIR/plugins/ORVEX"
cp "$PLUGIN_JAR" "$PAPER_DIR/plugins/ORVEX.jar"
cat > "$PAPER_DIR/plugins/ORVEX/config.yml" <<EOF
api-url: "http://127.0.0.1:18080"
pairing-token: "$pairing_token"
server-id: ""
credential: ""
EOF
printf 'eula=true\n' > "$PAPER_DIR/eula.txt"
cat > "$PAPER_DIR/server.properties" <<EOF
online-mode=false
server-port=25575
server-ip=127.0.0.1
enable-query=false
motd=ORVEX CI integration
EOF

(
  cd "$PAPER_DIR"
  exec java -Xms512M -Xmx1G -jar "$PAPER_JAR" --nogui
) > "$TMP_DIR/paper.log" 2>&1 &
PAPER_PID=$!

handshake=false
for attempt in $(seq 1 150); do
  if ! kill -0 "$PAPER_PID" 2>/dev/null; then
    echo "Paper server exited before ORVEX handshake completed." >&2
    tail -n 100 "$TMP_DIR/paper.log" >&2 || true
    exit 1
  fi
  if grep -q "ORVEX protocol handshake completed" "$TMP_DIR/paper.log"; then
    handshake=true
    break
  fi
  sleep 2
done
if [[ "$handshake" != true ]]; then
  echo "Paper plugin did not complete the ORVEX WebSocket handshake." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

STEP="heartbeat and TPS/MSPT persistence"
status_persisted=false
for attempt in $(seq 1 60); do
  connection_state="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT connection_state FROM servers WHERE id = '$server_id';")"
  current_tps="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT COALESCE(current_status->>'tps', '') FROM server_agent_state WHERE server_id = '$server_id';")"
  current_mspt="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT COALESCE(current_status->>'mspt', '') FROM server_agent_state WHERE server_id = '$server_id';")"
  if [[ "$connection_state" == "online" && -n "$current_tps" && -n "$current_mspt" ]]; then
    status_persisted=true
    break
  fi
  sleep 2
done
if [[ "$status_persisted" != true ]]; then
  echo "Paper connected but TPS/MSPT status was not persisted by the API." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

STEP="Paper log ingestion and logs.read"
logs_persisted=false
for attempt in $(seq 1 30); do
  status="$(request_status "$TMP_DIR/response.json" \
    "$BASE_URL/api/v1/servers/$server_id/logs?limit=100" \
    --header "Authorization: Bearer $access_token")"
  if [[ "$status" == "200" ]] && jq -e 'any(.[]; .message | contains("Done ("))' "$TMP_DIR/response.json" >/dev/null; then
    logs_persisted=true
    break
  fi
  sleep 2
done
if [[ "$logs_persisted" != true ]]; then
  echo "Paper server log records were not persisted or exposed through the logs.read endpoint." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

STEP="single-use pairing token validation"
status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/agent/pair" \
  --header 'Content-Type: application/json' \
  --data "$(jq -n --arg pairing_token "$pairing_token" '{pairing_token:$pairing_token}')")"
if [[ "$status" == "200" ]]; then
  echo "The plugin-consumed pairing token was accepted a second time." >&2
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "server listing"
jq -e --arg server_id "$server_id" 'any(.[]; .id == $server_id)' \
  "$TMP_DIR/response.json" >/dev/null
jq -e --arg server_id "$server_id" '
  first(.[] | select(.id == $server_id)) as $server |
  ($server.current_status.tps | type == "number") and
  ($server.current_status.mspt | type == "number") and
  ($server.current_status.memory_used_bytes | type == "number") and
  ($server.current_status.memory_max_bytes | type == "number") and
  ($server.current_status.uptime_seconds | type == "number")
' "$TMP_DIR/response.json" >/dev/null

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers/$server_id/metrics?range=24h" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "server metric history"
jq -e 'type == "array" and length > 0 and
  (.[0].avg_tps | type == "number") and
  (.[0].avg_mspt | type == "number") and
  (.[0].sample_count | type == "number")' "$TMP_DIR/response.json" >/dev/null

STEP="command queue and execution"
status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers/$server_id/commands" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data '{"command":"say ORVEX staging command test"}')"
expect_status "$status" 202 "server command queue"
command_id="$(jq -er '.id' "$TMP_DIR/response.json")"

command_completed=false
for attempt in $(seq 1 25); do
  command_state="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT status FROM server_commands WHERE id = '$command_id';")"
  if [[ "$command_state" == "succeeded" ]]; then
    command_completed=true
    break
  fi
  if [[ "$command_state" == "failed" || "$command_state" == "expired" ]]; then
    echo "Paper command reached an unsuccessful terminal state: $command_state." >&2
    tail -n 100 "$TMP_DIR/paper.log" >&2 || true
    exit 1
  fi
  sleep 2
done
if [[ "$command_completed" != true ]]; then
  echo "Paper did not acknowledge and complete the queued Minecraft command in time." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

STEP="command redelivery and idempotency"
# Simulate a lost command.result frame after successful execution. The API must
# redeliver the same command ID; the plugin journal must return the stored result
# without dispatching the Minecraft command a second time.
"${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -v ON_ERROR_STOP=1 \
  -c "UPDATE server_commands
      SET status = 'running', result_message = NULL, completed_at = NULL,
          last_delivery_at = NOW() - INTERVAL '20 seconds'
      WHERE id = '$command_id' AND status = 'succeeded';" >/dev/null

redelivery_reconciled=false
for attempt in $(seq 1 30); do
  command_state="$(${COMPOSE[@]} exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT status || ':' || delivery_attempts FROM server_commands WHERE id = '$command_id';")"
  if [[ "$command_state" == "succeeded:2" || "$command_state" =~ ^succeeded:[3-9][0-9]*$ ]]; then
    redelivery_reconciled=true
    break
  fi
  sleep 2
done
if [[ "$redelivery_reconciled" != true ]]; then
  echo "The API did not reconcile the redelivered command using the plugin journal." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

execution_count="$(grep -F -o 'ORVEX staging command test' "$TMP_DIR/paper.log" | wc -l | tr -d ' ')"
if [[ "$execution_count" != "1" ]]; then
  echo "Expected the redelivered command to execute exactly once, observed $execution_count occurrences." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers/$server_id/commands/$command_id" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "server command result"
jq -e '.status == "succeeded" and .result_message != null' "$TMP_DIR/response.json" >/dev/null

STEP="command output capture"
# Paper commands can emit output through CommandSender feedback or synchronous server logging.
# Verify that the plugin captures and persists dispatch-scoped output, not just the status.
status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers/$server_id/commands" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data '{"command":"plugins"}')"
expect_status "$status" 202 "server command output capture"
output_command_id="$(jq -er '.id' "$TMP_DIR/response.json")"

output_completed=false
for attempt in $(seq 1 25); do
  output_state="$(docker compose --env-file .env -f compose.yml exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT status FROM server_commands WHERE id = '$output_command_id';")"
  if [[ "$output_state" == "succeeded" ]]; then
    output_completed=true
    break
  fi
  if [[ "$output_state" == "failed" || "$output_state" == "expired" || "$output_state" == "unknown" ]]; then
    echo "Paper output-capture command reached an unsuccessful state: $output_state." >&2
    tail -n 100 "$TMP_DIR/paper.log" >&2 || true
    exit 1
  fi
  sleep 2
done
if [[ "$output_completed" != true ]]; then
  echo "Paper did not complete the output-capture command in time." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers/$server_id/commands/$output_command_id" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "captured command output"
if ! jq -e '.status == "succeeded" and
  (.result_output | type == "string" and contains("ORVEX")) and
  (.output_truncated == false)' "$TMP_DIR/response.json" >/dev/null; then
  echo "Command output capture diagnostics (API response):" >&2
  jq '{status, result_message, result_output_length: ((.result_output // "") | length), result_output_contains_orvex: ((.result_output // "") | contains("ORVEX")), output_truncated}' "$TMP_DIR/response.json" >&2
  echo "Command output capture diagnostics (PostgreSQL row):" >&2
  "${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT json_build_object(
          'status', status,
          'result_output_length', COALESCE(length(result_output), 0),
          'result_output_contains_orvex', COALESCE(result_output ILIKE '%ORVEX%', FALSE),
          'output_truncated', output_truncated
        )::text
        FROM server_commands WHERE id = '$output_command_id';" >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

# Exercise typed Paper moderation against a disposable UUID. The server is online,
# but the target UUID is intentionally offline so the permanent ban and unban
# paths are verified without introducing a fake player connection.
MODERATION_UUID="$(python3 -c 'import uuid; print(uuid.uuid4())')"
status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers/$server_id/moderation-actions" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data "$(jq -n --arg player_uuid "$MODERATION_UUID" '{action:"ban",player_uuid:$player_uuid,reason:"ORVEX staging moderation test"}')")"
expect_status "$status" 202 "player ban queue"
ban_action_id="$(jq -er '.id' "$TMP_DIR/response.json")"

ban_completed=false
for attempt in $(seq 1 30); do
  moderation_state="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT status || ':' || COALESCE(result_code, '') FROM moderation_actions WHERE id = '$ban_action_id';")"
  if [[ "$moderation_state" == "succeeded:player_banned" ]]; then
    ban_completed=true
    break
  fi
  if [[ "$moderation_state" == failed:* || "$moderation_state" == expired:* || "$moderation_state" == unknown:* ]]; then
    echo "Paper ban reached an unsuccessful state: $moderation_state." >&2
    tail -n 100 "$TMP_DIR/paper.log" >&2 || true
    exit 1
  fi
  sleep 2
done
if [[ "$ban_completed" != true ]]; then
  echo "Paper did not complete the queued UUID ban in time." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

grep -qi "$MODERATION_UUID" "$PAPER_DIR/banned-players.json"
jq -e --arg uuid "$MODERATION_UUID" '
  any(.[]; (.uuid | ascii_downcase) == ($uuid | ascii_downcase) and .source == "ORVEX")
' "$PAPER_DIR/banned-players.json" >/dev/null

status="$(request_status "$TMP_DIR/response.json" \
  --request POST "$BASE_URL/api/v1/servers/$server_id/moderation-actions" \
  --header 'Content-Type: application/json' \
  --header "Authorization: Bearer $access_token" \
  --data "$(jq -n --arg player_uuid "$MODERATION_UUID" '{action:"unban",player_uuid:$player_uuid}')")"
expect_status "$status" 202 "player unban queue"
unban_action_id="$(jq -er '.id' "$TMP_DIR/response.json")"

unban_completed=false
for attempt in $(seq 1 30); do
  moderation_state="$("${COMPOSE[@]}" exec -T postgres psql -U orvex -d orvex -At \
    -c "SELECT status || ':' || COALESCE(result_code, '') FROM moderation_actions WHERE id = '$unban_action_id';")"
  if [[ "$moderation_state" == "succeeded:player_unbanned" ]]; then
    unban_completed=true
    break
  fi
  if [[ "$moderation_state" == failed:* || "$moderation_state" == expired:* || "$moderation_state" == unknown:* ]]; then
    echo "Paper unban reached an unsuccessful state: $moderation_state." >&2
    tail -n 100 "$TMP_DIR/paper.log" >&2 || true
    exit 1
  fi
  sleep 2
done
if [[ "$unban_completed" != true ]]; then
  echo "Paper did not complete the queued UUID unban in time." >&2
  tail -n 120 "$TMP_DIR/paper.log" >&2 || true
  exit 1
fi

if grep -qi "$MODERATION_UUID" "$PAPER_DIR/banned-players.json"; then
  echo "Paper still lists the UUID as banned after the unban action." >&2
  exit 1
fi

status="$(request_status "$TMP_DIR/response.json" \
  "$BASE_URL/api/v1/servers/$server_id/moderation-actions?limit=10" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 200 "moderation history"
jq -e --arg ban_id "$ban_action_id" --arg unban_id "$unban_action_id" \
  'any(.[]; .id == $ban_id and .status == "succeeded") and
   any(.[]; .id == $unban_id and .status == "succeeded")' "$TMP_DIR/response.json" >/dev/null

STEP="dashboard monitoring route"
status="$(request_status "$TMP_DIR/monitoring.html" "$BASE_URL/dashboard/monitoring")"
expect_status "$status" 200 "monitoring dashboard route"
grep -q '<div id="root"></div>' "$TMP_DIR/monitoring.html"

STEP="agent credential revocation"
status="$(request_status "$TMP_DIR/response.json" \
  --request DELETE "$BASE_URL/api/v1/servers/$server_id/agent-credential" \
  --header "Authorization: Bearer $access_token")"
expect_status "$status" 204 "agent credential revocation"

printf 'Paper integration test passed: Identity, authorization, real Paper startup, plugin pairing, authenticated WebSocket handshake, heartbeat/status delivery, TPS/MSPT history, live log ingestion and logs.read history, command queue/execution/result, UUID ban/unban and moderation history, single-use pairing and credential revocation.\n'
