# ORVEX Product Concept — Modular Overlay Above Pelican

> Status: directional concept recorded; first slice and surface selected for planning; integration contract proposed, not approved
>
> Last updated: 2026-12-20
>
> Decision owner: project owner

## 1. Decision status

On 2026-12-20 the project owner confirmed the directional positioning:

> **ORVEX is a modular operations overlay above Pelican. It complements Pelican instead of replacing or copying it.**

This document records the ongoing direction and decisions. It does **not** approve a specific module implementation, a Pelican integration contract, an interface design or a release. The earlier standalone browser application was removed in Draft PR #22 and is not the basis for this concept.

Selected for planning on 2026-12-20:

- First module/vertical slice: **fleet health + alerts + incident timeline**.
- First operator surface: **thin web UI** limited to the selected modules with deep links to Pelican.

Still pending before implementation:

1. Approval of the proposed [Pelican integration contract](PELICAN_INTEGRATION_CONTRACT.md): supported Pelican versions, read-only authentication, polling, server mapping, identity boundary and write boundaries.
2. Explicit approval to begin implementation after the contract is approved.

No feature development should start until the integration boundary and first slice scope are approved.

## 2. Product boundary

| Area | Owner | Notes |
|---|---|---|
| Server lifecycle (create, start, stop, restart) | Pelican | ORVEX may request approved actions through Pelican later; it must not become a second lifecycle panel. |
| Server console | Pelican | No ORVEX console clone. Deep-link to Pelican for raw console work. |
| Files, configuration and plugin management | Pelican | No ORVEX file manager, editor or plugin installer. |
| Server backups and restores | Pelican | ORVEX's own PostgreSQL backup tooling is infrastructure for ORVEX, not a Minecraft server backup product. |
| Base users, servers and roles | Pelican | ORVEX must not create a duplicate user/server administration panel without a separate decision. |
| Cross-server fleet health, alerts and summaries | ORVEX (planned module) | Combines Pelican state with Paper telemetry where useful. |
| Game-aware telemetry and player state | ORVEX Paper agent | TPS/MSPT, players, logs and supported Paper operations. |
| Player moderation and moderation audit | ORVEX (existing foundation) | Kick, ban and unban by UUID with explicit results; live-client acceptance remains open. |
| Incident timeline and cross-source audit correlation | ORVEX (planned module) | Connects Pelican lifecycle/user events with Paper game events and logs. |
| Notifications and integrations | ORVEX (planned module) | Telegram, Discord, webhooks and reports after provider/security review. |
| Safe approved operations and automation | ORVEX (planned module) | Uses Pelican API or typed Paper operations; no free-form host shell and no console scraping. |
| C.M.C. assistant | ORVEX (deferred concept) | Placeholder only; no model, permissions or implementation approved. Read-only first if ever pursued. |

ORVEX is not a Minecraft hosting provider, VPS provider, general-purpose remote shell, replacement for in-game permission plugins, or a replacement hosting panel.

## 3. Conceptual architecture

```mermaid
flowchart LR
    Pelican[Pelican panel<br/>lifecycle, console, files, plugins, server backups]
    Modules[ORVEX operator surface<br/>not implemented]
    API[ORVEX Rust API]
    DB[(PostgreSQL)]
    Worker[ORVEX Worker]
    Agent[ORVEX Paper plugin]
    Server[Paper server]

    Modules -->|HTTPS API| API
    API <--> DB
    API <--> Worker
    API -.->|Future API calls| Pelican
    Pelican -.->|Future webhooks| API
    API <-->|Outbound authenticated WebSocket| Agent
    Agent <--> Server
```

### Source-of-truth split

- **Pelican** remains authoritative for hosted server infrastructure and the operations listed in section 2.
- **ORVEX** stores only what its modules need: cross-server game telemetry, module configuration, alerts, incident timeline, action history, audit data and integration state.
- **Paper plugin** remains the source of in-game data and typed game operations, connected through an outbound authenticated WebSocket.

### Current implementation gap

No product integration between ORVEX and Pelican exists today:

- There is no Pelican API client, webhook receiver or server/user mapping in the codebase.
- The `server-control` MCP service on the VPS is agent/VPS administration tooling, not a product integration, and must not be treated as one.
- No replacement operator interface is implemented.
- The retained components are the Rust API, Worker, PostgreSQL schema/migrations, Paper agent protocol and the build/audit pipeline.

## 4. Retained technical foundation

| Component | Keep? | Reason |
|---|---|---|
| Rust API, Worker and PostgreSQL | Keep as foundation | Useful orchestration, persistence, audit and background delivery for overlay modules. Do not expand blindly before module selection. |
| Paper plugin and outbound agent protocol | Keep | Strong differentiator: game-aware data and typed operations without opening an inbound port or exposing remote shell access. |
| Typed moderation and durable command journal | Keep | Existing game-side capability that Pelican does not replace. |
| Existing identity, memberships and roles | Keep for now; decision pending | Useful standalone foundation, but must not duplicate Pelican identity without an explicit decision. |
| Reproducible builds, CI and audit tooling | Keep | Needed regardless of product direction. |
| Old standalone Dashboard | Removed | It duplicated Pelican infrastructure surfaces and had unclear focus. |

## 5. Candidate modules (proposal for selection only)

The priorities below are a proposal to structure the next decision. They are not approved scope.

| Candidate | Proposed order | Problem it addresses | Dependencies / notes |
|---|---|---|---|
| Fleet health, alerts and summaries | First evaluation candidate | Owners with multiple servers lack one cross-server view and actionable notifications for TPS/lag, downtime, player issues and stale backups. | Read-first Pelican API/webhooks + existing Paper telemetry + notification provider. Mostly read-only, good first proof of overlay value. |
| Incident timeline and audit correlation | Pair with fleet health | When something goes wrong, Pelican events, Paper logs, moderation and lifecycle actions are in separate places. | Needs Pelican event access and linking to ORVEX data; benefits from the same integration contract as fleet health. |
| Player moderation | Existing foundation; next game module | Moderation is game-specific and not covered by Pelican. | Already implemented in PR #6; needs live client acceptance and surface decision. |
| Notifications and integrations | Enabler for fleet health | Alerts must reach owners where they already work without duplicating a panel. | Telegram/Discord/webhooks; requires retry, deduplication and delivery visibility. |
| Safe operations and maintenance workflows | Later | Warn players, prepare maintenance, restart with approval, capture context. | Execute through Pelican API or typed Paper operations only; explicit approval and audit required. |
| Access, roles and approval model | Later; decision required | Avoid duplicate accounts/permissions while preserving attribution for ORVEX actions. | Decide Pelican user/role mapping versus lightweight standalone model. |
| C.M.C. assistant | Deferred | Possible natural-language operations assistant. | No implementation before read-only scope, tool allowlist, approval flow and prompt-injection threat model. |

### Explicit non-goals for the overlay

- Console, file manager, plugin installer, server-backup manager or server lifecycle management as ORVEX screens.
- Scraping or automating the Pelican web UI instead of using a supported API/webhook contract.
- Storing Pelican credentials in the Paper plugin or exposing them to players.
- Free-form shell or host command execution through ORVEX.
- Repeating Pelican user/server administration in a second full panel.

## 6. Integration questions to resolve before coding

1. **Pelican compatibility and auth:** which Pelican versions are supported; application API vs server API keys; scopes, rotation and least privilege.
2. **Object mapping:** how an ORVEX server links to a Pelican server UUID; how Pelican users/roles relate to ORVEX accounts, memberships and actions.
3. **Events:** which Pelican webhooks exist, which require polling fallback, event schema/versioning, retry/idempotency and rate limits.
4. **Write boundary:** which actions ORVEX may perform through Pelican API, which stay deep links to Pelican, and how approval/audit works.
5. **Operator surface:** whether modules are exposed through a thin separate UI, a Pelican extension/embed, CLI, chat bot or a combination; no surface is approved yet.
6. **Deployment and trust:** self-hosted beside Pelican vs hosted overlay, secret storage, network boundary, TLS, retention and data ownership.

## 7. Selected first slice — pending contract approval

The project owner selected **fleet health + alerts + incident timeline** as the first slice and a **thin web UI** as the operator surface on 2026-12-20. The integration contract and implementation scope are proposed for approval in [PELICAN_INTEGRATION_CONTRACT.md](PELICAN_INTEGRATION_CONTRACT.md); implementation has not started.

Proposed lowest-risk approach:

1. Connect read-only to Pelican Client API through a dedicated least-privilege Pelican service subuser; poll allowlisted server/resource/activity/backup data rather than using administrative Application API keys or webhooks in the first slice.
2. Map ORVEX Paper-agent servers to Pelican server UUIDs and keep Pelican credentials encrypted server-side, never in the plugin or browser.
3. Build only after approval: fleet health, durable in-app alerts and an incident timeline using normalized Pelican data plus existing Paper telemetry and ORVEX records.
4. Keep **player moderation** as the next independent game-aware module, using the existing implementation after live acceptance.

This is a proposal for approval, not approved scope. No adapter, UI or module code should be written until the owner confirms the integration boundary.
