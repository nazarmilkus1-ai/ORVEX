#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

fail() {
  printf 'ORVEX restore failed: %s\n' "$1" >&2
  exit 1
}

if [[ $# -ne 1 ]]; then
  fail "Usage: restore.sh SNAPSHOT_ID"
fi

snapshot_id="$1"
[[ "$snapshot_id" =~ ^[[:xdigit:]]{8,64}$ ]] || fail "Pass an explicit Restic snapshot ID (8 to 64 hexadecimal characters)."

[[ -n "${RESTIC_REPOSITORY:-}" ]] || fail "RESTIC_REPOSITORY is required."
[[ -n "${RESTIC_PASSWORD_FILE:-}" && -s "$RESTIC_PASSWORD_FILE" ]] || fail "RESTIC_PASSWORD_FILE is missing or empty."
[[ -n "${ORVEX_RESTORE_DATABASE_URL:-}" ]] || fail "ORVEX_RESTORE_DATABASE_URL is required."
[[ -z "${PGPASSWORD:-}" ]] || fail "Do not set PGPASSWORD. Use PGPASSFILE with mode 600."

if [[ "$ORVEX_RESTORE_DATABASE_URL" =~ ^[a-zA-Z][a-zA-Z0-9+.-]*://[^/@:]+:[^/@]*@ ]]; then
  fail "ORVEX_RESTORE_DATABASE_URL must not contain a password. Use ORVEX_RESTORE_PGPASSFILE with mode 600."
fi

restore_pgpass="${ORVEX_RESTORE_PGPASSFILE:-${PGPASSFILE:-}}"
[[ -n "$restore_pgpass" ]] || fail "ORVEX_RESTORE_PGPASSFILE or PGPASSFILE is required."
[[ -f "$restore_pgpass" && -r "$restore_pgpass" ]] || fail "The restore PGPASSFILE must be a readable file."
pgpass_mode="$(stat -c '%a' -- "$restore_pgpass")"
[[ "$pgpass_mode" == "600" ]] || fail "The restore PGPASSFILE must have mode 600."
export PGPASSFILE="$restore_pgpass"

for command_name in restic pg_restore psql stat; do
  command -v "$command_name" >/dev/null 2>&1 || fail "Required command is missing: $command_name."
done

if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  fail "Do not pass static S3 credentials through environment variables. Use AWS_SHARED_CREDENTIALS_FILE or an instance role."
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  [[ -f "$AWS_SHARED_CREDENTIALS_FILE" && -r "$AWS_SHARED_CREDENTIALS_FILE" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must point to a readable file."
  aws_credentials_mode="$(stat -c '%a' -- "$AWS_SHARED_CREDENTIALS_FILE")"
  [[ "$aws_credentials_mode" == "600" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must have mode 600."
fi

password_mode="$(stat -c '%a' -- "$RESTIC_PASSWORD_FILE")"
if (( (8#$password_mode & 077) != 0 )); then
  fail "RESTIC_PASSWORD_FILE must not be accessible by group or others. Set mode 600."
fi

temporary_directory="$(mktemp -d "${TMPDIR:-/tmp}/orvex-postgres-restore.XXXXXX")"
trap 'rm -rf -- "$temporary_directory"' EXIT
dump_file="$temporary_directory/orvex-postgres.dump"

printf 'Reading the selected encrypted snapshot.\n'
restic dump "$snapshot_id" orvex-postgres.dump > "$dump_file"
[[ -s "$dump_file" ]] || fail "The selected snapshot does not contain orvex-postgres.dump."
pg_restore --list "$dump_file" >/dev/null

# Refuse a non-empty target before making any changes. This prevents an
# accidental restore into an existing production database.
target_object_count="$(psql "$ORVEX_RESTORE_DATABASE_URL" \
  --no-password \
  --set ON_ERROR_STOP=1 \
  --tuples-only \
  --no-align \
  --command "SELECT COUNT(*) FROM pg_class AS relation JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace WHERE namespace.nspname NOT IN ('pg_catalog', 'information_schema') AND namespace.nspname NOT LIKE 'pg_toast%' AND relation.relkind IN ('r', 'p', 'v', 'm', 'S', 'f')")"
[[ "$target_object_count" == "0" ]] || fail "The restore target is not empty. Use a new, empty database."

# Deliberately do not use --clean or --create. Restore only into a separately
# provisioned, empty target database. The transaction prevents partial restores.
printf 'Restoring into the explicitly configured target database.\n'
pg_restore \
  --exit-on-error \
  --single-transaction \
  --no-owner \
  --no-privileges \
  --no-password \
  --dbname="$ORVEX_RESTORE_DATABASE_URL" \
  "$dump_file"

printf 'ORVEX PostgreSQL restore completed. Verify the restored application before switching traffic.\n'
