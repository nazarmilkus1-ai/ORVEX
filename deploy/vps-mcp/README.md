# ORVEX VPS MCP

This is a separate, read-only diagnostics service for the Oracle Linux VPS host. It is not the Paper plugin agent and does not expose the Minecraft console.

## Security boundary

The first release exposes only three read-only tools:

- `host_overview`: OS, kernel, uptime, CPU model/count, memory and swap totals.
- `disk_usage`: mounted filesystem capacity and free space.
- `top_processes`: process names, PIDs, CPU percentage and memory use.

It does not provide a shell, execute user-supplied commands, read process arguments, inspect environment variables, read arbitrary files, or change services. It runs as the unprivileged `orvex-mcp` account and binds only to `127.0.0.1:8787`.

The service is intended to be reached through OpenAI Secure MCP Tunnel. No inbound VPS port or public HTTP endpoint is required. Run `tunnel-client` as a separate process using a restricted runtime key. Keep that key out of Git, command history, chat messages and logs.

## Build target

The release workflow builds natively for ARM64 inside Oracle Linux 9. This keeps the binary compatible with the VPS system GLIBC 2.34. Do not replace or upgrade the VPS system GLIBC.

The CI artifact contains the binary and this systemd unit. Review the recorded workflow result and artifact checksum before installation.

## Install on Oracle Linux 9

Create a dedicated unprivileged account and install the verified CI artifact:

```bash
sudo useradd --system --home-dir /nonexistent --shell /sbin/nologin orvex-mcp
sudo install -o root -g root -m 0755 orvex-vps-mcp /usr/local/bin/orvex-vps-mcp
sudo install -o root -g root -m 0644 orvex-vps-mcp.service /etc/systemd/system/orvex-vps-mcp.service
sudo systemctl daemon-reload
sudo systemctl enable --now orvex-vps-mcp
sudo systemctl status orvex-vps-mcp --no-pager
```

Verify locally:

```bash
curl --fail http://127.0.0.1:8787/health/live
```

The health endpoint should return `ok`. MCP clients use `http://127.0.0.1:8787/mcp`.

## Secure MCP Tunnel

Create or select a tunnel and a runtime API key in the OpenAI Platform tunnel settings. Use a separate runtime key with only Tunnels Read + Use permissions. Do not use an organization admin key for the long-running VPS daemon.

On the VPS, configure the official `tunnel-client` for the private endpoint `http://127.0.0.1:8787/mcp`. Keep its runtime key in a root-owned environment file or the tunnel client's protected profile, with file mode `0600`. Run `tunnel-client doctor` before starting the long-running client. Follow the current OpenAI tunnel-client onboarding guide for exact CLI options and profile format.

The tunnel is outbound-only. The MCP service remains on loopback. Confirm the tunnel client is healthy and ready before adding the tunnel to a ChatGPT custom MCP app.

## Current limitations

This initial release is read-only. Host service restarts, Docker mutations, shell access, file editing and package management are intentionally not exposed. Those actions require a separate reviewed permission and approval design.
