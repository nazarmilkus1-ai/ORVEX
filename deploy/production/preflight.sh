#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
ENV_FILE=".env"
SECRETS_DIR="./secrets"
ENABLE_EMAIL=false
ENABLE_MONITORING=false

fail() {
  printf 'Production preflight failed: %s\n' "$1" >&2
  exit 1
}

for argument in "$@"; do
  case "$argument" in
    --email) ENABLE_EMAIL=true ;;
    --monitoring) ENABLE_MONITORING=true ;;
    *) fail "unknown option: $argument" ;;
  esac
done

[[ -f "$ENV_FILE" && ! -L "$ENV_FILE" ]] || fail "copy .env.example to .env"
if ! awk -F= '
  /^[[:space:]]*[A-Za-z_][A-Za-z0-9_]*[[:space:]]*=/ {
    key = $1
    gsub(/[[:space:]]/, "", key)
    count[key]++
    if (count[key] > 1) {
      printf "Duplicate environment key: %s\n", key > "/dev/stderr"
      exit 1
    }
  }
' "$ENV_FILE"; then
  fail "environment file must not define a key more than once"
fi

grep -Eq '^ORVEX_DOMAIN=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set a valid ORVEX_DOMAIN"
grep -Eq '^ACME_EMAIL=[^[:space:]@]+@[^[:space:]@]+$' "$ENV_FILE" || fail "set ACME_EMAIL"
grep -Eq '^CADDY_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}$' "$ENV_FILE" || fail "CADDY_IMAGE must use a verified SHA-256 digest"
grep -Eq '^POSTGRES_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}$' "$ENV_FILE" || fail "POSTGRES_IMAGE must use a verified SHA-256 digest"
grep -Eq '^PROMETHEUS_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}$' "$ENV_FILE" || fail "PROMETHEUS_IMAGE must use a verified SHA-256 digest"
grep -Eq '^GRAFANA_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password alertmanager_webhook_url; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    alertmanager_webhook_url)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "alertmanager_webhook_url must not be empty when enabling monitoring"
        grep -Eq '^https://[^[:space:]]+$' "$path" || fail "alertmanager_webhook_url must contain one HTTPS webhook URL"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "GRAFANA_IMAGE must use a verified SHA-256 digest"
grep -Eq '^ALERTMANAGER_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    alertmanager_webhook_url)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "alertmanager_webhook_url must not be empty when enabling monitoring"
        grep -Eq '^https://[^[:space:]]+
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "ALERTMANAGER_IMAGE must use a verified SHA-256 digest"

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$path" || fail "alertmanager_webhook_url must contain one HTTPS webhook URL"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "GRAFANA_IMAGE must use a verified SHA-256 digest"
grep -Eq '^ALERTMANAGER_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "ALERTMANAGER_IMAGE must use a verified SHA-256 digest"

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$path" || fail "alertmanager_webhook_url must contain one HTTPS webhook URL"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "ALERTMANAGER_IMAGE must use a verified SHA-256 digest"

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$path" || fail "alertmanager_webhook_url must contain one HTTPS webhook URL"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "GRAFANA_IMAGE must use a verified SHA-256 digest"
grep -Eq '^ALERTMANAGER_IMAGE=[^[:space:]]+@sha256:[a-f0-9]{64}

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
 "$ENV_FILE" || fail "ALERTMANAGER_IMAGE must use a verified SHA-256 digest"

[[ -d "$SECRETS_DIR" && ! -L "$SECRETS_DIR" ]] || fail "create the secrets directory"
dir_metadata="$(stat -c '%u:%g:%a' "$SECRETS_DIR")"
[[ "$dir_metadata" == "0:10001:710" ]] || fail "secrets directory must be owned by root:10001 with mode 710"

for secret in postgres_password api_database_url jwt_secret totp_encryption_key smtp_password google_client_secret discord_client_secret telegram_client_secret grafana_admin_password; do
  path="$SECRETS_DIR/$secret"
  [[ -f "$path" && ! -L "$path" ]] || fail "missing regular secret file: $secret"
  metadata="$(stat -c '%u:%g:%a' "$path")"
  if [[ "$secret" == "postgres_password" ]]; then
    [[ "$metadata" == "0:0:400" ]] || fail "postgres_password must be root:root mode 400"
  else
    [[ "$metadata" == "0:10001:440" ]] || fail "$secret must be root:10001 mode 440 for the non-root app user"
  fi
  case "$secret" in
    smtp_password)
      if [[ "$ENABLE_EMAIL" == true ]]; then
        [[ -s "$path" ]] || fail "smtp_password must not be empty when enabling email"
      fi
      ;;
    grafana_admin_password)
      if [[ "$ENABLE_MONITORING" == true ]]; then
        [[ -s "$path" ]] || fail "grafana_admin_password must not be empty when enabling monitoring"
      fi
      ;;
    google_client_secret|discord_client_secret|telegram_client_secret)
      # Empty files keep disabled OAuth providers optional; API config validates enabled triplets.
      ;;
    *)
      [[ -s "$path" ]] || fail "$secret must not be empty"
      ;;
  esac
done

if [[ "$ENABLE_EMAIL" == true ]]; then
  grep -Eq '^ORVEX_SMTP_RELAY=[A-Za-z0-9.-]+$' "$ENV_FILE" || fail "set ORVEX_SMTP_RELAY to the SMTP relay hostname"
  smtp_port="$(sed -n 's/^ORVEX_SMTP_PORT=//p' "$ENV_FILE")"
  [[ "$smtp_port" =~ ^[0-9]+$ ]] && (( smtp_port >= 1 && smtp_port <= 65535 )) || fail "ORVEX_SMTP_PORT must be between 1 and 65535"
  grep -Eq '^ORVEX_SMTP_USERNAME=.+$' "$ENV_FILE" || fail "set ORVEX_SMTP_USERNAME"
  grep -Eq '^ORVEX_EMAIL_FROM=.*[^[:space:]@]+@[^[:space:]@]+\.[^[:space:]@]+.*$' "$ENV_FILE" || fail "set a valid ORVEX_EMAIL_FROM address"
  if grep -Eq '^(ORVEX_SMTP_RELAY=smtp\.example\.com|ORVEX_SMTP_USERNAME=replace-me|ORVEX_EMAIL_FROM=.*@example\.com)' "$ENV_FILE"; then
    fail "replace the SMTP example values before enabling email"
  fi
fi

if [[ "$ENABLE_MONITORING" == true ]]; then
  grep -Eq '^GRAFANA_ADMIN_USER=[A-Za-z0-9._-]{3,64}$' "$ENV_FILE" || fail "set a valid GRAFANA_ADMIN_USER"
fi

grep -Eq '^ORVEX_RELEASE=[A-Za-z0-9._-]+$' "$ENV_FILE" || fail "set ORVEX_RELEASE"
docker compose --env-file "$ENV_FILE" -f compose.yml config --quiet
printf 'Production preflight passed. No services were started.\n'
