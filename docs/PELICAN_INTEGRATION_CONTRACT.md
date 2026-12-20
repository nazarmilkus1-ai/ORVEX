# Pelican Integration Contract — Proposed First Slice

> Status: **Proposed for owner approval — not approved, not implemented**
>
> Date: 2026-12-20
>
> Applies to: ORVEX modular overlay above Pelican
>
> First module selected for planning: **Fleet health + alerts + incident timeline**
>
> First operator surface selected for planning: **thin web UI**

This proposal defines the smallest read-first integration that can deliver the selected module without duplicating Pelican. It does not authorize code, UI work, webhook changes or Pelican write access until the project owner explicitly approves it.

## 1. Proposed scope

### Included in the first slice

- Per-account connection to a Pelican Panel using the **Client API**, read-only.
- Linking ORVEX Paper-agent servers to Pelican server UUIDs.
- Read-only polling of allowlisted Pelican server metadata, live resources, activity and backup metadata.
- Fleet health view combining Pelican state with existing ORVEX Paper telemetry.
- Durable ORVEX alerts with an in-app alert center.
- Incident timeline combining normalized Pelican activity with existing ORVEX events and Paper telemetry context.
- A thin, separately built module UI limited to sign-in, fleet, server health, alerts, timeline and integration settings.
- Deep links to Pelican for raw server operations.

### Explicitly excluded from the first slice

- Any Pelican write operation: power, console command, websocket console, files, backups creation/restore/delete, users, startup variables, schedules, databases, transfers, reinstallation or settings.
- Pelican webhook configuration or a public webhook receiver.
- Pelican user/role import, OAuth login or identity synchronization.
- Console, file manager, plugin manager, server-backup manager or lifecycle UI.
- Scraping Pelican's web UI.
- External notification delivery through Telegram, Discord, email or outbound webhooks.
- Storing Pelican credentials in the Paper plugin, browser storage or source control.

No feature code or UI should be started until this contract and the decisions in section 10 are approved.

## 2. Verified integration surface

The integration design is based on:

- Read-only inspection of the public `pelican-dev/panel` `main` branch on 2026-12-20 (client API routes, permission checks, resource/activity/backup/webhook controllers and webhook delivery code).
- Read-only API responses available through the `server-control` MCP on 2026-12-20: Client API index, server view, permissions, live resources, activity, backups and Application API server, node and webhook listings.

Observed facts:

- The Client API is served under `/api/client`; servers are addressed by Pelican server UUID.
- Client API server access is granted by server ownership or subuser access. Inside an accessible server:
  - `GET /servers/{server}/activity` requires `activity.read`.
  - `GET /servers/{server}/backups` requires `backup.read`.
  - `GET /servers/{server}/resources` requires server access and returns `current_state`, `is_suspended` and live resource values.
- Pelican Application API keys are panel-wide administrative credentials. They are not the default integration credential for this slice.
- Pelican's default "regular" webhook schema supports configured custom headers but no built-in signed payload verification. The inspected panel currently has zero configured webhooks, so webhook support is deferred.
- The live Client API response currently exposes one server; its current resource state was `offline`, and backup listing returned zero items.

The exact Pelican version running on the target panel has not been verified by this document. Compatibility must be confirmed against the target panel before claiming support or enabling live polling.

## 3. Authentication and credential boundary

### Recommended model: dedicated Pelican read-only service user

For each ORVEX account connecting to Pelican:

1. The Pelican owner creates or designates a dedicated Pelican user for ORVEX.
2. That user is added as a subuser only to the servers ORVEX should observe.
3. The subuser receives only `activity.read` and `backup.read`. No console, file, backup mutation, user, startup, schedule, database or control permission is granted.
4. The Pelican owner creates a Client API key for that dedicated user and provides the Pelican base URL plus that key to ORVEX.

Using the owner's own Client API key is not recommended because it inherits the owner's broader permissions, including power and console access. Using an Application API key is rejected for the default design because it is administrative and panel-wide.

### Operational requirements

- The Client API key is submitted once to the ORVEX API over HTTPS and written as a password-type field.
- The key is encrypted at rest with AES-256-GCM using a dedicated deployment secret separate from the TOTP key and JWT secret.
- The API never returns the key, key fingerprint or raw authorization header. The UI displays only configuration status, base URL and last successful connection time.
- Credentials are never logged, placed in URLs, sent to the browser after submission, or passed to the Paper plugin.
- Disconnecting the integration revokes the stored credential in ORVEX; the owner must also delete/rotate the Pelican Client API key in Pelican if it may have been exposed.
- Credential configuration, replacement, test, mapping changes and disconnect actions are written to the ORVEX account audit stream.

### SSRF and transport controls

Because the base URL is supplied by the user, the backend must enforce:

- `https://` only outside explicit local development mode; no URL userinfo, query or fragment.
- No automatic redirects.
- Block cloud metadata/link-local destinations unconditionally.
- Private-network destinations disabled by default and allowed only by an explicit deployment setting for self-hosted installs that legitimately run Pelican beside ORVEX.
- DNS resolution and connection pinning or equivalent anti-rebinding validation.
- Requests limited to `/api/client/*` read endpoints; bounded response size and timeout.
- Client-side certificates and proxy overrides are not configurable in the first slice.

## 4. Server mapping

- ORVEX continues to create servers through its own pairing flow with the Paper plugin.
- Each ORVEX server can be linked to exactly one Pelican server UUID within an ORVEX account; a Pelican server UUID can be linked to at most one ORVEX server in that account.
- The integration settings screen lists only allowlisted Pelican server fields (UUID, identifier, name, node name, maintenance/suspended/installation/transfer flags, backup feature limit) and lets the owner choose the matching ORVEX server.
- Manual UUID entry may be offered only as a fallback; the UI must preview the allowlisted server name before linking.
- Only allowlisted fields are stored. Raw Pelican responses are discarded; SFTP details, allocations, startup variables, environment values, IP addresses and raw activity properties are never persisted.
- Unlinking stops polling and removes the link, normalized Pelican state and active Pelican-derived alerts for that server; local ORVEX telemetry and history remain.
- Deep links use the Pelican base URL and the Pelican server identifier route only after it is verified against the supported Pelican version. No other Pelican UI page is embedded or scraped.

## 5. Data acquisition and polling

Webhooks are not part of the first slice. Data is collected by the ORVEX Worker using read-only Client API requests.

| Data | Endpoint shape | Default cadence | Persisted fields |
|---|---|---|---|
| Accessible server list | `GET /api/client` | Every 5 minutes and on demand | Allowlisted metadata for linked servers only |
| Live resources | `GET /api/client/servers/{uuid}/resources` | Every 60 seconds, minimum 30 seconds | `current_state`, suspension flag, memory, CPU, disk, uptime and observation time |
| Activity | `GET /api/client/servers/{uuid}/activity` | Every 60 seconds with overlap and ID deduplication | Allowlisted event type, description, safe properties, timestamp, API/poll origin |
| Backups | `GET /api/client/servers/{uuid}/backups` | Every 15 minutes | Latest successful completion time, latest failure state and count only |

Polling behavior:

- One active poll per integration and server; no parallel storms.
- Randomized initial jitter and bounded backoff after errors; no unbounded retries.
- After repeated polling failures, open an integration health alert and mark affected data stale. An API failure must not be displayed as the Minecraft server being offline.
- A `429` response respects Pelican's retry policy; no retry before the server-provided reset.
- Activity responses are deduplicated per server by Pelican activity ID. Raw descriptions and properties are sanitized before storage and never exposed as HTML.
- Activity polling is read-only and does not alter Pelican's activity log.

## 6. Normalized data model (proposed)

Names are indicative and can be adjusted during implementation without changing the contract.

- `pelican_integrations`: account ID, base URL, encrypted API key, non-secret key version, enabled flag, last probe time, last successful poll time, sanitized last error, timestamps.
- `pelican_server_links`: account ID, ORVEX server ID, integration ID, Pelican server UUID and identifier, linked metadata, timestamps and uniqueness constraints.
- `pelican_server_snapshots`: latest allowlisted Pelican state and resources per linked server, plus observation and freshness timestamps. Historical Pelican resource samples are not required for the first slice.
- `pelican_activity_events`: normalized and deduplicated Pelican activity entries, indexed by account, server and timestamp, with a defined retention window.
- `pelican_backup_status`: current backup freshness metadata per linked server.
- `fleet_alerts`: deterministic alert key, server or integration target, type, severity, state (`open`, `acknowledged`, `resolved`), opened/last-seen/resolved timestamps, safe context snapshot and acknowledgement actor.
- `fleet_alert_rules`: per-server or per-account local thresholds and backup freshness policy.
- `fleet_timeline` is a query/view over normalized Pelican activity, ORVEX alerts/state transitions, existing moderation records and existing server/agent events, not a second copy of raw logs.

Every row is account-scoped with composite foreign keys or equivalent constraints matching the existing schema style. Database migrations must be additive and tested on a clean database.

Retention proposal:

- Normalized Pelican activity: 30 days, configurable down to 7 days.
- Resolved alerts: 90 days.
- Open/acknowledged alerts: retained until resolved, then covered by the 90-day window.
- Integration configuration changes: account audit retention.
- No raw Pelican API payloads are stored.

## 7. Health model and alert rules

### Fleet status precedence

Each linked ORVEX server displays one combined status with source freshness:

1. **Unknown** — no usable data yet or polling failed from both sides.
2. **Maintenance / Suspended / Installing / Transferring** — explicit Pelican context, shown separately from fault state where appropriate.
3. **Offline** — Pelican reports the server offline or the Paper agent is offline for a linked server.
4. **Stale** — telemetry is older than its freshness bound: Paper heartbeat older than 45 seconds; Pelican sample older than twice the poll interval.
5. **Degraded** — fresh data with a sustained threshold alert or partial source degradation.
6. **Healthy** — both sources are fresh and within thresholds.

The UI must show which source supports each status and how old it is. It must not infer a crash, plugin fault or player-caused lag from a single signal.

### First alert rules

All thresholds are configurable defaults; repeat notifications for the same open alert are suppressed.

| Rule | Trigger | Severity | Notes |
|---|---|---|---|
| Pelican integration failing | Repeated poll/probe errors beyond configured threshold | Warning / Critical after prolonged failure | Does not claim the game server is offline |
| Pelican reports offline | `current_state` is offline while not marked suspended/maintenance | Critical | Owner may mute during planned downtime |
| Paper agent offline or stale | Existing connection state is offline, or heartbeat fresh/stale bound exceeded | Critical / Warning | Uses existing Agent Protocol freshness |
| Low TPS | Paper online and TPS below default 19.0 for three consecutive samples | Warning | Hysteresis before resolving; default threshold configurable |
| High MSPT | Paper online and MSPT above default 50 ms for three consecutive samples | Warning | Hysteresis before resolving; default threshold configurable |
| Stale server backup | Backup policy enabled, Pelican backup feature available, and no successful backup within configured interval | Warning | Off by default until owner configures an expected backup interval; zero backups alone is not a fault |
| Source stale | Pelican sample older than twice poll interval or Paper telemetry stale | Warning | Context indicates which source is stale |

Alert behavior:

- One open alert per `(rule, server)`; transitions are recorded for the timeline.
- Alert context includes server, source, observed value, threshold, observation time and freshness.
- Resolving requires fresh evidence; missing data does not auto-resolve a fault.
- Acknowledging an alert is an ORVEX-local write requiring an explicit permission and is audited. It does not change Pelican and does not mark the underlying condition resolved.
- No external alert delivery in the first slice. The alert center is in-app only until provider setup and outbound delivery are separately approved.

## 8. Proposed API and permissions

Existing ORVEX accounts, memberships and roles remain the identity source for the first slice. No Pelican users, passwords, roles or sessions are imported. The thin UI does not include account/team administration screens.

New permissions, granted to existing Owner roles by a migration and assignable to custom roles:

- `fleet.read` — view fleet health and server health details.
- `alerts.read` — view alerts.
- `alerts.manage` — acknowledge/unacknowledge local alerts.
- `timeline.read` — view the incident timeline.
- `integrations.manage` — configure, test, disconnect and map Pelican integrations.

Proposed API surface, all under the existing authenticated `/api/v1` boundary and account-scoped where applicable:

- `GET /api/v1/integrations/pelican` — configuration status without secrets.
- `PUT /api/v1/integrations/pelican` — set base URL and Client API key (write-only).
- `POST /api/v1/integrations/pelican/test` — read-only probe against Pelican.
- `DELETE /api/v1/integrations/pelican` — disconnect and delete stored credential/link state.
- `POST /api/v1/integrations/pelican/discover` — list allowlisted discoverable Pelican servers after a successful probe.
- `PUT /api/v1/servers/{server_id}/pelican-link` and `DELETE /api/v1/servers/{server_id}/pelican-link` — link/unlink one Pelican UUID.
- `GET /api/v1/fleet` — fleet summary with combined status and freshness.
- `GET /api/v1/servers/{server_id}/health` — source-level health details for one server.
- `GET /api/v1/alerts` — filter by state, severity, server and time with bounded pagination.
- `POST /api/v1/alerts/{alert_id}/ack` and `DELETE /api/v1/alerts/{alert_id}/ack` — local acknowledgement only.
- `GET /api/v1/timeline` — normalized events with server, source, severity, time range and cursor filters.
- `GET/PUT /api/v1/fleet/alert-rules` — bounded local threshold and backup policy configuration.

Requirements:

- Validation and permission checks are enforced server-side.
- Cursor pagination and explicit result limits; no unbounded list/export.
- Stable JSON error envelope; no credentials or internal URLs in errors.
- Every write is audited with actor, account, target and timestamp.
- Integration test endpoints never perform Pelican mutations.
- The API must remain functional if Pelican is unavailable; fleet responses mark Pelican data stale/unavailable rather than failing the whole request.

## 9. Thin web UI boundary

The first UI is a small module surface, not a return of the removed Dashboard:

- Sign-in using existing ORVEX authentication.
- Fleet overview: one row/card per linked server with combined status, source freshness, key Paper metrics and Pelican context.
- Server health detail: Pelican state, Paper telemetry, active alerts and recent timeline for that server.
- Alerts: active/acknowledged/resolved lists, filters and local acknowledgement.
- Timeline: server, source, severity and time filters; bounded pagination.
- Integration settings: Pelican base URL, write-only API key field, test connection, server discovery/mapping, disconnect, alert thresholds and backup policy.

It must not include console, commands, files, plugins, server backups, lifecycle buttons, user administration or embedded Pelican pages. Raw operations use clearly labeled outbound deep links to Pelican. Authentication uses the existing API CORS/refresh-cookie contract; the UI stores no Pelican credentials in browser storage.

## 10. Decisions requested before implementation approval

1. **Pelican auth and read boundary:** approve the dedicated Pelican read-only service subuser + Client API key polling model; reject Application API keys and webhooks for slice 1.
2. **Identity:** approve reusing existing ORVEX identity/memberships/roles for slice 1; defer Pelican user/role mapping.
3. **Notifications:** approve in-app alerts only for slice 1; require separate approval and provider verification before external delivery.
4. **Surface scope:** approve the thin web UI pages in section 9 with no Pelican operations and no restoration of the old Dashboard.
5. **Write boundary:** approve ORVEX-local writes only (integration, mapping, rules, acknowledgement); zero Pelican writes.

## 11. Acceptance criteria and delivery order

After approval, implementation should proceed in reviewable stages on a non-production branch:

1. **Contract ratification:** update this document status and record the approved decisions.
2. **Schema and Pelican read client:** encrypted credential storage, allowlisted client, SSRF controls, polling Worker with backoff/rate-limit handling, mock-server tests and no live mutations.
3. **API and alert engine:** permissions, fleet/health/alerts/timeline/integration endpoints, deterministic rule tests, account isolation tests, clean-database migration tests.
4. **Thin UI:** sign-in, fleet, server health, alerts, timeline and integration settings; no excluded screens; browser storage contains no Pelican secret.
5. **Staging acceptance:** disposable Pelican read-only fixture plus an approved read-only connection check against the real panel; verify combined status, timeline correlation, alert lifecycle, staleness behavior, disconnect cleanup and audit records. No production deployment and no Pelican writes during acceptance without explicit approval.
6. **Documentation and legal:** update README, API docs, operator runbook, privacy/retention notes and dependency notices for any new packages.

Acceptance is not satisfied by unit tests alone: staging must show fresh and stale sources, a failed Pelican poll that does not claim game-server offline, an alert opening and resolving with evidence, deduplicated Pelican activity in the timeline, no stored raw variable/IP/SFTP values, and an audit trail for configuration and acknowledgement writes.

## 12. Open questions for later modules

- Whether Pelican identities/roles should be mapped in a later access-module decision, and whether ORVEX should remain standalone for identity.
- Webhook receiver design with secret header/HMAC verification, replay protection and direct reachability requirements.
- External notification channels and provider-specific setup.
- Safe approved infrastructure actions via Pelican API and their approval/audit model.
- Hosted vs self-hosted deployment and trust model.
