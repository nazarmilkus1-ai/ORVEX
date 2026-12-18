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
[[ -z "${PGPASSWORD:-}" ]] || fail "Do not set PGPASSWORD. Use PGPASSFILE with mode 600."
if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  fail "Do not pass static S3 credentials through environment variables. Use AWS_SHARED_CREDENTIALS_FILE or an instance role."
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  [[ -f "$AWS_SHARED_CREDENTIALS_FILE" && ! -L "$AWS_SHARED_CREDENTIALS_FILE" && -r "$AWS_SHARED_CREDENTIALS_FILE" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must point to a readable regular, non-symlink file."
  aws_credentials_metadata="$(stat -c '%u:%a' -- "$AWS_SHARED_CREDENTIALS_FILE")"
  [[ "$aws_credentials_metadata" == "$(id -u):600" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must be owned by the restore service user with mode 600."
fi
[[ -n "${RESTIC_PASSWORD_FILE:-}" && -s "$RESTIC_PASSWORD_FILE" && -f "$RESTIC_PASSWORD_FILE" && ! -L "$RESTIC_PASSWORD_FILE" ]] || fail "RESTIC_PASSWORD_FILE must point to a non-empty, regular, non-symlink file."
[[ -n "${ORVEX_RESTORE_DATABASE_SERVICE:-}" ]] || fail "ORVEX_RESTORE_DATABASE_SERVICE is required."
[[ -n "${PGSERVICEFILE:-}" && -f "$PGSERVICEFILE" && ! -L "$PGSERVICEFILE" ]] || fail "PGSERVICEFILE must point to a regular, non-symlink service file."
[[ -n "${PGPASSFILE:-}" && -s "$PGPASSFILE" && -f "$PGPASSFILE" && ! -L "$PGPASSFILE" ]] || fail "PGPASSFILE must point to a non-empty, regular, non-symlink password file."

for command_name in restic pg_restore psql stat id; do
  command -v "$command_name" >/dev/null 2>&1 || fail "Required command is missing: $command_name."
done

pgpass_metadata="$(stat -c '%u:%a' -- "$PGPASSFILE")"
[[ "$pgpass_metadata" == "$(id -u):600" ]] || fail "PGPASSFILE must be owned by the restore service user with mode 600."

restic_password_metadata="$(stat -c '%u:%a' -- "$RESTIC_PASSWORD_FILE")"
[[ "$restic_password_metadata" == "$(id -u):600" ]] || fail "RESTIC_PASSWORD_FILE must be owned by the restore service user with mode 600."

temporary_directory="$(mktemp -d "${TMPDIR:-/tmp}/orvex-postgres-restore.XXXXXX")"
trap 'rm -rf -- "$temporary_directory"' EXIT
dump_file="$temporary_directory/orvex-postgres.dump"

printf 'Reading the selected encrypted snapshot.\n'
restic dump "$snapshot_id" orvex-postgres.dump > "$dump_file"
[[ -s "$dump_file" ]] || fail "The selected snapshot does not contain orvex-postgres.dump."
pg_restore --list "$dump_file" >/dev/null

# Refuse a non-empty target before making any changes. This prevents an
# accidental restore into an existing production database.
target_object_count="$(psql "service=$ORVEX_RESTORE_DATABASE_SERVICE" \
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
  --dbname="service=$ORVEX_RESTORE_DATABASE_SERVICE" \
  "$dump_file"

printf 'ORVEX PostgreSQL restore completed. Verify the restored application before switching traffic.\n'
