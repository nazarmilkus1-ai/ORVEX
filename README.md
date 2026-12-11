<!--
  ORVEX
  A control plane for Minecraft Paper servers.
-->

<div align="center">

# ORVEX

### One control plane. Every Paper server.

Manage connected Minecraft servers from one dashboard. ORVEX combines a Rust API, a web interface, PostgreSQL, and a lightweight Paper plugin.

<p>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml"><img alt="Rust CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml"><img alt="Dashboard CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml/badge.svg"></a>
  <a href="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml"><img alt="Paper Plugin CI" src="https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml/badge.svg"></a>
</p>

[Overview](#-overview) · [Features](#-what-works-today) · [Architecture](#-architecture) · [Quick start](#-quick-start) · [Security](#-security) · [Roadmap](#-roadmap)

</div>

> [!WARNING]
> **Early development. Not production-ready.** Core identity, authorization, server pairing, monitoring, remote commands, and log ingestion are implemented. Deployment hardening, external service configuration, security review, and extended operational testing are still outstanding. Treat this repository as an actively developed project, not as a production hosting panel.

---

## ✦ Overview

Running a Minecraft server often means jumping between a hosting panel, console, monitoring tools, moderation plugins, and team chats.

ORVEX is being built to bring server operations into one place:

- **One dashboard** for multiple Paper servers.
- **One identity system** for owners and staff.
- **Granular access control** with custom roles and permissions.
- **A secure server connection** initiated outbound by the Paper plugin.
- **A modular foundation** for future moderation, backups, automation, and integrations.

ORVEX is a management platform, not a Minecraft hosting provider. It does not currently replace your hosting panel or in-game permission plugin.

## ✦ What works today

| Capability | Implementation |
|---|---|
| Identity | Registration, email verification, password login and recovery, profile preferences |
| Account security | Argon2id, short-lived access tokens, rotating refresh sessions, login throttling, TOTP 2FA |
| Authorization | Account memberships, protected Owner role, custom roles, granular permissions |
| Team management | Invitations, member management, session controls and audit history |
| API | Rust/Axum runtime, PostgreSQL, SQLx migrations, health and readiness endpoints |
| Background processing | PostgreSQL transactional outbox/inbox, worker and SMTP publisher |
| Server pairing | Single-use pairing tokens with a 10-minute expiry and server-specific credentials |
| Agent Gateway | Authenticated WebSocket, protocol handshake, heartbeat and connection fencing |
| Live monitoring | Online players, capacity, JVM memory, uptime, TPS and MSPT reporting |
| Historical metrics | 24-hour and 7-day TPS/MSPT/RAM history |
| Remote commands | Permission-checked command queue, durable deduplication journal, retries and execution outcomes |
| Command feedback | Bounded output capture, up to 8 KiB and 100 lines per command |
| Server logs | Authenticated ingestion, `logs.read` permission, seven-day retention and Dashboard history |
| Live player directory | Account-scoped current presence, `players.read` permission, connection fencing and Dashboard table |
| Dashboard | React/TypeScript interface for accounts, roles, sessions, audit events and server management |
| Localization | Ukrainian, English and Russian |

### Current limits

- The initial integration targets **Paper 1.21.4** and **Java 21**.
- Log capture attaches an INFO-and-higher Log4j2 appender to Paper's root logger. It does not read raw log files or grant host filesystem access.
- Log filtering is best-effort. Third-party plugins can write sensitive data to their own log messages.
- Command output is limited to 8 KiB / 100 lines. Terminal command history is retained for seven days, up to 500 records per server.
- Server logs are retained for seven days, up to 10,000 records per server.
- Backups, file management, plugin installation, world management, economy, player moderation, and scheduled automation are planned, not implemented.
- SMTP delivery and social sign-in require external provider configuration.
- CI results are evidence from automated checks. They are not a substitute for production deployment or a security review.

## ✦ How a server connects

```mermaid
flowchart LR
    Owner[Server owner] --> Dashboard[ORVEX Dashboard]
    Dashboard --> API[ORVEX API]
    API <--> DB[(PostgreSQL)]
    API <--> Gateway[Agent WebSocket Gateway]
    Gateway <-->|Outbound TLS WebSocket| Plugin[ORVEX Paper Plugin]
    Plugin <--> Paper[Paper Server]
```

1. The owner creates a server in the Dashboard.
2. ORVEX issues a single-use pairing token that expires after 10 minutes.
3. The owner configures the Paper plugin with the API URL and pairing token.
4. The plugin exchanges the token for a server-specific credential.
5. The plugin opens an outbound WebSocket connection to the Agent Gateway.
6. The API authenticates the connection and accepts heartbeat, status, player snapshots, log, and supported command messages.

The plugin does not require an inbound port on the Minecraft server for ORVEX connectivity. Use HTTPS/WSS in deployed environments. Plain HTTP is intended for localhost development.

## ✦ Architecture

ORVEX uses a **modular monolith** with Clean Architecture / Ports and Adapters. PostgreSQL is the source of truth. Authorization is enforced by the API, not just by hiding Dashboard controls.

| Layer | Stack |
|---|---|
| Backend | Rust, Axum, Tokio, Tower |
| Data | PostgreSQL 17, SQLx |
| Background jobs | Rust worker, transactional outbox/inbox |
| Dashboard | React, TypeScript, Vite |
| Minecraft integration | Java 21, Paper API, Gradle |
| Agent transport | Authenticated WebSocket over TLS |
| Automation | GitHub Actions |

### Repository layout

```text
ORVEX/
├── apps/
│   ├── api/                     # HTTP API, identity and server endpoints
│   ├── worker/                  # Outbox processing and email delivery
│   ├── dashboard/               # React + TypeScript web application
│   └── paper-plugin/            # Paper server integration
├── crates/
│   ├── domain/                  # Domain models and rules
│   ├── application/              # Use cases and ports
│   └── infrastructure-postgres/ # SQLx adapters and migrations
├── deploy/
│   └── staging/                 # Staging Compose setup and smoke tests
└── .github/
    └── workflows/               # CI pipelines
```

## ✦ Quick start

The repository is under active development. The following commands are for local development, not a production installation.

### Requirements

- Rust stable, including `rustfmt` and `clippy`
- PostgreSQL 17
- Node.js 22
- Java 21
- Gradle 8.10.2
- Paper 1.21.4 for plugin integration testing

### 1. Backend API

Configure the environment from [apps/api/.env.example](apps/api/.env.example). Set a PostgreSQL URL, a strong JWT signing secret, a separate TOTP encryption key, and the allowed browser origins. Keep real secrets out of Git.

From the repository root:

```bash
cargo run -p orvex-api
```

The API validates configuration, connects to PostgreSQL, applies embedded migrations, and starts the HTTP listener.

See [API documentation](apps/api/README.md) for configuration and endpoint details.

### 2. Dashboard

```bash
cd apps/dashboard
npm install
npm run dev
```

If the API runs on a separate origin, configure `VITE_ORVEX_API_BASE_URL` and allow the exact Dashboard origin through `ORVEX_CORS_ALLOWED_ORIGINS`.

Build and check:

```bash
npm run typecheck
npm run build
npm test
```

See [Dashboard documentation](apps/dashboard/README.md).

### 3. Background worker

Configure [apps/worker/.env.example](apps/worker/.env.example) with the database and SMTP relay settings, then run:

```bash
cargo run -p orvex-worker
```

The worker processes email events from the PostgreSQL outbox. A real SMTP provider is required for delivery.

### 4. Paper plugin

Build the plugin:

```bash
gradle -p apps/paper-plugin clean build
```

Follow [Paper plugin setup](apps/paper-plugin/README.md) to configure pairing and connect a test server.

## ✦ Staging

A Docker Compose environment is provided in [deploy/staging](deploy/staging/).

It includes PostgreSQL, the API, Dashboard, and an optional email worker. The staging workflow builds the containers and runs functional checks, including a disposable Paper server integration when the required CI artifacts are available.

Start with [the staging guide](deploy/staging/README.md). Use disposable credentials and test data only.

## ✦ Security

Security is a design requirement, but ORVEX has not completed an independent security review.

Implemented safeguards include:

- Argon2id password hashing.
- Short-lived access JWTs and rotating refresh sessions in HttpOnly cookies.
- Hashed one-time tokens and server credentials at rest.
- TOTP-based two-factor authentication and recovery codes.
- Email- and source-based login throttling.
- Account- and server-scoped authorization.
- Separate credentials for each connected server.
- Single-use pairing tokens with a 10-minute expiry.
- Authenticated WebSocket connections, message-size limits and connection fencing.
- Audit events for supported security and administrative operations.
- No credentials in WebSocket URLs.

Before exposing an instance to real users, operators must configure TLS, secret storage, database backups, network restrictions, SMTP, OAuth provider credentials, monitoring, and deployment hardening.

The Paper plugin is intentionally not a remote host shell. ORVEX does not provide arbitrary operating-system command execution or unrestricted host-file access through the plugin.

For security issues, avoid publishing exploitable details in a public issue. Contact the repository owner privately through GitHub.

## ✦ Roadmap

The next milestones focus on making the existing server-management flow dependable before expanding the product surface:

- [ ] Complete and stabilize end-to-end staging verification.
- [ ] Improve operational visibility, diagnostics, and recovery tooling.
- [ ] Add player moderation workflows with explicit permissions and audit events.
- [ ] Design and implement backup workflows.
- [ ] Expand the module system and integrations.
- [ ] Complete deployment hardening and a security review.

Roadmap priorities may change as implementation and testing progress.

## ✦ Contributing

Feedback, bug reports, and focused pull requests are welcome.

Before submitting a change:

- Check existing issues and project status.
- Keep pull requests focused and include tests for behavior changes.
- Preserve account and server tenant isolation.
- Enforce permissions in the API and plugin protocol, not only in the UI.
- Never commit credentials, tokens, passwords, private server data, or production configuration.
- Run the relevant checks before opening a pull request.

## ✦ Documentation

- [API](apps/api/README.md)
- [Dashboard](apps/dashboard/README.md)
- [Paper plugin](apps/paper-plugin/README.md)
- [Staging deployment](deploy/staging/README.md)

## License

ORVEX is distributed under the **ORVEX Proprietary License**. All rights are reserved by the Copyright Holder, except for the limited permission to run unmodified object-code components described in [LICENSE](LICENSE).

Viewing this public repository does not grant permission to copy, modify, redistribute, or create derivative works from the source code. Third-party components remain subject to their respective licenses.

The Copyright Holder and licensing contact are identified in [LICENSE](LICENSE). The repository is public and source-visible. GitHub's Terms of Service still permit users to view and fork public repositories through GitHub functionality. The proprietary license does not grant broader rights to use, modify, redistribute, or commercially exploit ORVEX.

Third-party dependency notices for the API, Worker, and Dashboard are available in [THIRD_PARTY_NOTICES.md](docs/legal/THIRD_PARTY_NOTICES.md). The Paper plugin carries its third-party notices inside the distributable JAR at `META-INF/ORVEX-THIRD-PARTY-NOTICES.md`. The resolved dependency inventory and its scope limitations are documented in [DEPENDENCY_LICENSE_INVENTORY.md](docs/legal/DEPENDENCY_LICENSE_INVENTORY.md) and [DEPENDENCY_LICENSE_AUDIT.md](docs/legal/DEPENDENCY_LICENSE_AUDIT.md). Container base images and operating-system packages are outside the application dependency notices and require a separate review.
