# ORVEX VPS MCP

A standalone VPS Admin Control Plane for the Oracle Linux VPS host. It is separate from the ORVEX Paper agent and does not expose the Minecraft console.

## Security boundary

- `orvex-mcp` is the unprivileged Gateway identity and the only service identity allowed to connect to the Executor socket.
- `orvex-tunnel` runs the outbound Secure MCP Tunnel client. It has a separate home directory and credentials file and is not a member of the `orvex-mcp` group.
- The root Executor has no TCP listener. It checks Linux Unix-socket peer credentials against the Gateway UID.
- The Gateway binds only to loopback and requires a per-host secret header. The Tunnel Client reads that key from a protected file and injects it only on outbound MCP requests. The shared key is readable by Gateway and Tunnel identities, but the Tunnel account is not in the Executor socket group. The VPS requires no public inbound MCP port.

The Gateway exposes host diagnostics plus `exec_command`, which forwards requested Linux commands to a separate root Privileged Executor.

- `host_overview`: operating system, kernel, uptime, CPU model/count, 1/5/15-minute load averages, memory and swap totals.
- `disk_usage`: mounted filesystem capacity and free space.
- `network_summary`: per-interface cumulative byte, packet and error counters. It does not return IP or MAC addresses.
- `top_processes`: process names, PIDs, CPU percentage and memory use.

The `exec_command` tool runs a requested non-interactive Bash command with root authority. It has a default 60-second timeout, a 15-minute maximum, bounded stdout/stderr, and process-group termination on timeout. The MCP Gateway runs as `orvex-mcp`; the separate root Executor accepts IPC only from that UID over `/run/orvex-admin-executor/control.sock`. The Tunnel Client runs as a different unprivileged account, `orvex-tunnel`, and is not a member of the Executor socket group.

The official OpenAI Secure MCP Tunnel client forwards requests over an outbound HTTPS connection. The MCP service stays on loopback. No inbound firewall port or public HTTP endpoint is required.

## Build target

The VPS is Oracle Linux 9 ARM64 with GLIBC 2.34. The release workflow cross-compiles for ARM64 on Ubuntu 24.04 with `cargo-zigbuild`, targets GLIBC 2.34, and verifies the binary's architecture and maximum GLIBC requirement before packaging. Do not replace or upgrade the VPS system GLIBC.

## Before installing

**This MCP has root authority.** The `exec_command` tool runs requested Bash commands as Linux root. Treat access to this MCP like root SSH access: a command can change or delete system files, stop services, alter networking, or affect data.

Before installing:
- Confirm you have a working SSH session and a recovery path to the VPS.
- Take an Oracle Cloud boot-volume backup or instance backup before changing services.
- Use a maintenance window. Keep the VPS console/SSH access available.
- Do not open port 8787 to the public internet. The Gateway must stay on `127.0.0.1`; the Tunnel connection is outbound.
- Keep the runtime API key and SSH private key out of ChatGPT, shell history, Git, and logs.

The installer installs the root Executor and Gateway together. It does not install the OpenAI Tunnel Client or create its runtime API key. After installation, verify the tunnel with harmless checks before using commands that modify the host.

## Quick install from Windows

Extract the downloaded GitHub Actions artifact, then extract `orvex-vps-mcp-installer.zip`. Open PowerShell in that folder and run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install-orvex-vps-mcp.ps1 -RemoteHost opc@YOUR_VPS_HOST -SshKeyPath "$env:USERPROFILE\.ssh\YOUR_SSH_KEY"
```

The installer verifies SHA256 on Windows and the VPS, checks ARM64 and GLIBC 2.34 compatibility, installs the Gateway and root Executor services, separates the `orvex-mcp` and `orvex-tunnel` Linux accounts, migrates an existing Tunnel environment file without displaying its values, and checks `/health/live`. It does not install the OpenAI tunnel binary or create credentials. The SSH account must already have non-interactive sudo for the required installation commands.

## Install the MCP Admin Control Plane

Use the included PowerShell/SSH installer. It verifies archive hashes and the Oracle Linux ARM64 target, installs the root Executor and MCP Gateway, creates separate Gateway and Tunnel accounts, generates a per-host internal key, migrates an existing Tunnel credential file, and verifies the Unix-socket access boundary.

Manual one-service installation instructions are intentionally omitted. The Gateway and Executor must be installed together, and the internal Tunnel header must be provisioned with the shared key. The installer ZIP is the supported path for this draft.

Verify locally:

```bash
curl --fail http://127.0.0.1:8787/health/live
```

The health endpoint should return `ok`. The MCP endpoint at `http://127.0.0.1:8787/mcp` rejects requests without the internal Tunnel header.

## Install the official OpenAI tunnel client

Use the official `openai/tunnel-client` release for Linux ARM64. At the time this guide was updated, the latest release is `v0.0.23`. Recheck the official releases page before installing a later version.

```bash
cd /tmp
VERSION=v0.0.23
ASSET="tunnel-client-${VERSION}-linux-arm64.zip"
BASE="https://github.com/openai/tunnel-client/releases/download/${VERSION}"

curl -fL -o "$ASSET" "$BASE/$ASSET"
curl -fL -o SHA256SUMS.txt "$BASE/SHA256SUMS.txt"
grep -F "$ASSET" SHA256SUMS.txt | sha256sum -c -

mkdir -p /tmp/orvex-tunnel-client
python3 -m zipfile -e "$ASSET" /tmp/orvex-tunnel-client
TUNNEL_BIN="$(find /tmp/orvex-tunnel-client -type f -name tunnel-client -print -quit)"
test -n "$TUNNEL_BIN"
sudo install -o root -g root -m 0755 "$TUNNEL_BIN" /usr/local/bin/tunnel-client
/usr/local/bin/tunnel-client help quickstart
```

The release archive and checksum list come from the official [OpenAI tunnel-client releases](https://github.com/openai/tunnel-client/releases).

## Create the tunnel credentials

In the OpenAI Platform Tunnels settings:

1. Create or select a tunnel and copy its complete `tunnel_id`.
2. Create a separate runtime API key with **Tunnels Read** and **Tunnels Use** permissions.
3. Do not use an organization admin key for the long-running VPS daemon.

Create a protected directory and edit the environment file locally on the VPS. Never send the runtime key in ChatGPT or commit it to Git:

```bash
sudo install -d -o root -g orvex-tunnel -m 0750 /etc/orvex-tunnel
sudoedit /etc/orvex-tunnel/tunnel.env
```

Enter these values in the editor:

```dotenv
CONTROL_PLANE_TUNNEL_ID=tunnel_REPLACE_WITH_REAL_ID
CONTROL_PLANE_API_KEY=REPLACE_WITH_RUNTIME_KEY
MCP_SERVER_URL=http://127.0.0.1:8787/mcp

# The installer also adds MCP_EXTRA_HEADERS with a file-backed internal key.
```

Then restrict the file:

```bash
sudo chown root:orvex-tunnel /etc/orvex-tunnel/tunnel.env
sudo chmod 0640 /etc/orvex-tunnel/tunnel.env

# The installer stores the shared key at /etc/orvex-shared/internal-key and adds a file-backed MCP_EXTRA_HEADERS entry.
```

Install and start the tunnel service:

```bash
sudo install -o root -g root -m 0644 tunnel-client.service /etc/systemd/system/tunnel-client.service
sudo systemctl daemon-reload
sudo systemctl enable --now tunnel-client
sudo systemctl status tunnel-client --no-pager
curl --fail http://127.0.0.1:8788/healthz
curl --fail http://127.0.0.1:8788/readyz
```

The client must remain running for MCP discovery and tool calls. To inspect logs, use `sudo journalctl -u tunnel-client -n 100 --no-pager`. Do not paste secrets or full environment-file contents into logs or chat.

## Connect from ChatGPT

In ChatGPT, open the custom MCP connection option available in your interface. Select **Tunnel**, choose the same tunnel, configure the connection, then test `host_overview`. Verify root execution with the harmless command `id -u` through `exec_command`.

## Current limitations

The current implementation exposes `exec_command` with root authority. Typed filesystem, systemd, Docker, package, network, storage, and backup tools are still being implemented. Rust CI, VPS MCP CI, and the full disposable Container Build staging sequence have passed on the current branch head. However, the OpenAI Secure MCP Tunnel has not yet been connected end-to-end to the target Oracle VPS. Treat this as a privileged pre-release build, not a production release. Install only after reviewing the root-access warning and taking a recoverable VPS backup. PR #11 remains a Draft.
