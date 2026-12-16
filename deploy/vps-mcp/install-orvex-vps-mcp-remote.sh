#!/usr/bin/env bash
set -euo pipefail

ARCHIVE="orvex-vps-mcp-ol9-aarch64.tar.gz"
CHECKSUM="${ARCHIVE}.sha256"
INSTALL_SCRIPT="/tmp/install-orvex-vps-mcp-remote.sh"
WORKDIR=""

cleanup() {
  if [[ -n "$WORKDIR" && -d "$WORKDIR" ]]; then
    rm -rf "$WORKDIR"
  fi
  rm -f "/tmp/$ARCHIVE" "/tmp/$CHECKSUM" "$INSTALL_SCRIPT"
}
trap cleanup EXIT

cd /tmp

for command in sha256sum tar getconf sort head sudo systemctl curl id uname useradd groupadd getent usermod install mktemp rm awk tee date cp openssl tr; do
  if ! command -v "$command" >/dev/null 2>&1; then
    printf 'Required command is missing: %s\n' "$command" >&2
    exit 1
  fi
done

sha256sum -c "$CHECKSUM"

ARCH="$(uname -m)"
if [[ "$ARCH" != "aarch64" ]]; then
  printf 'Unsupported architecture: %s (expected aarch64)\n' "$ARCH" >&2
  exit 1
fi

GLIBC_LINE="$(getconf GNU_LIBC_VERSION)"
GLIBC_VERSION="${GLIBC_LINE#glibc }"
MIN_GLIBC="2.34"
OLDEST="$(printf '%s\n' "$MIN_GLIBC" "$GLIBC_VERSION" | sort -V | head -n 1)"
if [[ "$OLDEST" != "$MIN_GLIBC" ]]; then
  printf 'Host GLIBC %s is older than required %s\n' "$GLIBC_VERSION" "$MIN_GLIBC" >&2
  exit 1
fi

WORKDIR="$(mktemp -d /tmp/orvex-vps-mcp.XXXXXX)"
tar -xzf "$ARCHIVE" -C "$WORKDIR"
cd "$WORKDIR/orvex-vps-mcp"
sha256sum -c SHA256SUMS

for file in orvex-vps-mcp orvex-vps-executor orvex-vps-mcp.service orvex-vps-executor.service tunnel-client.service; do
  if [[ ! -f "$file" ]]; then
    printf 'Installer bundle is missing required file: %s\n' "$file" >&2
    exit 1
  fi
done

if ! getent group orvex-mcp >/dev/null 2>&1; then
  sudo -n groupadd --system orvex-mcp
fi
if ! id -u orvex-mcp >/dev/null 2>&1; then
  sudo -n useradd --system --gid orvex-mcp --home-dir /var/lib/orvex-mcp --shell /sbin/nologin orvex-mcp
fi

if ! getent group orvex-tunnel >/dev/null 2>&1; then
  sudo -n groupadd --system orvex-tunnel
fi
if ! id -u orvex-tunnel >/dev/null 2>&1; then
  sudo -n useradd --system --gid orvex-tunnel --home-dir /var/lib/orvex-tunnel --shell /sbin/nologin orvex-tunnel
fi

if ! getent group orvex-mcp-tunnel >/dev/null 2>&1; then
  sudo -n groupadd --system orvex-mcp-tunnel
fi
sudo -n usermod -a -G orvex-mcp-tunnel orvex-mcp
sudo -n usermod -a -G orvex-mcp-tunnel orvex-tunnel

GATEWAY_UID="$(id -u orvex-mcp)"
if [[ ! "$GATEWAY_UID" =~ ^[1-9][0-9]*$ ]]; then
  printf 'Invalid orvex-mcp service UID: %s\n' "$GATEWAY_UID" >&2
  exit 1
fi

# Keep a private snapshot of the previous binaries and service units for recovery.
BACKUP_DIR="/var/backups/orvex-vps-mcp-$(date -u +%Y%m%dT%H%M%SZ)"
sudo -n install -d -o root -g root -m 0700 "$BACKUP_DIR"
for path in \
  /usr/local/bin/orvex-vps-mcp \
  /usr/local/bin/orvex-vps-executor \
  /etc/systemd/system/orvex-vps-mcp.service \
  /etc/systemd/system/orvex-vps-executor.service \
  /etc/systemd/system/tunnel-client.service \
  /etc/orvex-mcp/tunnel.env; do
  if sudo -n test -e "$path"; then
    sudo -n cp -a "$path" "$BACKUP_DIR/"
  fi
done

# Preserve existing Executor environment entries and update only the Gateway UID.
sudo -n install -d -o root -g orvex-mcp -m 0750 /etc/orvex-admin-executor
ENV_FILE="/etc/orvex-admin-executor/executor.env"
if sudo -n test -f "$ENV_FILE"; then
  sudo -n awk -v uid="$GATEWAY_UID" '
    BEGIN { updated = 0 }
    /^ORVEX_GATEWAY_UID=/ {
      if (!updated) print "ORVEX_GATEWAY_UID=" uid
      updated = 1
      next
    }
    { print }
    END {
      if (!updated) print "ORVEX_GATEWAY_UID=" uid
    }
  ' "$ENV_FILE" | sudo -n tee "$ENV_FILE.new" >/dev/null
else
  printf 'ORVEX_GATEWAY_UID=%s\n' "$GATEWAY_UID" | sudo -n tee "$ENV_FILE.new" >/dev/null
fi
sudo -n chown root:orvex-mcp "$ENV_FILE.new"
sudo -n chmod 0640 "$ENV_FILE.new"
sudo -n mv -f "$ENV_FILE.new" "$ENV_FILE"

sudo -n install -d -o orvex-mcp -g orvex-mcp -m 0750 /var/lib/orvex-mcp
sudo -n install -d -o orvex-tunnel -g orvex-tunnel -m 0700 /var/lib/orvex-tunnel
sudo -n install -d -o root -g orvex-tunnel -m 0750 /etc/orvex-tunnel
sudo -n install -d -o root -g orvex-mcp-tunnel -m 0750 /etc/orvex-shared

# Generate one shared local credential. The value is never printed or stored in Git.
if ! sudo -n test -s /etc/orvex-shared/internal-key; then
  openssl rand -hex 32 | tr -d '\\r\\n' | sudo -n tee /etc/orvex-shared/internal-key >/dev/null
fi
sudo -n chown root:orvex-mcp-tunnel /etc/orvex-shared/internal-key
sudo -n chmod 0640 /etc/orvex-shared/internal-key

# Move the existing tunnel credentials without printing or changing their values.
LEGACY_TUNNEL_ENV="/etc/orvex-mcp/tunnel.env"
TUNNEL_ENV="/etc/orvex-tunnel/tunnel.env"
if sudo -n test -f "$LEGACY_TUNNEL_ENV"; then
  if ! sudo -n test -f "$TUNNEL_ENV"; then
    sudo -n install -o root -g orvex-tunnel -m 0640 "$LEGACY_TUNNEL_ENV" "$TUNNEL_ENV"
  fi
  sudo -n mv -f "$LEGACY_TUNNEL_ENV" "$BACKUP_DIR/tunnel.env.legacy"
fi
if ! sudo -n test -f "$TUNNEL_ENV"; then
  sudo -n install -o root -g orvex-tunnel -m 0640 /dev/null "$TUNNEL_ENV"
fi

# Preserve existing static MCP headers and add the private Gateway credential reference.
sudo -n awk -v header='X-Orvex-Internal-Key: file:/etc/orvex-shared/internal-key' '
  function trim(value) {
    sub(/^[ \\t]+/, "", value)
    sub(/[ \\t]+$/, "", value)
    return value
  }
  BEGIN { updated = 0 }
  /^MCP_EXTRA_HEADERS=/ {
    value = trim(substr($0, index($0, "=") + 1))
    if (substr(value, 1, 1) == "\\"" && substr(value, length(value), 1) == "\\"") {
      value = substr(value, 2, length(value) - 2)
    }
    count = split(value, entries, ",")
    merged = ""
    found = 0
    for (i = 1; i <= count; i++) {
      item = trim(entries[i])
      name = item
      sub(/:.*/, "", name)
      if (tolower(trim(name)) == "x-orvex-internal-key") {
        item = header
        found = 1
      }
      if (item != "") {
        merged = merged (merged == "" ? "" : ", ") item
      }
    }
    if (!found) {
      merged = merged (merged == "" ? "" : ", ") header
    }
    print "MCP_EXTRA_HEADERS=\\\"" merged "\\\""
    updated = 1
    next
  }
  { print }
  END {
    if (!updated) print "MCP_EXTRA_HEADERS=\\\"" header "\\\""
  }
' "$TUNNEL_ENV" | sudo -n tee "$TUNNEL_ENV.new" >/dev/null
sudo -n chown root:orvex-tunnel "$TUNNEL_ENV.new"
sudo -n chmod 0640 "$TUNNEL_ENV.new"
sudo -n mv -f "$TUNNEL_ENV.new" "$TUNNEL_ENV"

# Stop dependent services before replacing their binaries.
TUNNEL_WAS_ACTIVE=0
if sudo -n systemctl is-active --quiet tunnel-client 2>/dev/null; then
  TUNNEL_WAS_ACTIVE=1
  sudo -n systemctl stop tunnel-client
fi
sudo -n systemctl stop orvex-vps-mcp 2>/dev/null || true
sudo -n systemctl stop orvex-vps-executor 2>/dev/null || true

sudo -n install -o root -g root -m 0755 orvex-vps-mcp /usr/local/bin/orvex-vps-mcp
sudo -n install -o root -g root -m 0755 orvex-vps-executor /usr/local/bin/orvex-vps-executor
sudo -n install -o root -g root -m 0644 orvex-vps-mcp.service /etc/systemd/system/orvex-vps-mcp.service
sudo -n install -o root -g root -m 0644 orvex-vps-executor.service /etc/systemd/system/orvex-vps-executor.service
sudo -n install -o root -g root -m 0644 tunnel-client.service /etc/systemd/system/tunnel-client.service
sudo -n systemctl daemon-reload

sudo -n systemctl enable --now orvex-vps-executor
sudo -n systemctl is-active --quiet orvex-vps-executor
sudo -n test -S /run/orvex-admin-executor/control.sock

# Verify the intended secret and Unix-socket boundaries with both service identities.
if ! sudo -n -u orvex-mcp test -r /etc/orvex-shared/internal-key; then
  printf 'Gateway user cannot read the internal MCP credential.\\n' >&2
  exit 1
fi
if ! sudo -n -u orvex-tunnel test -r /etc/orvex-shared/internal-key; then
  printf 'Tunnel user cannot read the internal MCP credential.\\n' >&2
  exit 1
fi
if ! sudo -n -u orvex-mcp test -w /run/orvex-admin-executor/control.sock; then
  printf 'Gateway user cannot access the Executor socket.\n' >&2
  exit 1
fi
if sudo -n -u orvex-tunnel test -w /run/orvex-admin-executor/control.sock; then
  printf 'Security check failed: Tunnel user can access the Executor socket.\n' >&2
  exit 1
fi

sudo -n systemctl enable --now orvex-vps-mcp
sudo -n systemctl is-active --quiet orvex-vps-mcp

if [[ "$TUNNEL_WAS_ACTIVE" == "1" ]]; then
  sudo -n systemctl start tunnel-client
fi

if ! curl --fail --silent --show-error --retry 8 --retry-connrefused --retry-delay 1 \
  http://127.0.0.1:8787/health/live; then
  sudo -n systemctl status orvex-vps-executor orvex-vps-mcp --no-pager || true
  printf '\nPrevious service files and binaries are backed up at %s.\n' "$BACKUP_DIR" >&2
  exit 1
fi

printf '\nORVEX VPS Admin Control Plane services are active.\n'
printf 'Gateway: 127.0.0.1:8787 (loopback only).\n'
printf 'Executor: root service via /run/orvex-admin-executor/control.sock.\n'
printf 'Gateway UID verified by Executor: %s.\n' "$GATEWAY_UID"
printf 'MCP tool: exec_command (root authority).\n'
printf 'Previous binaries and service files backup: %s\n' "$BACKUP_DIR"
printf 'Tunnel client credentials remain separate; no runtime key was created or changed.\n'
