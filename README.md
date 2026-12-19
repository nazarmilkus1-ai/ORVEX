<!--
  ORVEX
  A server operations platform for Minecraft Paper.
-->

<div align="center">

# ORVEX

### One control plane. Every Paper server.

**A unified operations platform for Minecraft server owners.**

Connect Paper servers to one dashboard. Manage access, inspect live server health, review activity, and deliver approved operations through a secure outbound connection.

<p>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml"><img alt="Rust CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml"><img alt="Dashboard CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml"><img alt="Paper Plugin CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml/badge.svg"></a>
</p>

<p>
  <img alt="Backend" src="https://img.shields.io/badge/backend-Rust-orange?logo=rust">
  <img alt="Dashboard" src="https://img.shields.io/badge/dashboard-React%20%2B%20TypeScript-3178C6?logo=typescript">
  <img alt="Database" src="https://img.shields.io/badge/database-PostgreSQL-4169E1?logo=postgresql">
  <img alt="Minecraft" src="https://img.shields.io/badge/platform-Paper-2D2D2D">
  <img alt="License" src="https://img.shields.io/badge/license-proprietary-8B5CF6">
</p>

[Product overview](#-product-overview) · [Current state](#-project-status) · [Capabilities](#-capabilities) · [Architecture](#-architecture) · [Development](#-local-development) · [Security](#-security) · [Roadmap](#-roadmap)

</div>

> [!WARNING]
> **Active development. Not production-ready.**
>
> ORVEX has a working development and disposable staging foundation. Several major release changes are still open Draft pull requests. External provider setup, operational recovery tests, independent security review, and commercial license review remain incomplete. Do not use this repository as a production hosting panel yet.

---

## ✦ Product overview

Minecraft server owners often need several separate tools for server status, player activity, moderation, team access, logs, and infrastructure operations.

ORVEX is being developed to bring those workflows into one product:

- **One dashboard** for multiple Paper servers.
- **One account** with access to multiple server workspaces.
- **Team access** with owner-managed roles and granular permissions.
- **A dedicated Paper agent** that connects to ORVEX over an authenticated outbound channel.
- **A central API and database** for identity, server state, events, and audit history.
- **A separate Worker** for background processing and email delivery.

ORVEX is a server management and operations platform. It is not a Minecraft hosting provider, a VPS provider, or a replacement for the server's permission plugin.

### Product principles

| Principle | What it means |
|---|---|
| Tenant isolation | Every account and server operation is scoped and authorized by the API. |
| Least privilege | Team members receive only the permissions assigned to their role. |
| Outbound connectivity | The Paper plugin initiates its connection. ORVEX does not require an inbound Minecraft-server port for its agent channel. |
| Durable operations | Important commands and events have persistent state, bounded retries, and explicit outcomes. |
| Observable behavior | Server telemetry, operational logs, request tracing, and metrics support diagnosis. |
| Incremental releases | New capabilities are introduced behind tested, reviewable changes. |

## ✦ Project status

<details>
<summary><strong>Current release and development status</strong></summary>

ORVEX is in active pre-release development. The repository has no production release declared in this README.

| Area | Current status | Notes |
|---|---|---|
| Rust API foundation | Implemented | Axum runtime, PostgreSQL pool, migrations, health/readiness and tracing. |
| Identity and sessions | Implemented | Registration, login, password recovery, session rotation and account membership. |
| Authorization | Implemented | Account-scoped membership, roles and permission checks. |
| Dashboard | Implemented | React/TypeScript application for account and server workflows. |
| Paper connection | Implemented | Pairing, server credentials and authenticated WebSocket protocol. |
| Server telemetry | Implemented | Heartbeat, status, players, TPS/MSPT and memory metrics. |
| Logs and command delivery | Implemented | Ingestion, permission checks, durable command journal and result history. |
| Player directory | Implemented | Current online/offline presence and account-scoped records. |
| Player moderation | Implemented | PR #6 is merged into main. Live kick still needs an end-to-end test with a connected Minecraft client. |
| Reproducible dependencies | In review | PR #7 adds lock verification, SBOMs and dependency/license evidence. |
| PostgreSQL backup/restore | In review | PR #8 adds encrypted Restic backup and non-destructive restore. |
| Production deployment hardening | In review | PR #16 integrates production hardening with backup credential safeguards. |
| External OAuth and SMTP | Configuration pending | Real provider credentials and end-to-end delivery tests are still required. |
| Production operations | Not verified | No production infrastructure or recovery drill has been approved. |
| Independent security review | Pending | Automated tests and focused reviews are not a certification. |

### Open release pull requests

The current release work is intentionally split into a dependent sequence:

| PR | Scope | Base | State |
|---|---|---|---|
| [#6](https://github.com/nazarmilkus1-ai/ORVEX/pull/6) | Audited player moderation | `main` | Merged |
| [#7](https://github.com/nazarmilkus1-ai/ORVEX/pull/7) | Reproducible dependency state and SBOM | `main` | Draft · Open |
| [#8](https://github.com/nazarmilkus1-ai/ORVEX/pull/8) | Encrypted PostgreSQL backup and restore | PR #7 branch | Draft · Open |
| [#16](https://github.com/nazarmilkus1-ai/ORVEX/pull/16) | Production hardening and backup credential safeguards | PR #8 branch | Draft · Open |

**Release sequence:** PR #6 (merged) → PR #7 → PR #8 → PR #16.

PR #8 and PR #16 are stacked on their preceding branches. Their base branches must be updated only after the previous PR is merged and reviewed. Do not merge this chain out of order.

### Verification snapshot

The latest completed full staging verification on PR #16 exercised a disposable environment with:

- PostgreSQL migrations and API readiness.
- Identity and authorization.
- Paper 26.3 build 277 startup and plugin pairing on Java 25.
- Authenticated WebSocket handshake and heartbeat.
- Server status and TPS/MSPT history.
- Log ingestion and permission-checked log history.
- Command queue, execution, result handling, output capture and idempotent redelivery.
- UUID ban/unban and moderation history.
- Single-use pairing and credential revocation.

This proves the tested CI scenario on its recorded commit. It does not prove production readiness.

The latest full staging verification passed on PR #16 commit `5f8f48cda10b8956472b4bf52491e261cb95c9a22b27c81cdb256472fc97d31d`. All four exact-head workflows passed: Rust CI, Paper Plugin CI, Dashboard CI, and Container Build. Container Build completed all 8 jobs, including production Compose and secret-file checks, encrypted PostgreSQL backup/retention/restore, three container image builds with SPDX SBOM/runtime audit bundles, and disposable Paper 26.3 staging with API readiness, migrations, Identity and server lifecycle checks. This verifies the recorded CI scenario, not production readiness. See the [Container Build run](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50502557535).

## ✦ Capabilities

The sections below distinguish functionality already present in the main development line from work that remains in review.

### Identity and account security

- Account registration and login.
- Email verification and password recovery flows.
- Argon2id password hashing.
- Short-lived access tokens and rotating refresh sessions.
- TOTP two-factor authentication and recovery codes.
- OAuth integration code for Google, Discord and Telegram.
- Session management, revocation and security audit events.
- Rate limits for sensitive authentication operations.

External OAuth and SMTP flows require real provider configuration and end-to-end verification.

### Teams and permissions

- One ORVEX identity can belong to multiple accounts.
- Account membership separates access between workspaces.
- Owner role and custom roles.
- Permission checks enforced by the API.
- Team invitations and membership management.
- Audit history for supported administrative operations.

### Paper server connection

- Single-use pairing token with a 10-minute lifetime.
- Server-specific credentials after pairing.
- Authenticated WebSocket connection.
- Heartbeat and connection lifecycle management.
- Connection fencing to prevent an older connection from overwriting a newer one.
- No inbound port requirement for the ORVEX agent connection.

### Server monitoring

- Server online/offline state.
- Player count and capacity.
- Online player directory.
- JVM memory information.
- TPS and MSPT telemetry.
- Historical telemetry for supported metrics.
- Live server log ingestion and Dashboard history.

Log collection uses the Paper logging pipeline. Filtering is best-effort and cannot guarantee that every third-party plugin message is free of sensitive information.

### Remote command operations

- Permission-checked command queue.
- Durable command IDs and local Paper journal.
- Duplicate-delivery protection for recorded IDs.
- Explicit execution results.
- Bounded command output: up to 8 KiB and 100 lines.
- Bounded history: up to 500 completed records and seven days.

The plugin is not a remote operating-system shell. ORVEX does not provide unrestricted host command execution or arbitrary host-file access through the Paper agent.

### Player moderation — PR #6, merged

The open moderation change adds:

- Kick online players.
- Ban and unban players by Minecraft UUID.
- Required reasons for kick and ban.
- Permission checks for moderation and moderation history.
- Request and result audit events.
- Durable action journal and replay protection.
- Protection against overwriting bans created by other systems.

A live kick still needs an end-to-end test with a connected Minecraft client. The moderation implementation is already part of main.

### Backup and restore — PR #8, in review

The open backup change adds:

- Encrypted Restic repositories.
- PostgreSQL logical backup.
- Daily, weekly and monthly retention.
- Archive verification and repository checks.
- Non-destructive restore into an empty target database.
- A systemd service and timer template.

Production use still requires off-site storage, secure Restic password recovery, encrypted temporary storage, and a restore drill on the target infrastructure.

### Deployment and observability — PR #16, in review

The open deployment change adds:

- Production Docker Compose topology.
- Caddy-managed HTTPS and certificate renewal.
- File-backed Docker secrets.
- Private PostgreSQL and backend network.
- API and Worker health and metrics endpoints.
- Optional Prometheus, Alertmanager and Grafana.
- Operational dashboard and alert rules.
- Preflight checks for image digests and secret files.

Real OAuth, SMTP and Alertmanager credentials are not included. The full monitoring runtime and external alert delivery still need verification.

## ✦ Architecture

ORVEX uses a modular backend organized around domain, application, and infrastructure boundaries. PostgreSQL is the persistent source of truth. The API enforces authorization for protected operations.

```mermaid
flowchart TB
    Owner[Server owner or staff] --> Web[React Dashboard]
    Web -->|HTTPS REST| API[Rust API]
    API <--> DB[(PostgreSQL)]
    API <--> Queue[Outbox and Inbox]
    Queue <--> Worker[Rust Worker]
    Worker --> SMTP[SMTP provider]
    API <-->|Authenticated WebSocket| Gateway[Agent Gateway]
    Gateway <-->|Outbound TLS connection| Agent[Paper plugin]
    Agent <--> Server[Paper server]
```

### Technology stack

| Component | Technology | Responsibility |
|---|---|---|
| API | Rust, Axum, Tokio, Tower | HTTP API, identity, authorization and server operations. |
| Domain | Rust | Domain models, invariants and business rules. |
| Application | Rust | Use cases and application ports. |
| Persistence | PostgreSQL 17, SQLx | Accounts, sessions, servers, events, metrics and audit data. |
| Worker | Rust | Outbox processing and background delivery. |
| Dashboard | React, TypeScript, Vite | Browser interface for owners and staff. |
| Paper plugin | Java 25, Paper API 26.3, Gradle 9.9.4 | Server-side agent and supported game operations. |
| Agent transport | WebSocket over TLS | Authenticated server-to-platform communication. |
| CI | GitHub Actions | Tests, builds, dependency verification and staging checks. |
| Deployment | Docker Compose | Development, staging and planned production topology. |

### Repository structure

```text
ORVEX/
├── apps/
│   ├── api/                       # Rust HTTP API and Agent Gateway
│   ├── worker/                    # Background jobs and email delivery
│   ├── dashboard/                 # React + TypeScript application
│   └── paper-plugin/              # Paper server integration
├── crates/
│   ├── domain/                    # Domain models and rules
│   ├── application/               # Use cases and ports
│   └── infrastructure-postgres/   # SQLx adapters and migrations
├── deploy/
│   ├── staging/                   # Disposable staging environment
│   ├── production/                # Production deployment templates
│   └── backup/                    # Backup and restore tooling
├── docs/
│   ├── security/                  # Security and migration notes
│   └── legal/                     # License and dependency evidence
├── .github/
│   └── workflows/                 # CI pipelines
└── README.md
```

Some deployment and backup directories are introduced by open stacked pull requests. Their presence in those branches does not mean they are deployed or production-approved.

## ✦ Connection lifecycle

1. An owner creates a server entry in the Dashboard.
2. ORVEX creates a short-lived, single-use pairing token.
3. The operator configures the Paper plugin with the API address and pairing token.
4. The plugin exchanges the token for a server-specific credential.
5. The plugin opens an outbound authenticated WebSocket connection.
6. The API validates the connection and assigns its active connection identity.
7. The plugin sends heartbeat and supported telemetry.
8. Authorized operations travel through the Agent Gateway and return an explicit result.

Use HTTPS and WSS outside localhost development. Keep pairing tokens and server credentials private. Revoke a server credential if the server or its configuration is compromised.

## ✦ Local development

These steps are intended for contributors and local testing. They are not a production installation guide.

### Requirements

| Tool | Version / requirement |
|---|---|
| Rust | Stable toolchain, `rustfmt`, `clippy` |
| PostgreSQL | 17 |
| Node.js | 22 |
| Java | 25 |
| Gradle | 9.9.4 |
| Minecraft server | Paper 26.3 build 277 for current integration tests |
| Docker | Docker Engine and Compose plugin for staging |

### 1. Clone the repository

```bash
git clone https://github.com/nazarmilkus1-ai/ORVEX.git
cd ORVEX
```

### 2. Start PostgreSQL

Create a development database and configure the API environment using [apps/api/.env.example](apps/api/.env.example). Set a local database URL, strong development-only signing secrets, TOTP encryption key, and allowed Dashboard origins.

Never reuse development secrets in staging or production.

### 3. Run the API

From the repository root:

```bash
cargo run -p orvex-api
```

The API validates its configuration, connects to PostgreSQL, applies embedded migrations, and starts its HTTP listener.

See [API documentation](apps/api/README.md) for environment variables and endpoint details.

### 4. Run the Dashboard

```bash
cd apps/dashboard
npm ci
npm run dev
```

Configure `VITE_ORVEX_API_BASE_URL` when the API is not served from the same origin. Add the exact Dashboard origin to `ORVEX_CORS_ALLOWED_ORIGINS`.

Useful checks:

```bash
npm run typecheck
npm run build
npm test
```

See [Dashboard documentation](apps/dashboard/README.md).

### 5. Run the Worker

Configure [apps/worker/.env.example](apps/worker/.env.example) with the database and SMTP settings.

```bash
cargo run -p orvex-worker
```

A real SMTP relay is required for actual email delivery. Use a test mailbox and disposable credentials during development.

### 6. Build the Paper plugin

```bash
gradle -p apps/paper-plugin clean build
```

Follow [Paper plugin setup](apps/paper-plugin/README.md) to configure a test server and pairing flow.

### 7. Run staging checks

The disposable Compose environment and functional smoke scripts are maintained in [deploy/staging](deploy/staging/).

Start with the [staging guide](deploy/staging/README.md). Use disposable credentials and test data only. Do not connect production servers to an unreviewed development instance.

## ✦ Security

Security controls are implemented throughout the API and agent protocol, but ORVEX has not completed an independent security assessment.

### Implemented controls

- Argon2id password hashing.
- Short-lived access tokens and rotating refresh sessions.
- Hashed one-time tokens and server credentials at rest.
- TOTP two-factor authentication and recovery codes.
- Authentication rate limits and session revocation.
- Account- and server-scoped authorization.
- Permission checks enforced by the API.
- Single-use pairing tokens.
- Authenticated WebSocket connections and connection fencing.
- Bounded message and command output handling.
- Audit events for supported administrative actions.
- File-backed secret support in the proposed production deployment configuration.

### Operational security still required

Before any real production deployment:

- Configure HTTPS and WSS with a valid domain and certificate renewal.
- Store secrets outside the repository and restrict file permissions.
- Restrict database, metrics, and administration network access.
- Configure off-site encrypted backups and test restoration.
- Configure SMTP and OAuth providers using real credentials.
- Configure and test alert delivery.
- Review log retention and best-effort sensitive-data filtering.
- Protect release tags and artifact publication permissions.
- Complete independent security and infrastructure reviews.
- Confirm recovery access to encryption keys and backup credentials.

### Reporting a vulnerability

Do not publish credentials, tokens, private server data, or exploitable vulnerability details in a public issue. Use GitHub's private vulnerability reporting if enabled for the repository, or contact the repository owner privately.

## ✦ Roadmap

Priorities are ordered around product reliability before expanding the feature surface.

### Release readiness

- [ ] Complete the PR #7 → #8 → #16 release sequence.
- [ ] Verify a live-player kick with a connected Minecraft client.
- [ ] Finish Debian and Alpine runtime package license mapping.
- [ ] Configure real OAuth and SMTP providers and test their callbacks/delivery.
- [ ] Test Alertmanager delivery to a real HTTPS receiver.
- [ ] Run the full monitoring stack in staging.
- [ ] Configure off-site backup storage and perform a target-infrastructure restore drill.
- [ ] Verify encrypted temporary storage for backup operations.
- [ ] Complete independent security and production operations reviews.
- [ ] Protect release tags and validate image provenance before publishing.

### Product expansion

- [ ] Expand server administration workflows.
- [ ] Add more operational modules with explicit permissions and audit history.
- [ ] Improve diagnostics, event history and recovery visibility.
- [ ] Design a future C.M.C. capability that connects an AI assistant to a server. Its protocol, permissions and user experience are not designed yet.
- [ ] Evaluate additional server platforms only after the Paper workflow is stable.

Roadmap entries are intentions, not promises or claims that implementation has started.

## ✦ Documentation

| Document | Description |
|---|---|
| [API README](apps/api/README.md) | API setup and configuration. |
| [Dashboard README](apps/dashboard/README.md) | Frontend setup and development. |
| [Paper plugin README](apps/paper-plugin/README.md) | Plugin build and connection setup. |
| [Staging guide](deploy/staging/README.md) | Disposable staging environment. |
| [Migration release order](docs/security/MIGRATION_RELEASE_ORDER.md) | Required database migration sequence. |
| [Dependency license audit](docs/legal/DEPENDENCY_LICENSE_AUDIT.md) | Application dependency license evidence. |
| [Container license triage](docs/legal/CONTAINER_IMAGE_LICENSE_TRIAGE.md) | Runtime image package review and unresolved items. |

## ✦ Contributing

Focused feedback, bug reports, and pull requests are welcome.

Before submitting a change:

1. Check the existing issues and open pull requests.
2. Keep the change focused and explain its purpose.
3. Add tests for behavior changes.
4. Preserve account and server tenant isolation.
5. Enforce permissions in the API and protocol, not only in the UI.
6. Never commit credentials, private keys, tokens, passwords, or production configuration.
7. Run the relevant formatting, lint, test and build checks.
8. Document operational limitations and migration ordering when applicable.

For changes that affect database migrations, preserve the release order documented in [MIGRATION_RELEASE_ORDER.md](docs/security/MIGRATION_RELEASE_ORDER.md).

## License and usage

ORVEX is distributed under the **ORVEX Proprietary License**. All rights are reserved by the Copyright Holder, except for the limited permission to run unmodified object-code components described in [LICENSE](LICENSE).

This repository is public and source-visible. Public visibility does not grant permission to copy, modify, redistribute, sublicense, or commercially exploit ORVEX source code. GitHub's platform terms still apply to viewing and forking public repositories. Third-party components remain subject to their own licenses.

Read [LICENSE](LICENSE) before using or distributing any ORVEX component.

Third-party dependency information is maintained in:

- [Third-party notices](docs/legal/THIRD_PARTY_NOTICES.md)
- [Dependency license inventory](docs/legal/DEPENDENCY_LICENSE_INVENTORY.md)
- [Dependency license audit](docs/legal/DEPENDENCY_LICENSE_AUDIT.md)
- [Container image license triage](docs/legal/CONTAINER_IMAGE_LICENSE_TRIAGE.md)

Container operating-system packages require separate review. Their presence in an SBOM or notice archive is not, by itself, commercial distribution clearance.

---

<div align="center">

**ORVEX** · Built for server owners who want one place to operate their Paper network.

<sub>Active development · Paper-first · Proprietary license</sub>

</div>
