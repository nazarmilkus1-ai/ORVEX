# ORVEX Paper Plugin

The first Paper-side Agent Protocol v1 implementation.

## Requirements

- Paper 1.21.4
- Java 21
- An ORVEX API endpoint reachable over HTTPS (HTTP is allowed only for localhost development)
- A one-time pairing token generated through the ORVEX API

## Setup

1. Build the plugin with `gradle build`.
2. Copy `build/libs/orvex-paper-plugin-0.1.0.jar` into the Paper server's `plugins` directory.
3. Start the server once, then stop it.
4. Edit `plugins/ORVEX/config.yml`:
   - Set `api-url` to the ORVEX API base URL.
   - Set `pairing-token` to the one-time token created through `POST /api/v1/servers`.
5. Start Paper. The plugin exchanges the pairing token for a server-specific credential, clears the pairing token, and stores the credential in its config.
6. Check the server's connection state and live status through the ORVEX API (`GET /api/v1/servers`). No operator UI is currently included in the repository.

The plugin makes outbound HTTPS and WebSocket connections. No inbound server port is required for ORVEX connectivity.

## Protocol v1 messages

- Plugin → API: `hello`, `heartbeat`, `server.status`, `players.snapshot`, `server.logs`, `player.moderation.ack`, `player.moderation.result`
- API → Plugin: `welcome`, `heartbeat.ack`, `server.status.ack`, `players.snapshot.ack`, `server.logs.ack`, `command.execute`, `player.moderation.execute`
- Plugin → API: `command.ack`, `command.result`

Heartbeat and status snapshots are sent every 15 seconds. A bounded player snapshot is sent after handshake, after player join/quit events, and with the heartbeat cycle. Snapshots contain only Minecraft UUID and current username, are capped at 200 players, and are acknowledged after PostgreSQL persistence. The plugin skips oversized snapshots instead of sending incomplete presence data. The plugin reports online players, max players, JVM memory and process uptime. TPS/MSPT are included in status snapshots. Remote Minecraft commands are dispatched through Bukkit on the server main thread. The plugin captures command-sender feedback and returns it with the result. Output is limited to 8 KiB and 100 lines per command; excess output is truncated before it is stored in the API or the local command journal. This is not a host shell and does not start operating-system processes.

## Live server logs

The plugin attaches a bounded Log4j2 appender to Paper's root logger and sends INFO-and-higher records through the authenticated Agent Protocol WebSocket. It removes the appender when disabled. It does not read `logs/latest.log` or access arbitrary server files.

- Common player-chat line formats and chat logger names are suppressed. IPv4 addresses and common credential-shaped values are masked before transmission.
- Filtering is best-effort. Third-party plugins can write arbitrary text to the server logger, so server logs should be treated as sensitive.
- The in-memory queue holds at most 500 records. Batches contain at most 20 entries, and each message is limited to 512 characters.
- Each record has a stable event UUID. The plugin retains a batch until the API confirms its PostgreSQL commit, then removes acknowledged records. Repeated batches are safe because the API deduplicates event UUIDs per server.
- API responses return the latest 100 records. API retention is seven days and at most 10,000 records per server.

## Command delivery guarantees

- The API retries unacknowledged or unfinished commands while their 60-second execution deadline remains active. Redelivery is rate-limited and uses the original command UUID.
- The plugin persists a command journal in `plugins/ORVEX/command-journal.json`. It writes and syncs a `started` record before dispatching a command, then atomically replaces the journal with the completed result.
- A repeated command UUID never dispatches a second time. The plugin returns the stored result for completed commands.
- If the plugin restarts after recording `started` but before recording a result, it reports an indeterminate outcome and does not replay the command. This avoids duplicate effects when the original execution may already have happened.
- The API marks commands that expire before delivery as `expired`. Commands whose execution result was not received by the deadline become `unknown`, not `failed`.
- The journal is part of the server's persistent data. Include `plugins/ORVEX/command-journal.json` in server backups and do not delete or edit it while commands are pending.

These rules provide at-most-once dispatch per command ID across reconnects and plugin restarts. They intentionally prefer an explicit unknown result over automatically repeating a command whose outcome cannot be established.

The server-specific credential is stored in `plugins/ORVEX/config.yml` and is never logged or placed in the WebSocket URL. Gson and the Adventure plain-text serializer are bundled into the plugin JAR, so Paper does not need to download these runtime libraries during startup. The plugin attempts to restrict the config file to owner read/write on POSIX filesystems. Keep the entire server directory private and back it up securely.

If the credential is revoked through `DELETE /api/v1/servers/{server_id}/agent-credential`, the current connection is closed by the API and the plugin must be paired again with a new token.

## Live player directory
The plugin publishes the current online-player set through `players.snapshot`. Each snapshot has a unique ID and observation timestamp. The API rejects stale or malformed snapshots, fences writes to the active Agent connection, and marks players absent from the newest snapshot offline. Player presence is retained for up to 30 days after the last observation. The plugin does not collect IP addresses, chat, inventory, or player location.
## Player moderation

The plugin supports typed moderation actions from the ORVEX API. It does not translate these operations into console command strings.

- `kick` disconnects a player only when the UUID is online at execution time.
- `ban` and `unban` use Paper's UUID/profile ban list. A ban can be permanent or have an absolute UTC expiry.
- All Bukkit changes run on the Paper main thread.
- The API delivery deadline is five minutes. The plugin rejects an action that arrives after that deadline.
- The plugin persists action IDs and results in `plugins/ORVEX/moderation-journal.json` before and after execution. A repeated completed ID returns its stored result without repeating the action.
- If a restart occurs after the pre-execution marker but before the final result is safely stored, the plugin reports `unknown` and never repeats that action ID.
- The moderation journal is separate from the command journal. Include both files in server backups and do not edit or delete either while actions are pending.

The API requires `players.moderate` for mutations and `moderation.read` for history. The plugin accepts only the authenticated Agent Protocol connection. It does not collect player IP addresses, chat, inventory, or location.
