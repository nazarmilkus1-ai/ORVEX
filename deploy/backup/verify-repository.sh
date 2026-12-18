#!/usr/bin/env bash
set -Eeuo pipefail

[[ -n "${RESTIC_REPOSITORY:-}" ]] || { echo "RESTIC_REPOSITORY is required." >&2; exit 1; }
[[ -n "${RESTIC_PASSWORD_FILE:-}" && -s "$RESTIC_PASSWORD_FILE" && -f "$RESTIC_PASSWORD_FILE" && ! -L "$RESTIC_PASSWORD_FILE" ]] || { echo "RESTIC_PASSWORD_FILE must point to a non-empty, regular, non-symlink file." >&2; exit 1; }
command -v restic >/dev/null 2>&1 || { echo "restic is required." >&2; exit 1; }
command -v stat >/dev/null 2>&1 || { echo "stat is required." >&2; exit 1; }
command -v id >/dev/null 2>&1 || { echo "id is required." >&2; exit 1; }

if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  echo "Do not pass static S3 credentials through environment variables." >&2
  exit 1
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  [[ -f "$AWS_SHARED_CREDENTIALS_FILE" && ! -L "$AWS_SHARED_CREDENTIALS_FILE" && -r "$AWS_SHARED_CREDENTIALS_FILE" ]] || { echo "AWS_SHARED_CREDENTIALS_FILE must point to a readable regular, non-symlink file." >&2; exit 1; }
  aws_credentials_metadata="$(stat -c '%u:%a' -- "$AWS_SHARED_CREDENTIALS_FILE")"
  [[ "$aws_credentials_metadata" == "$(id -u):600" ]] || { echo "AWS_SHARED_CREDENTIALS_FILE must be owned by the backup service user with mode 600." >&2; exit 1; }
fi

restic_password_metadata="$(stat -c '%u:%a' -- "$RESTIC_PASSWORD_FILE")"
[[ "$restic_password_metadata" == "$(id -u):600" ]] || { echo "RESTIC_PASSWORD_FILE must be owned by the backup service user with mode 600." >&2; exit 1; }

# Full data verification reads every repository pack and can take time.
restic check --read-data
