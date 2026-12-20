# ORVEX — Handoff for the primary coding agent

Last updated: 2026-12-20

## Mission and ownership

The user wants the primary implementation and technical decisions for ORVEX to be handled by the coding AI connected through OpenCode, not by ChatGPT. Treat this file as the starting context, then inspect the live repository, GitHub PRs, Notion project pages, staging host, and connected MCP tools before making changes.

Repository: https://github.com/nazarmilkus1-ai/ORVEX  
Default branch: `main`  
Project workspace in Notion: https://app.notion.com/4397a299674c814c88ccf4e46f253d54  
Earlier UX history: https://app.notion.com/4397a299674c81c29a0df223203a30e8

The user rejected the earlier standalone browser application concept and explicitly approved deleting the entire old application, including login and registration pages. Removal is implemented on branch `chore/remove-dashboard-handoff` and tracked as Draft PR #22. The user has since confirmed the directional concept that ORVEX is a **modular operations overlay above Pelican, not a replacement for Pelican**. On 2026-12-20 the user selected **fleet health + alerts + incident timeline** as the first slice and a **thin web UI** as the operator surface for planning. The integration contract is proposed in `docs/PELICAN_INTEGRATION_CONTRACT.md` and awaits explicit approval. Do not rebuild the old Dashboard, clone Pelican or start implementation until the contract is approved. Do not merge PR #22 without the user's approval.

## Product status and direction

ORVEX began as a Paper-first Minecraft server operations/control plane. The old standalone browser application was removed in Draft PR #22. On 2026-12-20 the user confirmed the directional concept recorded in `docs/PRODUCT_CONCEPT.md`:

- **Pelican remains the source of truth** for hosted server lifecycle, console, files, plugins, configuration, server backups and base user/server management.
- **ORVEX is a modular overlay** that adds cross-server and Paper-aware capabilities: fleet health and alerts, player moderation, incident/audit correlation, notifications and safe approved operations.
- **No duplication:** ORVEX must not build its own console, file manager, plugin manager, server-backup manager, lifecycle UI or full duplicate identity panel without a separate decision. Raw operations should deep-link to Pelican.
- **No product Pelican integration exists yet.** No Pelican API client, webhook receiver or server/user mapping is implemented. The VPS `server-control` MCP is agent/VPS tooling, not a product integration.

Product concept is **recorded but not implemented**. The first slice (fleet health + alerts + incident timeline) and thin web UI surface are selected for planning only. The Pelican integration contract is proposed, not approved; no adapter, UI or module code should start until it is approved.

Future feature placeholder: `c.m.c.`, an AI connected to a Minecraft server. No interaction model or implementation has been decided; it is deferred and would need read-only scope, allowlisted tools, explicit approval for changes and a prompt-injection threat model.

## Existing technical architecture

- Rust API: Axum, Tokio, Tower.
- Rust Worker for background processing and email.
- PostgreSQL with SQLx migrations.
- Paper plugin in Java/Gradle.
- Authenticated outbound WebSocket agent protocol.
- Docker Compose for staging and planned production (production stacks remain in open Draft PRs).
- GitHub Actions for Rust, Paper plugin, container build/parser tests, dependency locks and the PR rebase helper.

Implemented backend capabilities include registration/login, email verification and password recovery, sessions and refresh rotation, TOTP 2FA, accounts/memberships, owner-defined roles and permissions, invitations, server pairing, authenticated agent connections, heartbeat, telemetry, player snapshots, logs, durable command queue and execution results. Moderation exists in the release workstream. Verify exact merged state and open PR status before relying on any feature.

Security work includes Argon2id, short-lived access tokens, hashed rotating refresh tokens, TOTP secret encryption, recovery codes, rate limits, account/server authorization, audit events, bounded command handling, hardened containers and encrypted backup/restore work. This is not an independent security certification.

## Live integration: ETERIA

A real ETERIA Paper server was paired successfully with the staging ORVEX API on 2026-12-20.

- Paper 26.3-277, Java 25.0.5.1.
- ORVEX plugin 0.1.0 installed.
- Authenticated WebSocket handshake completed.
- Database showed the server online and metrics persisted every 15 seconds.
- Latest observed telemetry was approximately 20 TPS and low MSPT.
- Logs were ingested.
- No player session or remote command acceptance had yet been verified in the last recorded check.
- Keep the live ETERIA server running. Do not restart it, mutate its world, or run disruptive commands without explicit user approval.

Earlier live staging inspection used `/opt/orvex/source` with `deploy/staging/compose.yml`. The old browser-interface endpoint from earlier notes is retired from the repository; do not assume it still serves a UI. The API readiness endpoint is `/health/ready`. The live stack was not changed during the cleanup, so do not assume the running host matches the cleaned branch. Inspect read-only before changing anything.

The Paper plugin jar SHA-256 at deployment time was `5bf1484a6d073f3629159d205dfddb4a98309452d717599530b3f0fb03d39f5d`. The plugin config contains a server credential. Never print or transmit secrets from config files or environment files.

## OpenCode and MCP access

OpenCode runs on the user's Windows PC. The local MCP endpoint configured for OpenCode is:

`http://127.0.0.1:8787/mcp`

A Windows Scheduled Task named `ORVEX MCP SSH Tunnel` starts the SSH tunnel at login. Supporting scripts are under:

`D:\Projects\ORVEX\ssh-tunnel\`

The tunnel exposes two VPS-local MCP services to OpenCode:

1. `orvex-vps-mcp`: Streamable HTTP, local VPS port 8787, authenticated with an internal header. It provides 5 host/VPS administration tools. The associated executor has privileged/root-level host access.
2. `server-control`: Streamable HTTP, local VPS port 3001, Bearer authentication, 154 Pelican/server-control tools.

The tunnel is intended to be local-only. Do not expose VPS MCP ports publicly. Do not reveal internal auth headers, bearer tokens, private keys, pairing tokens, server credentials, environment values, or config secrets.

OpenCode was also configured with hosted MCP integrations including GitHub, Notion, Supabase, Vercel, Render, Cloudflare, Canva and Sentry. Verify current connection state inside OpenCode rather than assuming every integration is available in every agent session.

Important distinction: MCP access is available to the agent process that actually runs inside the configured OpenCode environment. Another AI product or separate chat does not automatically inherit these connections. Verify the target agent can list and invoke the required MCP tools before assigning it production work.

## Operating rules for the coding agent

1. Read this file, the current README, `docs/ROADMAP.md`, recent Notion decision logs, open GitHub PRs and issues before planning.
2. Keep the user informed with concrete changes, test results and commit/PR links. Avoid vague progress messages.
3. Do not silently redefine the product. Respect the recorded Pelican-overlay boundary and ask the user to approve a module, integration boundary or interface before building it; never clone Pelican surfaces.
4. Preserve useful backend and Paper-agent work until the user explicitly decides to remove it.
5. Never apply destructive changes directly to `main` or the live ETERIA server. Use branches and PRs.
6. Never print secrets. Read only what is required and redact all credentials from output.
7. Require explicit approval before destructive database changes, deleting server data, restarting live services, revoking live credentials, or running disruptive Minecraft commands.
8. For each change, run the relevant tests and report the exact commit SHA and CI status.
9. Update Notion's project center and work log when decisions or project state materially change.
10. Recheck actual GitHub and VPS state. This handoff is a snapshot, not a substitute for live verification.

## Immediate task and current state

The approved removal of the old browser application and its login/registration UI is implemented in Draft PR #22. All workflows, staging Compose, container builds, dependency locks, legal audit scripts, README and deployment docs have been updated for the API/Worker/Paper-only repository. Keep API, Worker, PostgreSQL, Paper plugin and the live ETERIA integration intact. Do not merge PR #22 without explicit user approval.

On 2026-12-20 the directional concept of ORVEX as a modular operations overlay above Pelican was recorded in `docs/PRODUCT_CONCEPT.md`, `README.md`, `docs/ROADMAP.md` and Notion. The user then selected fleet health + alerts + incident timeline as the first slice and a thin web UI as the operator surface for planning. `docs/PELICAN_INTEGRATION_CONTRACT.md` proposes the read-first integration: dedicated Pelican read-only service subuser, Client API key encrypted server-side, polling of allowlisted server/resource/activity/backup data, ORVEX server UUID mapping, existing ORVEX identity for slice 1, in-app alerts only, and zero Pelican writes. This is a documentation-only proposal; no adapter, module or operator interface was added and implementation has not started.

Exact head SHA and CI state are recorded in the project center and work journal on Notion after each push (see the PR and Notion links above).

Next: ask the user to approve or amend `docs/PELICAN_INTEGRATION_CONTRACT.md`. Only after explicit approval begin implementation on a non-production branch; do not deploy or merge without separate approval.