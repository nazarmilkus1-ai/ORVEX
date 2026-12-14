#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

fail() {
  printf 'ORVEX backup failed: %s\n' "$1" >&2
  exit 1
}

require_value() {
  local name="$1"
  [[ -n "${!name:-}" ]] || fail "$name is required."
}

require_command() {
  command -v "$1" >/dev/null 2>&1 || fail "Required command is missing: $1."
}

require_private_file() {
  local name="$1"
  local path="${!name:-}"
  [[ -n "$path" && -f "$path" && -r "$path" ]] || fail "$name must point to a readable file."
  local mode
  mode="$(stat -c '%a' -- "$path")"
  [[ "$mode" == "600" ]] || fail "$name must point to a file with mode 600."
}

reject_database_url_password() {
  local name="$1"
  local value="${!name:-}"
  if [[ "$value" =~ ^[a-zA-Z][a-zA-Z0-9+.-]*://[^/@:]+:[^/@]*@ ]]; then
    fail "$name must not contain a password. Use PGPASSFILE with mode 600."
  fi
}

require_value ORVEX_DATABASE_URL
require_value PGPASSFILE
require_value RESTIC_REPOSITORY
require_value RESTIC_PASSWORD_FILE

[[ -z "${PGPASSWORD:-}" ]] || fail "Do not set PGPASSWORD. Use PGPASSFILE with mode 600."
reject_database_url_password ORVEX_DATABASE_URL
require_private_file PGPASSFILE
require_private_file RESTIC_PASSWORD_FILE

if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  fail "Do not pass static S3 credentials through environment variables. Use AWS_SHARED_CREDENTIALS_FILE or an instance role."
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  require_private_file AWS_SHARED_CREDENTIALS_FILE
fi

require_command pg_dump
require_command pg_restore
require_command restic
require_command flock
require_command stat

[[ -s "$RESTIC_PASSWORD_FILE" ]] || fail "RESTIC_PASSWORD_FILE is missing or empty."
password_mode="$(stat -c '%a' -- "$RESTIC_PASSWORD_FILE")"
if (( (8#$password_mode & 077) != 0 )); then
  fail "RESTIC_PASSWORD_FILE must not be accessible by group or others. Set mode 600."
fi

keep_daily="${ORVEX_BACKUP_KEEP_DAILY:-7}"
keep_weekly="${ORVEX_BACKUP_KEEP_WEEKLY:-4}"
keep_monthly="${ORVEX_BACKUP_KEEP_MONTHLY:-12}"
for setting in keep_daily keep_weekly keep_monthly; do
  value="${!setting}"
  [[ "$value" =~ ^[1-9][0-9]{0,2}$ ]] || fail "Backup retention values must be positive integers."
done

lock_file="${ORVEX_BACKUP_LOCK_FILE:-${TMPDIR:-/tmp}/orvex-postgres-backup.lock}"
mkdir -p "$(dirname -- "$lock_file")"
exec 9>"$lock_file"
flock -n 9 || fail "Another PostgreSQL backup is already running."

# Refuse to initialize a repository implicitly. A typo in the repository URL
# must never create a new, empty repository and appear to be a successful backup.
restic snapshots --latest 1 >/dev/null

temporary_directory="$(mktemp -d "${TMPDIR:-/tmp}/orvex-postgres-backup.XXXXXX")"
trap 'rm -rf -- "$temporary_directory"' EXIT
dump_file="$temporary_directory/orvex-postgres.dump"
verification_file="$temporary_directory/orvex-postgres-verified.dump"

printf 'Creating PostgreSQL custom-format dump.\n'
pg_dump \
  --format=custom \
  --no-owner \
  --no-acl \
  --no-password \
  --dbname="$ORVEX_DATABASE_URL" \
  --file="$dump_file"

[[ -s "$dump_file" ]] || fail "pg_dump produced an empty archive."
pg_restore --list "$dump_file" >/dev/null

printf 'Uploading encrypted backup to the Restic repository.\n'
restic backup \
  --stdin \
  --stdin-filename orvex-postgres.dump \
  --tag orvex \
  --tag postgres \
  < "$dump_file"

# Read the stored object back and validate its PostgreSQL archive structure.
restic dump latest orvex-postgres.dump > "$verification_file"
pg_restore --list "$verification_file" >/dev/null

printf 'Applying backup retention policy.\n'
restic forget \
  --keep-daily "$keep_daily" \
  --keep-weekly "$keep_weekly" \
  --keep-monthly "$keep_monthly" \
  --prune

restic check
printf 'ORVEX PostgreSQL backup completed and verified.\n'
