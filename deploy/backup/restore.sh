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

for command_name in restic pg_restore; do
  command -v "$command_name" >/dev/null 2>&1 || fail "Required command is missing: $command_name."
done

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

# Deliberately do not use --clean or --create. Restore only into a separately
# provisioned, empty target database. Existing objects are never dropped.
printf 'Restoring into the explicitly configured target database.\n'
pg_restore \
  --exit-on-error \
  --no-owner \
  --no-privileges \
  --dbname="$ORVEX_RESTORE_DATABASE_URL" \
  "$dump_file"

printf 'ORVEX PostgreSQL restore completed. Verify the restored application before switching traffic.\n'
