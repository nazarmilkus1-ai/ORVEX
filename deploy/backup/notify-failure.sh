#!/usr/bin/env bash
set -Eeuo pipefail
umask 077

# Best-effort failure notification. Never include command output, credentials,
# database names, repository URLs, or backup contents in the webhook payload.
webhook_file="${ORVEX_BACKUP_ALERT_WEBHOOK_FILE:-/etc/orvex/backup-alert-webhook}"
unit="${ORVEX_FAILED_UNIT:-orvex-postgres-backup.service}"
result="${ORVEX_FAILED_RESULT:-failed}"

[[ -f "$webhook_file" && ! -L "$webhook_file" && -s "$webhook_file" ]] || {
  echo "ORVEX backup alert: webhook file is missing or invalid." >&2
  exit 1
}
metadata="$(stat -c '%u:%a' -- "$webhook_file")"
[[ "$metadata" == "$(id -u):600" ]] || {
  echo "ORVEX backup alert: webhook file must be owned by the service user with mode 600." >&2
  exit 1
}
command -v curl >/dev/null 2>&1 || {
  echo "ORVEX backup alert: curl is required." >&2
  exit 1
}
command -v jq >/dev/null 2>&1 || {
  echo "ORVEX backup alert: jq is required." >&2
  exit 1
}

url="$(<"$webhook_file")"
[[ "$url" =~ ^https://[^[:space:]]+$ ]] || {
  echo "ORVEX backup alert: webhook must be a single HTTPS URL." >&2
  exit 1
}

payload="$(jq -cn --arg unit "$unit" --arg result "$result" '{
  version: "4",
  groupKey: "orvex-postgres-backup",
  status: "firing",
  receiver: "orvex-backup",
  alerts: [{
    status: "firing",
    labels: {
      alertname: "OrvexPostgresBackupFailed",
      severity: "critical",
      service: "postgres-backup",
      systemd_unit: $unit
    },
    annotations: {
      summary: "ORVEX PostgreSQL backup service failed",
      description: ("Systemd unit " + $unit + " finished with result " + $result + ". Inspect the host journal.")
    },
    generatorURL: "https://github.com/nazarmilkus1-ai/ORVEX"
  }]
}')"

curl --fail --silent --show-error --max-time 10 --retry 2 \
  -H 'Content-Type: application/json' \
  --data-binary "$payload" \
  "$url" >/dev/null
echo "ORVEX backup failure notification delivered."
