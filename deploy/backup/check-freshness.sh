#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

fail() {
  printf 'ORVEX backup freshness check failed: %s\n' "$1" >&2
  exit 1
}

for name in RESTIC_REPOSITORY RESTIC_PASSWORD_FILE; do
  [[ -n "${!name:-}" ]] || fail "$name is required."
done
[[ -n "${ORVEX_BACKUP_MAX_AGE_HOURS:-}" ]] || fail "ORVEX_BACKUP_MAX_AGE_HOURS is required."
[[ "${ORVEX_BACKUP_MAX_AGE_HOURS}" =~ ^[1-9][0-9]{0,2}$ ]] || fail "ORVEX_BACKUP_MAX_AGE_HOURS must be a positive integer."
[[ -s "$RESTIC_PASSWORD_FILE" && -f "$RESTIC_PASSWORD_FILE" && ! -L "$RESTIC_PASSWORD_FILE" ]] || fail "RESTIC_PASSWORD_FILE must be a non-empty regular, non-symlink file."
password_metadata="$(stat -c '%u:%a' -- "$RESTIC_PASSWORD_FILE")"
[[ "$password_metadata" == "$(id -u):600" ]] || fail "RESTIC_PASSWORD_FILE must be owned by the backup service user with mode 600."

command -v restic >/dev/null 2>&1 || fail "restic is required."
command -v jq >/dev/null 2>&1 || fail "jq is required."
command -v date >/dev/null 2>&1 || fail "date is required."

snapshots="$(restic snapshots --latest 1 --json)" || fail "Unable to read the Restic repository."
snapshot_time="$(jq -er '.[0].time // empty' <<< "$snapshots")" || fail "The Restic repository has no snapshots."
snapshot_epoch="$(date -u -d "$snapshot_time" +%s)" || fail "The latest snapshot has an invalid timestamp."
now_epoch="$(date -u +%s)"
age_seconds=$((now_epoch - snapshot_epoch))
max_age_seconds=$((ORVEX_BACKUP_MAX_AGE_HOURS * 3600))

if (( age_seconds < 0 )); then
  fail "The latest snapshot timestamp is in the future; check host clock synchronization."
fi
if (( age_seconds > max_age_seconds )); then
  age_hours=$((age_seconds / 3600))
  fail "The latest verified snapshot is ${age_hours} hours old; maximum allowed age is ${ORVEX_BACKUP_MAX_AGE_HOURS} hours."
fi

printf 'ORVEX backup freshness check passed. Latest snapshot age: %s seconds.\n' "$age_seconds"
