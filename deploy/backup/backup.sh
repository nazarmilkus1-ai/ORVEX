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

require_value ORVEX_DATABASE_SERVICE
require_value PGSERVICEFILE
require_value PGPASSFILE
require_value RESTIC_REPOSITORY
require_value RESTIC_PASSWORD_FILE

[[ -z "${PGPASSWORD:-}" ]] || fail "Do not set PGPASSWORD. Use PGPASSFILE with mode 600."
if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  fail "Do not pass static S3 credentials through environment variables. Use AWS_SHARED_CREDENTIALS_FILE or an instance role."
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  [[ -f "$AWS_SHARED_CREDENTIALS_FILE" && ! -L "$AWS_SHARED_CREDENTIALS_FILE" && -r "$AWS_SHARED_CREDENTIALS_FILE" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must point to a readable regular, non-symlink file."
  aws_credentials_metadata="$(stat -c '%u:%a' -- "$AWS_SHARED_CREDENTIALS_FILE")"
  [[ "$aws_credentials_metadata" == "$(id -u):600" ]] || fail "AWS_SHARED_CREDENTIALS_FILE must be owned by the backup service user with mode 600."
fi

require_command pg_dump
require_command pg_restore
require_command restic
require_command jq
require_command flock
require_command stat
require_command id

[[ -f "$PGSERVICEFILE" && ! -L "$PGSERVICEFILE" ]] || fail "PGSERVICEFILE must point to a regular, non-symlink service file."
[[ -s "$PGPASSFILE" && -f "$PGPASSFILE" && ! -L "$PGPASSFILE" ]] || fail "PGPASSFILE must point to a non-empty, regular, non-symlink password file."
pgpass_metadata="$(stat -c '%u:%a' -- "$PGPASSFILE")"
[[ "$pgpass_metadata" == "$(id -u):600" ]] || fail "PGPASSFILE must be owned by the backup service user with mode 600."

[[ -s "$RESTIC_PASSWORD_FILE" && -f "$RESTIC_PASSWORD_FILE" && ! -L "$RESTIC_PASSWORD_FILE" ]] || fail "RESTIC_PASSWORD_FILE must point to a non-empty, regular, non-symlink file."
restic_password_metadata="$(stat -c '%u:%a' -- "$RESTIC_PASSWORD_FILE")"
[[ "$restic_password_metadata" == "$(id -u):600" ]] || fail "RESTIC_PASSWORD_FILE must be owned by the backup service user with mode 600."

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
  --dbname="service=$ORVEX_DATABASE_SERVICE" \
  --file="$dump_file"

[[ -s "$dump_file" ]] || fail "pg_dump produced an empty archive."
pg_restore --list "$dump_file" >/dev/null

printf 'Uploading encrypted backup to the Restic repository.\n'
backup_output="$temporary_directory/restic-backup.jsonl"
restic backup --json \
  --stdin \
  --stdin-filename orvex-postgres.dump \
  --tag orvex \
  --tag postgres \
  < "$dump_file" | tee "$backup_output"

# Verify the exact snapshot created by this invocation. "latest" is unsafe
# because another host can write a newer snapshot between backup and dump.
snapshot_id="$(jq -er 'select(.message_type == "summary") | .snapshot_id // empty' "$backup_output")" \
  || fail "Restic did not report the ID of the newly created snapshot."
[[ "$snapshot_id" =~ ^[[:xdigit:]]{8,64}$ ]] || fail "Restic returned an invalid snapshot ID."

# Read the stored object back and validate the downloaded PostgreSQL archive,
# not just the original file that was sent to the repository.
restic dump "$snapshot_id" orvex-postgres.dump > "$verification_file"
[[ -s "$verification_file" ]] || fail "The stored snapshot returned an empty PostgreSQL archive."
pg_restore --list "$verification_file" >/dev/null \
  || fail "The stored snapshot does not contain a valid PostgreSQL archive."

printf 'Applying backup retention policy.\n'
restic forget \
  --keep-daily "$keep_daily" \
  --keep-weekly "$keep_weekly" \
  --keep-monthly "$keep_monthly" \
  --prune

restic check
printf 'ORVEX PostgreSQL backup completed and verified.\n'
