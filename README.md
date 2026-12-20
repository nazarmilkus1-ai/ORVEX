<!--
  ORVEX
  A modular operations overlay for Pelican and Minecraft Paper.
-->

<div align="center">

# ORVEX

### A modular operations layer above Pelican.

**A Paper-aware companion for Pelican, not a replacement for it.**

ORVEX is being shaped as a modular overlay that adds cross-server game telemetry, alerts, incident history, moderation and integrations on top of Pelican. Raw server infrastructure operations stay in Pelican. A thin operator surface is selected for planning only; no replacement interface is implemented.

<p>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml"><img alt="Rust CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml"><img alt="Paper Plugin CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/container-build.yml"><img alt="Container Build" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/container-build.yml/badge.svg"></a>
</p>

<p>
  <img alt="Backend" src="https://img.shields.io/badge/backend-Rust-orange?logo=rust">
  <img alt="Database" src="https://img.shields.io/badge/database-PostgreSQL-4169E1?logo=postgresql">
  <img alt="Minecraft" src="https://img.shields.io/badge/platform-Paper-2D2D2D">
  <img alt="License" src="https://img.shields.io/badge/license-proprietary-8B5CF6">
</p>

[Product overview](#-product-overview) · [Current state](#-project-status) · [Capabilities](#-capabilities) · [Architecture](#-architecture) · [Development](#-local-development) · [Security](#-security) · [Roadmap](#-roadmap)

</div>

> [!WARNING]
> **Active development. Not production-ready.**
>
> ORVEX has a working development and disposable staging foundation for its Rust API, Worker, PostgreSQL database and Paper plugin. The old standalone browser application is removed in Draft PR #22. The recorded product direction is a modular overlay above Pelican ([product concept](docs/PRODUCT_CONCEPT.md)); fleet health + alerts + incident timeline and a thin web UI are selected for planning only. The read-only [Pelican integration contract](docs/PELICAN_INTEGRATION_CONTRACT.md) is proposed and awaits approval; nothing has been implemented. Several release changes remain in open Draft pull requests. External provider setup, operational recovery tests, independent security review, and commercial license review remain incomplete. Do not use this repository as a production operations platform yet.

---

## ✦ Product overview

Minecraft server owners already use a panel such as Pelican for infrastructure work: creating and starting servers, console access, files, plugins, configuration and server backups. ORVEX is intended to sit above that foundation rather than duplicate it.

The recorded direction is a modular operations overlay:

- **Pelican stays the source of truth** for server lifecycle, console, files, plugins, configuration, server backups and base user/server management.
- **ORVEX adds game-aware and cross-server modules** using the Paper agent and future Pelican API/webhook integration.
- **Retained foundation:** Rust API, Worker, PostgreSQL, outbound Paper agent, and typed operations with audit history.
- **No replacement panel:** console, file manager, plugin manager, server-backup UI and server lifecycle UI are not planned as ORVEX screens. Raw operations belong in Pelican.

The repository currently contains the retained backend, Worker, Paper plugin and development/staging tooling. The Pelican product integration and any operator interface are concepts, not implemented features. ORVEX is not a Minecraft hosting provider, a VPS provider, a replacement for Pelican, a general-purpose remote shell, or a replacement for the server's permission plugin.

### Product principles

| Principle | What it means |
|---|---|
| Complement Pelican | ORVEX adds cross-server and in-game capabilities above Pelican instead of copying its screens. |
| Single source of truth | Pelican remains authoritative for server infrastructure operations; ORVEX does not mirror them as a second control panel. |
| Tenant isolation | Every account and server operation is scoped and authorized by the API. |
| Least privilege | Team members receive only the permissions assigned to their role. |
| Outbound connectivity | The Paper plugin initiates its connection. ORVEX does not require an inbound Minecraft-server port for its agent channel. |
| Durable operations | Important commands and events have persistent state, bounded retries, and explicit outcomes. |
| Observable behavior | Server telemetry, operational logs, request tracing, and metrics support diagnosis. |
| Incremental releases | New capabilities are introduced behind tested, reviewable changes after module scope is approved. |

## ✦ Project status

<details>
<summary><strong>Current release and development status</strong></summary>

ORVEX is in active pre-release development. The repository has no production release declared in this README.

| Area | Current status | Notes |
|---|---|---|
| Product direction | Concept recorded; first slice selected for planning | Modular overlay above Pelican; fleet health + alerts + incident timeline and thin web UI selected for planning only. Integration contract proposed, not approved; interface not implemented. |
| Rust API foundation | Implemented | Axum runtime, PostgreSQL pool, migrations, health/readiness and tracing. |
| Identity and sessions | Implemented | Registration, login, password recovery, session rotation and account membership. |
| Authorization | Implemented | Account-scoped membership, roles and permission checks. |
| Paper connection | Implemented | Pairing, server credentials and authenticated WebSocket protocol. |
| Server telemetry | Implemented | Heartbeat, status, players, TPS/MSPT and memory metrics. |
| Logs and command delivery | Implemented | Ingestion, permission checks, durable command journal and result history. |
| Player directory | Implemented | Current online/offline presence and account-scoped records. |
| Player moderation | Merged | PR #6 adds audited kick, ban and unban workflows. Live connected-client acceptance remains open. |
| Reproducible dependencies | Merged | PR #7 adds lock verification, SBOMs and dependency/license evidence. Runtime license review remains open. |
| PostgreSQL backup/restore | In review | Open Draft PRs add encrypted Restic backup and non-destructive restore. |
| Production deployment hardening | In review | Open Draft PRs add production Compose, secrets, TLS and monitoring configuration. |
| External OAuth and SMTP | Configuration pending | Real provider credentials and end-to-end delivery tests are still required. |
| Production operations | Not verified | No production infrastructure or recovery drill has been approved. |
| Independent security review | Pending | Automated tests and focused reviews are not a certification. |

### Open pull requests

The repository still has several open Draft pull requests, including backup/restore, production hardening, Paper 26.3 / Java 25 compatibility, and VPS diagnostics work. Check the [pull request list](https://github.com/nazarmilkus1-ai/ORVEX/pulls) for exact bases and current status before acting. Do not merge stacked pull requests out of order. PR #21 targets the removed browser application and is obsolete relative to PR #22.

### Verification snapshot

The latest recorded full staging verification, before removal of the earlier browser application, exercised a disposable environment with:

- PostgreSQL migrations and API readiness.
- Identity and authorization.
- Paper 1.21.4 startup and plugin pairing.
- Authenticated WebSocket handshake and heartbeat.
- Server status and TPS/MSPT history.
- Log ingestion and permission-checked log history.
- Command queue, execution and result handling.
- Single-use pairing and credential revocation.

The cleaned staging configuration in PR #22 removes the browser proxy and keeps API, Worker, PostgreSQL and Paper verification. This proves the tested CI scenario on its recorded commit. It does not prove production readiness.

Check the workflow badges above and the [Actions page](https://github.com/nazarmilkus1-ai/ORVEX/actions) for current results.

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
- Live server log ingestion and permission-checked API history.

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

The moderation implementation adds:

- Kick online players.
- Ban and unban players by Minecraft UUID.
- Required reasons for kick and ban.
- Permission checks for moderation and moderation history.
- Request and result audit events.
- Durable action journal and replay protection.
- Protection against overwriting bans created by other systems.

A live kick still needs an end-to-end test with a connected Minecraft client.

### Backup and restore — open Draft PRs

The open backup changes add:

- Encrypted Restic repositories.
- PostgreSQL logical backup.
- Daily, weekly and monthly retention.
- Archive verification and repository checks.
- Non-destructive restore into an empty target database.
- A systemd service and timer template.

Production use still requires off-site storage, secure Restic password recovery, encrypted temporary storage, and a restore drill on the target infrastructure.

### Deployment and observability — open Draft PRs

The open deployment changes add:

- Production Docker Compose topology.
- Caddy-managed HTTPS and certificate renewal.
- File-backed Docker secrets.
- Private PostgreSQL and backend network.
- API and Worker health and metrics endpoints.
- Optional Prometheus, Alertmanager and Grafana provisioning.
- Operational monitoring views and alert rules.
- Preflight checks for image digests and secret files.

Real OAuth, SMTP and Alertmanager credentials are not included. The full monitoring runtime and external alert delivery still need verification.

## ✦ Architecture

ORVEX uses a modular backend organized around domain, application, and infrastructure boundaries. PostgreSQL is the persistent source of truth for ORVEX data. The recorded product direction places ORVEX above Pelican: Pelican remains authoritative for hosted server infrastructure, while ORVEX would add cross-server and game-aware modules. The Pelican adapter and operator surface in the diagram are conceptual and not implemented.

```mermaid
flowchart TB
    Pelican[Pelican panel<br/>lifecycle, console, files, plugins, server backups]
    Operator[Operator surface<br/>not implemented] -->|HTTPS REST| API[Rust API]
    API -.->|Future Pelican API calls| Pelican
    Pelican -.->|Future webhooks| API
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
| Paper plugin | Java 21, Paper API, Gradle | Server-side agent and supported game operations. |
| Agent transport | WebSocket over TLS | Authenticated server-to-platform communication. |
| Pelican integration (planned) | Pelican API and webhooks | Read server state/events and request approved infrastructure actions; not implemented. |
| Operator surface (not implemented) | Not selected | Thin module surface with deep links to Pelican for raw operations. |
| CI | GitHub Actions | Tests, builds, dependency verification and staging checks. |
| Deployment | Docker Compose | Development, staging and planned production topology. |

### Repository structure

```text
ORVEX/
├── apps/
│   ├── api/                       # Rust HTTP API and Agent Gateway
│   ├── worker/                    # Background jobs and email delivery
│   └── paper-plugin/              # Paper server integration
├── crates/
│   ├── domain/                    # Domain models and rules
│   ├── application/               # Use cases and ports
│   └── infrastructure-postgres/   # SQLx adapters and migrations
├── deploy/
│   └── staging/                   # Disposable staging environment
├── docs/
│   ├── PRODUCT_CONCEPT.md         # Recorded Pelican-overlay direction (concept only)
│   ├── security/                  # Security and migration notes
│   └── legal/                     # License and dependency evidence
├── scripts/                       # Dependency, notice and container-audit tooling
├── tests/                         # Container-audit parser tests
├── .github/
│   └── workflows/                 # CI pipelines
└── README.md
```

Additional production deployment and backup tooling is introduced by open stacked Draft pull requests. Their presence in those branches does not mean they are deployed or production-approved.

## ✦ Connection lifecycle

1. An owner creates a server entry through `POST /api/v1/servers`.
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
| Java | 21 |
| Gradle | 8.10.2 |
| Minecraft server | Paper 1.21.4 for current integration tests |
| Docker | Docker Engine and Compose plugin for staging |

### 1. Clone the repository

```bash
git clone https://github.com/nazarmilkus1-ai/ORVEX.git
cd ORVEX
```

### 2. Start PostgreSQL

Create a development database and configure the API environment using [apps/api/.env.example](apps/api/.env.example). Set a local database URL, strong development-only signing secrets, TOTP encryption key, and allowed browser origins.

Never reuse development secrets in staging or production.

### 3. Run the API

From the repository root:

```bash
cargo run -p orvex-api
```

The API validates its configuration, connects to PostgreSQL, applies embedded migrations, and starts its HTTP listener.

See [API documentation](apps/api/README.md) for environment variables and endpoint details.

### 4. Run the Worker

Configure [apps/worker/.env.example](apps/worker/.env.example) with the database and SMTP settings.

```bash
cargo run -p orvex-worker
```

A real SMTP relay is required for actual email delivery. Use a test mailbox and disposable credentials during development.

### 5. Build the Paper plugin

```bash
gradle -p apps/paper-plugin clean build
```

Follow [Paper plugin setup](apps/paper-plugin/README.md) to configure a test server and pairing flow.

### 6. Run staging checks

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

The product roadmap lives in **[docs/ROADMAP.md](docs/ROADMAP.md)**.

It records repository evidence, existing implementation work and acceptance gates. The product direction is recorded in **[docs/PRODUCT_CONCEPT.md](docs/PRODUCT_CONCEPT.md)** as a modular overlay above Pelican, but first modules, Pelican integration details and any operator interface remain unapproved. Planned capabilities are clearly separated from implemented work. The roadmap also lists open release pull requests and public production release gates.

## ✦ Documentation

| Document | Description |
|---|---|
| [Product concept](docs/PRODUCT_CONCEPT.md) | Recorded direction: modular operations overlay above Pelican; selected first slice. |
| [Pelican integration contract](docs/PELICAN_INTEGRATION_CONTRACT.md) | Proposed read-first Client API contract for fleet health, alerts and timeline; awaiting approval. |
| [API README](apps/api/README.md) | API setup and configuration. |
| [Worker README](apps/worker/README.md) | Worker setup and SMTP delivery. |
| [Paper plugin README](apps/paper-plugin/README.md) | Plugin build and connection setup. |
| [Staging guide](deploy/staging/README.md) | Disposable staging environment. |
| [AI handoff](docs/AI_HANDOFF.md) | Current project context and operating rules. |
| [Dependency license audit](docs/legal/DEPENDENCY_LICENSE_AUDIT.md) | Application dependency license evidence. |
| [Container image license audit](docs/legal/CONTAINER_IMAGE_LICENSE_AUDIT.md) | Runtime image package audit history. |
| [Third-party notices](docs/legal/THIRD_PARTY_NOTICES.md) | Generated API and Worker notices. |
| [Dependency license inventory](docs/legal/DEPENDENCY_LICENSE_INVENTORY.md) | Generated Cargo and Gradle metadata inventory. |

## ✦ Contributing

Focused feedback, bug reports, and pull requests are welcome.

Before submitting a change:

1. Check the existing issues and open pull requests.
2. Keep the change focused and explain its purpose.
3. Add tests for behavior changes.
4. Preserve account and server tenant isolation.
5. Enforce permissions in the API and protocol, not only in a client.
6. Never commit credentials, private keys, tokens, passwords, or production configuration.
7. Run the relevant formatting, lint, test and build checks.
8. Document operational limitations and migration ordering when applicable.

For changes that affect database migrations, preserve safe migration ordering and document any dependency between changes.

## License and usage

ORVEX is distributed under the **ORVEX Proprietary License**. All rights are reserved by the Copyright Holder, except for the limited permission to run unmodified object-code components described in [LICENSE](LICENSE).

This repository is public and source-visible. Public visibility does not grant permission to copy, modify, redistribute, sublicense, or commercially exploit ORVEX source code. GitHub's platform terms still apply to viewing and forking public repositories. Third-party components remain subject to their own licenses.

Read [LICENSE](LICENSE) before using or distributing any ORVEX component.

Third-party dependency information is maintained in:

- [Third-party notices](docs/legal/THIRD_PARTY_NOTICES.md)
- [Dependency license inventory](docs/legal/DEPENDENCY_LICENSE_INVENTORY.md)
- [Dependency license audit](docs/legal/DEPENDENCY_LICENSE_AUDIT.md)
- [Container image license audit](docs/legal/CONTAINER_IMAGE_LICENSE_AUDIT.md)

Container operating-system packages require separate review. Their presence in an SBOM or notice archive is not, by itself, commercial distribution clearance.

---

<div align="center">

**ORVEX** · Built for server owners who want one place to operate their Paper network.

<sub>Active development · Paper-first · Proprietary license</sub>

</div>
