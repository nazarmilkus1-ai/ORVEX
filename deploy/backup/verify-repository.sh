#!/usr/bin/env bash
set -Eeuo pipefail

[[ -n "${RESTIC_REPOSITORY:-}" ]] || { echo "RESTIC_REPOSITORY is required." >&2; exit 1; }
[[ -n "${RESTIC_PASSWORD_FILE:-}" && -s "$RESTIC_PASSWORD_FILE" ]] || { echo "RESTIC_PASSWORD_FILE is missing or empty." >&2; exit 1; }
command -v restic >/dev/null 2>&1 || { echo "restic is required." >&2; exit 1; }

if [[ -n "${AWS_ACCESS_KEY_ID:-}" || -n "${AWS_SECRET_ACCESS_KEY:-}" || -n "${AWS_SESSION_TOKEN:-}" || -n "${MINIO_ACCESS_KEY:-}" || -n "${MINIO_SECRET_KEY:-}" ]]; then
  echo "Do not pass static S3 credentials through environment variables." >&2
  exit 1
fi
if [[ -n "${AWS_SHARED_CREDENTIALS_FILE:-}" ]]; then
  [[ -f "$AWS_SHARED_CREDENTIALS_FILE" && -r "$AWS_SHARED_CREDENTIALS_FILE" ]] || { echo "AWS_SHARED_CREDENTIALS_FILE is unreadable." >&2; exit 1; }
  aws_mode="$(stat -c '%a' -- "$AWS_SHARED_CREDENTIALS_FILE")"
  [[ "$aws_mode" == "600" ]] || { echo "AWS_SHARED_CREDENTIALS_FILE must have mode 600." >&2; exit 1; }
fi

password_mode="$(stat -c '%a' -- "$RESTIC_PASSWORD_FILE")"
if (( (8#$password_mode & 077) != 0 )); then
  echo "RESTIC_PASSWORD_FILE must have mode 600." >&2
  exit 1
fi

# Full data verification reads every repository pack and can take time.
restic check --read-data
