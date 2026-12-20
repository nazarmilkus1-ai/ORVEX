# ORVEX Product Roadmap

> Status: Active development · Paper-first · Pre-release  
> Last reviewed: 2026-12-20  
> Scope: product, platform, Paper agent, operations and release readiness.

This roadmap records repository evidence, existing implementation work and acceptance gates. It is not a delivery-date commitment. On 2026-12-20 the project owner confirmed the directional concept that ORVEX is a modular operations overlay above Pelican, not a replacement for Pelican; see [PRODUCT_CONCEPT.md](PRODUCT_CONCEPT.md). The owner also selected **fleet health + alerts + incident timeline** as the first slice and a **thin web UI** as the surface for planning. The read-only [Pelican integration contract](PELICAN_INTEGRATION_CONTRACT.md) is proposed but not yet approved; no module or interface implementation has started.

## Product direction — modular overlay on Pelican (directional)

The old standalone browser application was removed in Draft PR #22. The recorded direction is that ORVEX complements Pelican:

- **Pelican stays the source of truth** for server lifecycle, console, files, plugins, configuration, server backups and base user/server management.
- **ORVEX adds cross-server and Paper-aware modules** such as fleet health and alerts, player moderation, incident/audit correlation, notifications and safe approved operations.
- **ORVEX does not clone Pelican** — no second console, file manager, plugin manager, server-backup manager or server lifecycle UI — and does not provide a general-purpose remote shell.

The retained technical foundation includes the Rust API and Worker, PostgreSQL persistence, the outbound Paper plugin agent, and the reproducible build/audit pipeline. No product Pelican adapter or replacement operator interface exists yet; the `server-control` MCP service is agent/VPS tooling, not product integration. The selected first slice and thin UI scope require approval of the proposed Pelican integration contract before coding.

## Status legend

| Status | Meaning |
|---|---|
| Done | Implemented and verified in the merged development line. |
| In review | Implemented in an open pull request; not yet part of main. |
| In progress | Work started, acceptance evidence incomplete. |
| Planned | Product intent; implementation not claimed. |
| Blocked | Waiting for a named dependency or decision. |

## At a glance

| Track | Current state | Next acceptance gate |
|---|---|---|
| Identity and access | Merged in `main` | Release-chain review and regression checks |
| Paper connectivity and telemetry | Merged in `main` | Live acceptance on Paper 26.3 / Java 25 |
| Command operations | Merged in `main` | Retry, timeout, restart and reconnect tests |
| Player moderation | Merged in PR #6; live client kick acceptance open | Live kick/ban/unban test with connected client |
| Reproducible builds and SBOM | Merged in PR #7; runtime license review open | Review exact-head artifacts and dependency policy |
| PostgreSQL backup/restore | In review (open Draft PRs) | External restore drill on isolated recovery host |
| Production deployment and monitoring | In review (open Draft PRs) | Host baseline, TLS, secrets, alerts and rollback |
| SMTP and OAuth | In progress | Real email delivery and OAuth tests |
| Security and legal assurance | In progress | Runtime license review and independent assessment |
| Pelican product integration | Contract proposed; not implemented | Approve the read-only Client API contract, auth/credential scope, polling, mapping and retention |
| Operator surface | Thin web UI selected for planning; not implemented | Approve section 9 of the contract; no console/files/lifecycle/Pelican clone |
| Product expansion | First slice selected for planning: fleet health + alerts + incident timeline | Approve integration contract before any implementation |

## Phase 0 — Stabilize the release foundation

**Goal:** turn the current development and staging implementation into a reproducible, reviewable release candidate.

### 0.1 Release-chain integrity

- [x] Moderation foundation merged into the development line (PR #6).
- [x] Reproducible dependency and container-audit work merged into `main` (PR #7).
- [x] PostgreSQL backup/restore prepared in open Draft PR #8.
- [x] Production hardening and backup safeguards prepared in open Draft PR #16.
- [ ] Review the remaining release stack from `main` through the open backup and deployment Draft PRs.
- [ ] Resolve review feedback and confirm migration ordering.
- [ ] Re-run exact-head CI after every base update or merge.
- [ ] Retire superseded branches only after confirming no unique work is lost.

**Acceptance:** one unambiguous dependency order; reviewed changes against correct bases; Rust, Paper Plugin and Container Build pass on the final candidate SHA; staging passes on that same SHA; no undocumented migration dependency remains.

### 0.2 Paper agent acceptance

- [x] Single-use pairing and server-specific credentials.
- [x] Authenticated outbound WebSocket and connection fencing.
- [x] Heartbeat, server status, players, TPS/MSPT and log ingestion.
- [x] Durable command queue, execution journal and result handling.
- [ ] Run live acceptance on disposable Paper 26.3 / Java 25.
- [ ] Verify kick, ban and unban with a connected Minecraft client.
- [ ] Test restart during command execution, duplicate delivery and reconnect.
- [ ] Verify stale connections cannot overwrite current state.
- [ ] Verify credential revocation blocks reconnects.
- [ ] Document supported Paper range, installation and upgrade steps.

**Acceptance:** a real client can be moderated and the result appears in history; restart/retry/revocation scenarios behave predictably; no operation bypasses account or server authorization.

### 0.3 Build and dependency integrity

- [x] Pin API and Worker runtime and builder base images by digest.
- [x] Generate SPDX SBOMs and runtime audit bundles for API and Worker.
- [x] Add reproducibility and audit parser tests.
- [ ] Review remaining dependency and runtime-package findings.
- [ ] Document a repeatable dependency update policy.
- [ ] Verify image provenance and SBOM attestations from a real release workflow.
- [ ] Document artifact retention and verification.

**Acceptance:** build inputs and artifacts are traceable; unresolved dependency findings have an owner and disposition; no SBOM entry is marked cleared without evidence.

## Phase 1 — Production operations readiness

**Goal:** prove that operators can deploy, observe, back up and recover ORVEX safely.

### 1.1 Deployment and secrets

- [x] Production Compose and preflight contracts prepared in open Draft PR #16.
- [x] File-backed secret handling and private service-network design prepared in open Draft PRs.
- [ ] Verify a real host against the production host checklist.
- [ ] Configure DNS, HTTPS, certificate renewal and firewall policy.
- [ ] Verify image digests and secret ownership/modes on the target host.
- [ ] Exercise deployment, upgrade and rollback with disposable production-like data.
- [ ] Document host sizing, disk requirements and network egress.

**Acceptance:** deployment starts only after preflight; database and internal metrics are not public; rollback does not destroy persistent data.

### 1.2 Backup, restore and disaster recovery

- [x] Encrypted PostgreSQL backup/restore and retention checks prepared in open Draft PR #8.
- [x] Backup failure notification service contract prepared in open Draft PRs.
- [x] Backup freshness watchdog and systemd timer contract prepared in open Draft PRs.
- [ ] Configure a protected notification endpoint and test delivery.
- [ ] Install backup and freshness timers on the approved host.
- [ ] Configure independent monitoring for host/timer failure.
- [ ] Perform an external restore drill on a separate isolated host.
- [ ] Measure and publish achieved RPO and RTO.
- [ ] Test recovery of database, encryption keys and required configuration.
- [ ] Document incident roles, recovery sequence and post-restore validation.

**Acceptance:** off-host backup is readable; a separate host restores a selected snapshot into an empty database; restored app passes integrity and read-only smoke tests; RPO/RTO are measured.

### 1.3 Monitoring and incident response

- [x] Prometheus, Grafana and Alertmanager configuration contracts.
- [x] Backup failure and stale-backup alert paths in the deployment branch.
- [ ] Run the complete monitoring stack in staging.
- [ ] Test delivery to a real Alertmanager receiver.
- [ ] Verify alerts for API availability, database health, queue depth, worker failures, backup freshness, disk pressure and TLS expiry.
- [ ] Define log retention, redaction and access policy.
- [ ] Write runbooks for database outage, credential compromise, failed deployment and backup recovery.
- [ ] Perform a controlled alert-to-resolution exercise.

**Acceptance:** critical alerts reach an external receiver; each alert has an owner, severity and actionable runbook; monitoring failure is visible through an independent path.

### 1.4 External providers

- [ ] Verify SMTP delivery, TLS validation, sender identity and bounce handling.
- [ ] Document SPF, DKIM and DMARC configuration.
- [ ] Complete browser-based OAuth flows for every enabled provider.
- [ ] Verify state, nonce, PKCE, callback allowlists and replay protection.
- [ ] Verify account linking and unlinking.
- [ ] Add provider outage and retry tests.

**Acceptance:** real verification/recovery emails arrive; OAuth login and account linking pass flow tests; provider secrets never enter source control or client applications.

### 1.5 Security and legal assurance

- [x] Password hashing, session rotation, TOTP and recovery codes.
- [x] Account/server-scoped authorization and audit for supported operations.
- [x] Rate limits and bounded command handling.
- [ ] Complete Debian runtime package license review for API and Worker.
- [ ] Validate notice obligations and SPDX expressions with evidence.
- [ ] Complete an independent security assessment.
- [ ] Triage findings, fix blockers and repeat affected tests.
- [ ] Review privacy, data retention, deletion and incident disclosure.

**Acceptance:** no critical/high security finding is accepted without a documented decision; third-party license conclusions are evidence-based; reviews are not described as complete before sign-off.

## Phase 2 — Pelican-overlay modules (provisional)

**Goal:** deliver the selected first module and thin operator surface above Pelican after the Pelican integration contract is approved, without duplicating Pelican infrastructure surfaces. The first slice is selected for planning; implementation is not approved yet.

The repository ships no operator interface. Pelican remains authoritative for lifecycle, console, files, plugins, configuration, server backups and base user/server management. Raw operations should link to Pelican; ORVEX must not scrape the Pelican UI or store Pelican credentials in the Paper plugin.

### 2.1 Pelican integration contract (proposed, approval required)

- [ ] Approve the proposed [read-only Client API contract](PELICAN_INTEGRATION_CONTRACT.md): dedicated Pelican read-only service subuser with `activity.read` and `backup.read`, Client API key encrypted server-side, no Application API key by default.
- [ ] Verify the supported Pelican version range and endpoint/field compatibility against the target panel.
- [ ] Approve server UUID mapping and allowlisted field extraction; no raw payload, SFTP, variable, allocation or IP storage.
- [ ] Approve polling cadence, retry/backoff, activity deduplication, staleness semantics and retention.
- [x] Select operator surface: thin web UI for planning only; not implemented.
- [ ] Approve keeping ORVEX identity/memberships/roles standalone for the first slice, with Pelican user/role mapping deferred.
- [ ] Approve the write boundary: ORVEX-local configuration and alert acknowledgement only; zero Pelican writes in the first slice.
- [ ] Approve in-app alerts only for the first slice and defer webhook receivers and external notification providers.
- [ ] Record trust boundary, SSRF controls, secret storage, self-hosted/hosted model and data ownership in an approved contract and threat model.

**Acceptance:** an approved boundary document and threat model exist before adapter code; the contract does not duplicate Pelican state or expose broader credentials than the selected module needs.

### 2.2 Fleet health, alerts and incident timeline (selected first slice — contract approval pending)

- [ ] Multi-server overview combining Pelican server state with Paper agent health.
- [ ] TPS/MSPT, memory, players, connection freshness and backup-freshness signals where available.
- [ ] Labels/groups and operator notes for servers owned by the same team.
- [ ] Durable in-app alerts for the first slice; Telegram, Discord, email or webhooks only after provider and delivery approval.
- [ ] Maintenance state, explicit source freshness and planned maintenance context.
- [ ] Safe connection diagnostics and Paper agent compatibility checks.
- [ ] Guided first-server integration and mapping after the contract is approved.
- [ ] Incident timeline correlating normalized Pelican activity with Paper telemetry, moderation and ORVEX state transitions.
- [ ] Thin web UI limited to sign-in, fleet, server health, alerts, timeline and integration settings with deep links to Pelican.

**Acceptance:** an owner can distinguish healthy, degraded, offline, disconnected and stale state across servers in one approved surface; alerts contain source context and do not claim unsupported certainty; setup errors offer safe next steps; no excluded Pelican operation is duplicated.

### 2.3 Moderation and player operations (existing foundation)

- [x] Kick, ban and unban implementation merged in PR #6.
- [ ] Complete live Paper client acceptance.
- [ ] Searchable moderation history and filters.
- [ ] UUID-first player identity views and name history where available.
- [ ] Reason templates and staff attribution.
- [ ] Clear handling for bans managed by external plugins.
- [ ] Define appeal workflow requirements before implementation.

**Acceptance:** every action records actor, target UUID, server, reason, time and outcome; failed or externally overridden actions are visible; no surface claims success before server confirmation.

### 2.4 Incident timeline and audit correlation

- [x] Live log ingestion and permission-checked history.
- [ ] Correlate Pelican lifecycle/user events with Paper logs, command, moderation and connection history.
- [ ] Filters by server, time, severity and source.
- [ ] Export with explicit time range and permission checks.
- [ ] Retention and deletion controls.
- [ ] Diagnostics bundles that redact tokens, secrets and sensitive player data.
- [ ] Request IDs and trace correlation in operator-facing errors.

**Acceptance:** operators investigate incidents across Pelican and Paper context without unrestricted host access; exports follow permissions and retention; sensitive values are excluded by default.

### 2.5 Access and approval model (decision required)

- [x] Multiple account memberships and owner-managed roles.
- [x] API-enforced permission checks.
- [x] Staff invitation and membership foundations.
- [ ] Decide whether ORVEX identity/roles remain standalone, map to Pelican users/roles, or both; avoid duplicate account administration without justification.
- [ ] Review permission coverage for every new operation and publish a permission matrix.
- [ ] Add role preview, safe editing, invitation expiry/resend/revocation and staff activity views after the surface is approved.
- [ ] Prevent removal of the last owner.
- [ ] Define explicit approval and audit requirements for disruptive actions requested through Pelican or the Paper agent.

**Acceptance:** owners delegate without sharing credentials; staff cannot cross account boundaries; identity is not duplicated unless explicitly approved; sensitive changes are auditable.

## Phase 3 — Automation and ecosystem

**Goal:** reduce repetitive work while preserving explicit authorization and auditability.

### 3.1 Operational automation

- [ ] Route infrastructure actions only through an approved Pelican API contract or typed Paper operations; no panel scraping or second console.
- [ ] Design scheduled and event-triggered workflows.
- [ ] Define approval requirements for disruptive actions.
- [ ] Add dry-run/preview for supported bulk operations.
- [ ] Define idempotency, concurrency limits and cancellation.
- [ ] Add execution history and per-step outcomes.
- [ ] Add per-account quotas and abuse controls.

**Acceptance:** automation stays within explicit permissions; disruptive actions follow approval policy; every run is traceable and safely retryable.

### 3.2 Notifications and integrations

- [ ] Evaluate Telegram and Discord notifications after provider/security review.
- [ ] Define event subscriptions and per-channel preferences.
- [ ] Add retries, deduplication and delivery-failure visibility.
- [ ] Evaluate a documented public API and scoped API tokens.
- [ ] Evaluate signed webhooks with replay protection and delivery logs.

**Acceptance:** integrations use scoped credentials; failures do not silently lose important events; users can revoke integrations and inspect delivery history.

### 3.3 C.M.C. — future AI-assisted server operations

**Status: concept only.** C.M.C. (`c.m.c.`) is an unapproved placeholder name for a possible AI assistant connected to a Minecraft server. Its interaction model, permissions, requirements and implementation are not designed or committed.

- [ ] Define supported read-only information sources.
- [ ] Define a permission model separate from ordinary chat.
- [ ] Require explicit approval for state-changing actions.
- [ ] Restrict tools to allowlisted typed operations; no arbitrary host shell.
- [ ] Add audit records, limits, cancellation and emergency disable.
- [ ] Threat-model prompt injection through chat, logs, player names and plugin output.
- [ ] Prototype on a disposable Paper server before product commitment.

**Acceptance:** AI access never exceeds the user's permissions; untrusted server text cannot authorize execution; state-changing actions follow approval; owners can inspect and revoke access.

### 3.4 Platform scope

- [ ] Stabilize and document Paper integration first.
- [ ] Collect operator feedback before selecting another platform.
- [ ] Evaluate each platform for protocol compatibility, security boundaries and maintenance cost.
- [ ] Keep platform-specific behavior behind explicit adapters.

**Acceptance:** no additional platform is announced as supported before it passes its own staging and acceptance suite.

## Phase 4 — Scale, resilience and ecosystem maturity

**Goal:** support larger fleets without weakening tenant isolation.

- [ ] Load-test API, WebSocket connections, event ingestion and command queues.
- [ ] Establish tested capacity limits and publish sizing guidance.
- [ ] Add queue backpressure and overload behavior.
- [ ] Test database connection exhaustion and recovery.
- [ ] Review partitioning and retention for high-volume telemetry.
- [ ] Define SLOs for API availability, event delay and command completion.
- [ ] Test rolling upgrades and plugin/API protocol compatibility.
- [ ] Define deprecation policy for APIs, protocol messages and plugin versions.
- [ ] Run periodic restore, incident and credential-rotation exercises.

**Acceptance:** capacity and failure behavior are measured; protocol upgrades have a compatibility window; recovery objectives have repeatable test evidence.

## Public production release gates

A phase is not complete because most checkboxes are marked. A public production release requires all applicable gates:

1. **Code:** reviewed release chain, migration order and exact-head CI.
2. **Integration:** Paper 26.3 / Java 25 staging and live-client acceptance.
3. **Operations:** host baseline, HTTPS, secrets, monitoring, alert delivery and rollback.
4. **Recovery:** off-site backup and successful external restore with measured RPO/RTO.
5. **Providers:** real SMTP and enabled OAuth flows pass acceptance.
6. **Security:** independent assessment findings triaged and blockers closed.
7. **Legal:** runtime package and dependency obligations reviewed and documented.
8. **Release:** provenance verified, release notes and operator documentation ready.

Until these gates are signed off, ORVEX remains pre-release and must not be described as production-ready.

## Current release dependency chain

GitHub state checked on 2026-12-20 (`main` at `aaa90410ce0e1f02f049fff2af7d524312b4341747007f8b33937241930bbfa3`):

| Pull request | Scope | Base | State |
|---|---|---|---|
| [#6](https://github.com/nazarmilkus1-ai/ORVEX/pull/6) | Audited player moderation | main | Merged 2026-12-17 |
| [#7](https://github.com/nazarmilkus1-ai/ORVEX/pull/7) | Reproducible dependency locks and container audit | main | Merged 2026-12-19 |
| [#13](https://github.com/nazarmilkus1-ai/ORVEX/pull/13) | Owner-triggered PR rebase workflow | main | Merged 2026-12-17 |
| [#8](https://github.com/nazarmilkus1-ai/ORVEX/pull/8) | Encrypted PostgreSQL backup/restore | dependency-lock branch | Open · Draft |
| [#9](https://github.com/nazarmilkus1-ai/ORVEX/pull/9) | Production deployment hardening and secrets | PR #8 branch | Open · Draft |
| [#14](https://github.com/nazarmilkus1-ai/ORVEX/pull/14) | Production hardening, monitoring and release workflow | PR #8 branch | Open · Draft |
| [#15](https://github.com/nazarmilkus1-ai/ORVEX/pull/15) | Backup credentials and libpq service integration | PR #8 branch | Open · Draft |
| [#16](https://github.com/nazarmilkus1-ai/ORVEX/pull/16) | Production hardening with backup safeguards | PR #8 branch | Open · Draft |
| [#12](https://github.com/nazarmilkus1-ai/ORVEX/pull/12) | Paper 26.3 and Java 25 compatibility | PR #9 branch | Open · Draft |
| [#22](https://github.com/nazarmilkus1-ai/ORVEX/pull/22) | Remove old browser application and hand off development | main | Open · Draft |

Open Draft PRs #10 and #11 add private VPS diagnostics and admin tooling; they are outside the ORVEX release path. PR #21 targets the removed browser application and is obsolete relative to PR #22.

PRs #6, #7 and #13 are merged; the remaining stack is unmerged. Do not merge stacked pull requests out of order. Recheck exact heads and CI on GitHub before acting because branch state can change. Passing CI on another head or branch is not acceptance evidence for a later candidate.

## Active acceptance issues

The following GitHub issues turn the highest-priority release gates into independently trackable work:

| Issue | Release gate | Purpose |
|---|---|---|
| [#17 Live Paper acceptance](https://github.com/nazarmilkus1-ai/ORVEX/issues/17) | Integration | Verify pairing, telemetry, moderation and revocation with a real connected client on Paper 26.3 / Java 25. |
| [#18 External PostgreSQL recovery drill](https://github.com/nazarmilkus1-ai/ORVEX/issues/18) | Recovery | Restore an exact encrypted off-host snapshot on a separate isolated host and measure RPO/RTO. |
| [#19 SMTP and OAuth acceptance](https://github.com/nazarmilkus1-ai/ORVEX/issues/19) | Providers | Verify real email delivery and browser-based OAuth flows using dedicated test identities. |
| [#20 Runtime container license review](https://github.com/nazarmilkus1-ai/ORVEX/issues/20) | Legal | Review Debian runtime packages, notice obligations and unresolved SPDX identifiers. |

These issues are open work items, not completed capabilities. Close each only after its acceptance criteria and evidence are recorded.

## How to use this roadmap

- Open an issue for a concrete task with an owner and acceptance criteria.
- Keep implementation in focused pull requests.
- Link each pull request to a roadmap phase and release gate.
- Mark a checkbox only after evidence exists.
- Record blockers and decisions instead of silently changing scope.
- Reassess priorities using operator feedback, security impact and maintenance cost.

---

**Roadmap principle:** secure, verifiable server operations first; automation and expansion after the selected overlay modules are dependable. ORVEX complements Pelican and must not become a second hosting panel.
