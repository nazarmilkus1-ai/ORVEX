# ORVEX Product Roadmap

> Status: Active development · Paper-first · Pre-release  
> Last reviewed: 2026-12-20  
> Scope: product, platform, Paper agent, operations and release readiness.

This roadmap records intended direction and acceptance gates. It is not a delivery-date commitment. Status describes repository evidence and open pull requests, not production deployment.

## Product direction

ORVEX is a control plane for owners and staff who operate one or more Minecraft Paper servers. It brings server connectivity, health, player activity, team access, supported operations, audit history and recovery workflows into one product.

ORVEX is not a game-server host, VPS provider, general-purpose remote shell, or replacement for in-game permission plugins.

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
| Identity and access | Done in development line | Release-chain review and regression checks |
| Paper connectivity and telemetry | Done in development line | Live acceptance on Paper 26.3 / Java 25 |
| Command operations | Done in development line | Retry, timeout, restart and reconnect tests |
| Player moderation | In review | Live kick/ban/unban test with connected client |
| Reproducible builds and SBOM | In review | Review exact-head artifacts and dependency policy |
| PostgreSQL backup/restore | In review | External restore drill on isolated recovery host |
| Production deployment and monitoring | In review | Host baseline, TLS, secrets, alerts and rollback |
| SMTP and OAuth | In progress | Real email delivery and browser-based OAuth tests |
| Security and legal assurance | In progress | Runtime license review and independent assessment |
| Product expansion | Planned | Prioritize from operator feedback after stable Paper release |

## Phase 0 — Stabilize the release foundation

**Goal:** turn the current development and staging implementation into a reproducible, reviewable release candidate.

### 0.1 Release-chain integrity

- [x] Moderation foundation merged into the development line (PR #6).
- [x] Reproducible dependency and container-audit work prepared in PR #7.
- [x] PostgreSQL backup/restore built on PR #7 in PR #8.
- [x] Production hardening and backup safeguards integrated in PR #16.
- [ ] Review the complete stacked diff from main through PR #7 → PR #8 → PR #16.
- [ ] Resolve review feedback and confirm migration ordering.
- [ ] Re-run exact-head CI after every base update or merge.
- [ ] Retire superseded branches only after confirming no unique work is lost.

**Acceptance:** one unambiguous dependency order; reviewed changes against correct bases; Rust, Dashboard, Paper Plugin and Container Build pass on the final candidate SHA; staging passes on that same SHA; no undocumented migration dependency remains.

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

- [x] Pin production container base images by digest in the release-hardening branch.
- [x] Generate SPDX SBOMs and runtime audit bundles for API, Worker and Dashboard.
- [x] Add reproducibility and audit parser tests.
- [ ] Review remaining dependency and runtime-package findings.
- [ ] Document a repeatable dependency update policy.
- [ ] Verify image provenance and SBOM attestations from a real release workflow.
- [ ] Document artifact retention and verification.

**Acceptance:** build inputs and artifacts are traceable; unresolved dependency findings have an owner and disposition; no SBOM entry is marked cleared without evidence.

## Phase 1 — Production operations readiness

**Goal:** prove that operators can deploy, observe, back up and recover ORVEX safely.

### 1.1 Deployment and secrets

- [x] Production Compose and preflight contracts added in PR #16.
- [x] File-backed secret handling and private service-network design added.
- [ ] Verify a real host against the production host checklist.
- [ ] Configure DNS, HTTPS, certificate renewal and firewall policy.
- [ ] Verify image digests and secret ownership/modes on the target host.
- [ ] Exercise deployment, upgrade and rollback with disposable production-like data.
- [ ] Document host sizing, disk requirements and network egress.

**Acceptance:** deployment starts only after preflight; database and internal metrics are not public; rollback does not destroy persistent data.

### 1.2 Backup, restore and disaster recovery

- [x] Encrypted PostgreSQL backup/restore and retention checks in CI.
- [x] Backup failure notification service contract.
- [x] Backup freshness watchdog and systemd timer contract.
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

**Acceptance:** real verification/recovery emails arrive; OAuth login and account linking pass browser tests; provider secrets never enter source control or the Dashboard.

### 1.5 Security and legal assurance

- [x] Password hashing, session rotation, TOTP and recovery codes.
- [x] Account/server-scoped authorization and audit for supported operations.
- [x] Rate limits and bounded command handling.
- [ ] Complete Debian runtime package license review.
- [ ] Complete Alpine/NGINX/tzdata runtime package review.
- [ ] Validate notice obligations and SPDX expressions with evidence.
- [ ] Complete an independent security assessment.
- [ ] Triage findings, fix blockers and repeat affected tests.
- [ ] Review privacy, data retention, deletion and incident disclosure.

**Acceptance:** no critical/high security finding is accepted without a documented decision; third-party license conclusions are evidence-based; reviews are not described as complete before sign-off.

## Phase 2 — Stable Paper operations product

**Goal:** make owner and staff workflows coherent and dependable across multiple servers.

### 2.1 Server fleet experience

- [ ] Multi-server overview with connection and health state.
- [ ] Server grouping, labels and operator notes.
- [ ] Server detail views for performance, players, logs and recent actions.
- [ ] Maintenance state and planned maintenance notices.
- [ ] Safe, actionable connection diagnostics.
- [ ] Paper agent compatibility checks.
- [ ] Guided first-server onboarding.

**Acceptance:** an owner connects and identifies multiple servers from one account; disconnected and unhealthy states are distinguishable; setup errors offer safe next steps.

### 2.2 Team administration

- [x] Multiple account memberships and owner-managed roles.
- [x] API-enforced permission checks.
- [x] Staff invitation and membership foundations.
- [ ] Review permission coverage for every new operation.
- [ ] Publish a permission matrix.
- [ ] Add role preview and safe role editing.
- [ ] Add invitation expiry, resend and revocation UX.
- [ ] Add staff activity views and session revocation controls.
- [ ] Prevent removal of the last owner.

**Acceptance:** owners delegate without sharing credentials; staff cannot cross account boundaries; sensitive role and membership changes are auditable.

### 2.3 Moderation and player operations

- [x] Kick, ban and unban implementation in review.
- [ ] Complete live Paper client acceptance.
- [ ] Searchable moderation history and filters.
- [ ] UUID-first player identity views and name history where available.
- [ ] Reason templates and staff attribution.
- [ ] Clear handling for bans managed by external plugins.
- [ ] Define appeal workflow requirements before implementation.

**Acceptance:** every action records actor, target UUID, server, reason, time and outcome; failed or externally overridden actions are visible; UI does not claim success before server confirmation.

### 2.4 Logs, events and diagnostics

- [x] Live log ingestion and permission-checked history.
- [ ] Filters by server, time, severity and source.
- [ ] Correlation across command, moderation and connection history.
- [ ] Export with explicit time range and permission checks.
- [ ] Retention and deletion controls.
- [ ] Diagnostics bundles that redact tokens, secrets and sensitive player data.
- [ ] Request IDs and trace correlation in operator-facing errors.

**Acceptance:** operators investigate incidents without unrestricted host access; exports follow permissions and retention; sensitive values are excluded by default.

## Phase 3 — Automation and ecosystem

**Goal:** reduce repetitive work while preserving explicit authorization and auditability.

### 3.1 Operational automation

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

**Status: concept only.** C.M.C. is a future capability for connecting an AI assistant to a server. Its interaction model and implementation are not designed or committed.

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

GitHub state checked on 2026-12-20:

| Pull request | Scope | Base | State |
|---|---|---|---|
| [#7](https://github.com/nazarmilkus1-ai/ORVEX/pull/7) | Reproducible dependency locks and container audit | main | Open · Draft |
| [#8](https://github.com/nazarmilkus1-ai/ORVEX/pull/8) | Encrypted PostgreSQL backup/restore | PR #7 branch | Open · Draft |
| [#16](https://github.com/nazarmilkus1-ai/ORVEX/pull/16) | Production hardening and backup safeguards | PR #8 branch | Open · Draft |

All four CI workflows passed on PR #16 HEAD 4b41d9a42b76309082b76b643c5a939993e7a97d8945fbef8634ebf8dfc685ee. Container Build completed 8/8 jobs and its disposable Paper staging lifecycle passed. This is CI/staging evidence, not production acceptance or legal clearance.

The PRs remain unmerged. Do not merge out of order. Recheck GitHub before acting because branch state can change.

## Active acceptance issues

The following GitHub issues turn the highest-priority release gates into independently trackable work:

| Issue | Release gate | Purpose |
|---|---|---|
| [#17 Live Paper acceptance](https://github.com/nazarmilkus1-ai/ORVEX/issues/17) | Integration | Verify pairing, telemetry, moderation and revocation with a real connected client on Paper 26.3 / Java 25. |
| [#18 External PostgreSQL recovery drill](https://github.com/nazarmilkus1-ai/ORVEX/issues/18) | Recovery | Restore an exact encrypted off-host snapshot on a separate isolated host and measure RPO/RTO. |
| [#19 SMTP and OAuth acceptance](https://github.com/nazarmilkus1-ai/ORVEX/issues/19) | Providers | Verify real email delivery and browser-based OAuth flows using dedicated test identities. |
| [#20 Runtime container license review](https://github.com/nazarmilkus1-ai/ORVEX/issues/20) | Legal | Review Debian and Alpine runtime packages, notice obligations and unresolved SPDX identifiers. |

These issues are open work items, not completed capabilities. Close each only after its acceptance criteria and evidence are recorded.

## How to use this roadmap

- Open an issue for a concrete task with an owner and acceptance criteria.
- Keep implementation in focused pull requests.
- Link each pull request to a roadmap phase and release gate.
- Mark a checkbox only after evidence exists.
- Record blockers and decisions instead of silently changing scope.
- Reassess priorities using operator feedback, security impact and maintenance cost.

---

**Roadmap principle:** secure, verifiable server operations first; automation and expansion after the core Paper product is dependable.
