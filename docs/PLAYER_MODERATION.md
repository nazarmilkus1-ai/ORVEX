# Player Moderation Architecture

Status: implementation in progress for Issue #5  
Target: Paper 1.21.4, Java 21, Agent Protocol v1

## Product boundary

The first moderation release supports three explicit operations:

- `kick`: disconnect a currently online player.
- `ban`: prevent a player identified by Minecraft UUID from joining. A ban may be permanent or expire at a supplied UTC timestamp.
- `unban`: remove the ORVEX-managed ban for a Minecraft UUID.

Mute is deferred because its behavior depends on the chat and moderation plugins installed on each server. Reports, appeals, automatic punishments, staff chat, and arbitrary console commands are out of scope.

Moderation actions are structured domain operations. They must never be translated into free-form console command strings.

## Authorization

- Mutations require `players.moderate`.
- History reads require a dedicated `moderation.read` permission.
- The authenticated session supplies actor and account IDs. Client-supplied actor/account IDs are ignored or rejected.
- The API verifies that the server belongs to the active account before every read or write.
- The API performs the permission check even when the Dashboard hides the control.
- Owner protection and live permission resolution remain unchanged.

## API contract

Implemented API routes:

- `POST /api/v1/servers/{server_id}/moderation-actions`
- `GET /api/v1/servers/{server_id}/moderation-actions?limit=...`
- `GET /api/v1/servers/{server_id}/moderation-actions/{action_id}`

Create request fields:

- `action`: `kick`, `ban`, or `unban`.
- `player_uuid`: canonical Minecraft UUID.
- `reason`: required for kick and ban, bounded to 256 Unicode scalar values, control characters rejected. Unban reason is optional but recorded when supplied.
- `expires_at`: optional UTC timestamp for ban only. Omitted means permanent. Must be in the future and no more than 3,650 days ahead. It is invalid for kick and unban.
- Delivery deadline: each action has a separate five-minute `delivery_expires_at`. It is not the ban expiry. Queued actions past this deadline become `expired`; sent/running actions without a result become `unknown`.

The server ID is taken from the route. Actor and account identity are derived from the authenticated session.

## Persistence and audit

A dedicated `moderation_actions` table stores:

- action ID, account ID, server ID, actor user ID;
- target Minecraft UUID and action type;
- reason and optional expiry;
- status, bounded result code/message;
- created, delivery deadline, dispatched, started, and completed timestamps.

The initial queued action and `player.moderation.requested` audit event are inserted in one transaction. The terminal result and `player.moderation.completed` (or `player.moderation.failed`) audit event are persisted atomically. Audit records are retained independently of live player-presence cleanup.

Every query is scoped by both account and server. The API never accepts an account ID as a scope selector.

## Agent Protocol

The API sends a typed `player.moderation.execute` envelope over the authenticated Agent WebSocket. Payload fields include action ID, action type, player UUID, bounded reason, issue timestamp, optional ban expiry, and the delivery deadline.

The plugin returns a receipt acknowledgement separately from the final result. A receipt acknowledgement means only that the plugin accepted the message for processing. It does not mean the action succeeded.

The final result includes the same action ID, a stable result code, and a bounded user-facing message. The API marks success only after the final result is committed to PostgreSQL.

The API fences all messages by the active connection ID. Actions have an expiry deadline and are never sent to a replaced connection.

## Idempotency and reconnect behavior

The Paper plugin persists moderation action IDs in its durable local journal before dispatching the operation. It records the final result after the operation completes.

- A duplicate completed action ID returns the stored result without repeating the operation.
- A duplicate action ID whose prior execution state is uncertain returns `unknown`; it is never executed again.
- An action that expires before dispatch is marked `expired`.
- A transport acknowledgement is not an execution result.
- If the plugin cannot persist the pre-dispatch journal record, it must not perform the action.

The implementation preserves the existing command journal guarantees without conflating command IDs and moderation action IDs. The moderation journal is stored separately in `plugins/ORVEX/moderation-journal.json` and is bounded to 500 records.

## Paper execution

All Bukkit/Paper mutations run on the server main thread.

- Kick succeeds only if the UUID resolves to an online player at execution time.
- Ban and unban use the server's UUID/profile ban APIs, not a player-supplied name or a console command.
- New ORVEX bans do not overwrite an existing ban from another source. Unban removes only entries whose recorded source is `ORVEX`; externally managed bans remain unchanged.
- The plugin validates action type, UUID, reason length, timestamp bounds, and protocol version before scheduling work.
- Temporary bans use an absolute UTC expiry. The plugin must not silently convert an invalid or past expiry into a permanent ban.
- The plugin does not collect or transmit IP addresses, chat, inventory, or player location.

## Dashboard behavior

The server moderation form is visible only with `players.moderate`. Recent history is visible only with `moderation.read`. The Dashboard accepts a UUID, action, reason, and optional ban expiry. Kick and ban require explicit browser confirmation.

Before submitting an action, the Dashboard displays the selected server, player UUID, action, reason, and expiry for explicit confirmation. The Dashboard shows queued, running, succeeded, failed, expired, and unknown states distinctly.

A player leaving the server between selection and execution is handled by the API/plugin result, not assumed to be a successful kick.

## Test requirements

- API: permission denial, account isolation, server isolation, input validation, atomic queue/audit writes, atomic result/audit writes, and action expiry.
- Agent: active-connection fencing, receipt vs result semantics, redelivery, duplicate IDs, stale messages, and reconnect behavior.
- Paper: online kick, offline kick failure, permanent ban, temporary ban, unban, main-thread execution, and duplicate action handling.
- Dashboard: role-based visibility, explicit confirmation, reason validation, and every action state.
- Full Rust, Dashboard, Paper Plugin, and staging Container Build checks must pass before the feature is considered complete. The staging smoke test must exercise the real Paper plugin, including moderation operations.

## Current validation

- Rust CI passed: formatting, strict Clippy, and the full workspace test suite.
- PostgreSQL-backed API integration coverage verifies action creation, permission checks, account isolation, WebSocket delivery, receipt acknowledgement, final result persistence, and audit records.
- Dashboard CI passed.
- Paper Plugin CI passed.
- Container Build passed on the latest PR head. Disposable Compose startup, API/Dashboard readiness, database migrations, identity lifecycle, and the real Paper 1.21.4 integration all passed.
- The latest staging smoke test passed end to end. It issued UUID ban and unban requests through the API, Agent WebSocket, and Paper plugin, verified the local Paper ban list, and checked moderation history.
- A live-player kick is not yet covered by the staging smoke test because it requires a connected test client. Kick behavior remains covered by API validation and plugin-level execution paths, but full live-player verification is outstanding.

## Release boundary

This architecture document does not authorize production deployment. The feature remains behind explicit account permissions and is not enabled by deploying to a live server.
