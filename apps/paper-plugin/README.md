# ORVEX Paper Plugin

The first Paper-side Agent Protocol v1 implementation.

## Requirements

- Paper 1.21.4
- Java 21
- An ORVEX API endpoint reachable over HTTPS (HTTP is allowed only for localhost development)
- A one-time pairing token generated from the ORVEX Dashboard

## Setup

1. Build the plugin with `gradle build`.
2. Copy `build/libs/orvex-paper-plugin-0.1.0.jar` into the Paper server's `plugins` directory.
3. Start the server once, then stop it.
4. Edit `plugins/ORVEX/config.yml`:
   - Set `api-url` to the ORVEX API base URL.
   - Set `pairing-token` to the one-time token generated in the Dashboard.
5. Start Paper. The plugin exchanges the pairing token for a server-specific credential, clears the pairing token, and stores the credential in its config.
6. Check the ORVEX Dashboard for the server's connection state and live status.

The plugin makes outbound HTTPS and WebSocket connections. No inbound server port is required for ORVEX connectivity.

## Protocol v1 messages

- Plugin → API: `hello`, `heartbeat`, `server.status`
- API → Plugin: `welcome`, `heartbeat.ack`, `server.status.ack`, `command.execute`
- Plugin → API: `command.ack`, `command.result`

Heartbeat and status snapshots are sent every 15 seconds. The plugin reports online players, max players, JVM memory and process uptime. TPS/MSPT are included in status snapshots. Remote Minecraft commands are dispatched through Bukkit on the server main thread. The plugin reports whether Paper accepted the command for dispatch. This is not a host shell and does not start operating-system processes.

The server-specific credential is stored in `plugins/ORVEX/config.yml` and is never logged or placed in the WebSocket URL. The plugin loads Gson through Paper plugin libraries and attempts to restrict the config file to owner read/write on POSIX filesystems. Keep the entire server directory private and back it up securely.

If the credential is revoked from the Dashboard, the current connection is closed by the API and the plugin must be paired again with a new token.
