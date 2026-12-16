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

for command in sha256sum tar getconf sort head sudo systemctl curl id uname useradd install mktemp rm; do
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

if ! id -u orvex-mcp >/dev/null 2>&1; then
  sudo -n useradd --system --home-dir /var/lib/orvex-mcp --shell /sbin/nologin orvex-mcp
fi

sudo -n install -d -o orvex-mcp -g orvex-mcp -m 0750 /var/lib/orvex-mcp
sudo -n install -o root -g root -m 0755 orvex-vps-mcp /usr/local/bin/orvex-vps-mcp
sudo -n install -o root -g root -m 0644 orvex-vps-mcp.service /etc/systemd/system/orvex-vps-mcp.service
sudo -n systemctl daemon-reload
sudo -n systemctl enable orvex-vps-mcp
sudo -n systemctl restart orvex-vps-mcp
sudo -n systemctl is-active --quiet orvex-vps-mcp

if ! curl --fail --silent --show-error --retry 8 --retry-connrefused --retry-delay 1 \
  http://127.0.0.1:8787/health/live; then
  sudo -n systemctl status orvex-vps-mcp --no-pager || true
  exit 1
fi

printf '\nORVEX VPS MCP service is active.\n'
printf 'Listener: 127.0.0.1:8787 (loopback only).\n'
printf 'Tools: host_overview, disk_usage, network_summary, top_processes (read-only).\n'
printf 'Tunnel client: not installed; configure it separately with a scoped runtime key.\n'
