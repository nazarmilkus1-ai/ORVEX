#!/usr/bin/env bash
set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ENV_FILE="${SCRIPT_DIR}/.env"
COMPOSE_FILE="${SCRIPT_DIR}/${ORVEX_COMPOSE_FILE:-compose.yml}"

fail() {
  printf 'Preflight failed: %s\n' "$1" >&2
  exit 1
}

ENABLE_EMAIL=false
case "${1:-}" in
  "") ;;
  "--email") ENABLE_EMAIL=true ;;
  *) fail "supported option: --email" ;;
esac

[[ -f "$ENV_FILE" ]] || fail "deploy/staging/.env is missing. Copy .env.example and configure it."
[[ -f "$COMPOSE_FILE" ]] || fail "Compose file not found. Set ORVEX_COMPOSE_FILE to compose.yml or compose.upstream.yml."
command -v docker >/dev/null 2>&1 || fail "Docker is not installed or not on PATH."
docker compose version >/dev/null 2>&1 || fail "Docker Compose plugin is unavailable."

# Refuse template values before Compose sees them. Never print the .env contents.
if grep -Eiq 'replace-with|replace-me|example\.com|smtp\.example\.com' "$ENV_FILE"; then
  fail "the .env file still contains example placeholders."
fi

read_env() {
  local key="$1"
  awk -v key="$key" 'index($0, key "=") == 1 { sub(/^[^=]*=/, ""); print; exit }' "$ENV_FILE"
}

postgres_password="$(read_env POSTGRES_PASSWORD)"
jwt_secret="$(read_env ORVEX_JWT_SECRET)"
totp_key="$(read_env ORVEX_TOTP_ENCRYPTION_KEY)"
cors_origins="$(read_env ORVEX_CORS_ALLOWED_ORIGINS)"
public_base_url="$(read_env ORVEX_PUBLIC_BASE_URL)"

for provider in GOOGLE DISCORD TELEGRAM; do
  provider_id="$(read_env "ORVEX_${provider}_CLIENT_ID")"
  provider_secret="$(read_env "ORVEX_${provider}_CLIENT_SECRET")"
  provider_redirect="$(read_env "ORVEX_${provider}_REDIRECT_URI")"
  if [[ -n "$provider_id" || -n "$provider_secret" || -n "$provider_redirect" ]]; then
    [[ -n "$provider_id" && -n "$provider_secret" && "$provider_redirect" == https://* && "$provider_redirect" != *example.com* ]] || fail "ORVEX_${provider} OAuth must have a client ID, client secret and real HTTPS callback URL."
  fi
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  smtp_relay="$(read_env ORVEX_SMTP_RELAY)"
  smtp_username="$(read_env ORVEX_SMTP_USERNAME)"
  smtp_password="$(read_env ORVEX_SMTP_PASSWORD)"
  email_from="$(read_env ORVEX_EMAIL_FROM)"
  [[ -n "$smtp_relay" && "$smtp_relay" != "disabled.invalid" ]] || fail "configure ORVEX_SMTP_RELAY before enabling email."
  [[ -n "$smtp_username" && "$smtp_username" != "disabled" ]] || fail "configure ORVEX_SMTP_USERNAME before enabling email."
  [[ -n "$smtp_password" && "$smtp_password" != "disabled" ]] || fail "configure ORVEX_SMTP_PASSWORD before enabling email."
  [[ "$email_from" == *"@"* && "$email_from" != *"invalid.invalid"* ]] || fail "configure ORVEX_EMAIL_FROM before enabling email."
fi

[[ "$postgres_password" =~ ^[A-Fa-f0-9]{64}$ ]] || fail "POSTGRES_PASSWORD must be 64 hexadecimal characters. Generate it with openssl rand -hex 32."
(( ${#jwt_secret} >= 32 )) || fail "ORVEX_JWT_SECRET must contain at least 32 characters. Generate it with openssl rand -base64 48."
[[ "$totp_key" =~ ^[A-Za-z0-9+/]{43}=$ ]] || fail "ORVEX_TOTP_ENCRYPTION_KEY must be base64 for exactly 32 random bytes."
decoded_length="$(printf '%s' "$totp_key" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" || fail "OpenSSL could not decode ORVEX_TOTP_ENCRYPTION_KEY."
[[ "$decoded_length" == "32" ]] || fail "ORVEX_TOTP_ENCRYPTION_KEY must decode to exactly 32 bytes."
[[ "$public_base_url" =~ ^https://[^/]+$ ]] || fail "ORVEX_PUBLIC_BASE_URL must be an HTTPS origin without a path or trailing slash."
[[ ",$cors_origins," == *",$public_base_url,"* ]] || fail "ORVEX_CORS_ALLOWED_ORIGINS must include ORVEX_PUBLIC_BASE_URL exactly."

docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" config --quiet || fail "Docker Compose configuration is invalid."

printf 'Preflight passed. Secrets and Compose configuration look valid.\n'
printf 'This does not verify DNS, TLS ingress, SMTP delivery, OAuth provider setup or a live Paper connection.\n'
