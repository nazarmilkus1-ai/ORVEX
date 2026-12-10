# ORVEX

**A unified control plane for Minecraft Paper servers.**

ORVEX is an open-source-oriented project in development that aims to give Minecraft server owners one place to connect, monitor, and manage their servers. It combines a web dashboard, a Rust API, PostgreSQL, and a lightweight Paper plugin that connects outbound to the ORVEX backend.

The long-term goal is to make everyday server operations manageable from one dashboard, with granular team permissions, audit history, automation, backups, and optional modules.

> **Project status: early development.** The account and authorization foundation, Agent Protocol v1, Paper pairing, live monitoring, historical metrics, permission-checked remote commands, and bounded live server logs are implemented. Command delivery retries with the same command ID and uses a durable plugin-side journal to prevent duplicate dispatch after reconnects or restarts. Paper command feedback is captured with an 8 KiB / 100-line per-command limit, persisted for seven days (up to 500 terminal records per server), and displayed in the Dashboard. Server logs arrive through the authenticated Agent WebSocket, require the `logs.read` permission, and are retained for seven days (up to 10,000 records per server). CI runs a temporary Paper 1.21.4 server against the API and PostgreSQL. ORVEX is not production-ready; external deployment, SMTP delivery, provider OAuth credentials, and long-running load validation remain outstanding.

[![Rust CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml/badge.svg)](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/rust.yml)
[![Dashboard CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml/badge.svg)](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/dashboard.yml)
[![Paper Plugin CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml/badge.svg)](https://github.com/nazarmilkus1-ai/ORVEX/actions/workflows/paper-plugin.yml)

## Why ORVEX?

Managing a Minecraft server often means switching between a hosting panel, console, plugin tools, moderation utilities, backups, and team communication.

ORVEX is being built around a single account and dashboard:

- Connect multiple Paper servers to one ORVEX account.
- See each server's connection state and current status in one place.
- Give staff members custom roles with explicit permissions.
- Keep an audit trail of administrative and security-sensitive actions.
- Extend the platform with optional modules as the project grows.

ORVEX is designed for server owners and their teams. It is not a Minecraft hosting provider and does not currently replace a hosting panel or the server's existing permission plugins.

## Current implementation

The repository contains working foundations and an initial server-connection vertical slice. The table distinguishes implemented code from functionality that is still planned.

| Area | Current status |
|---|---|
| API runtime | Implemented with Axum, Tokio, configuration validation, health/readiness endpoints, graceful shutdown and request tracing |
| PostgreSQL | Implemented with SQLx migrations, account-scoped data access, transactional outbox/inbox and concurrency controls |
| Accounts and identity | Registration, email verification, password login/recovery, email change, account invitations and profile preferences implemented |
| Authentication security | Argon2id password hashing, short-lived access JWTs, rotating HttpOnly refresh cookies, login throttling, session management and TOTP-based 2FA implemented |
| Social sign-in | Google, Discord and Telegram flows implemented; each provider requires its own deployment credentials and callback configuration |
| Authorization | Account memberships, protected Owner role, custom roles, granular permission catalog and server-side permission checks implemented |
| Audit | Account, member, role, permission and security audit events implemented for the documented operations |
| Background worker | PostgreSQL outbox worker and SMTP email publisher implemented; a real SMTP service still needs configuration |
| Web dashboard | React/TypeScript dashboard with account management, roles, sessions, audit views, server list and pairing-token controls |
| Localization | Dashboard supports Ukrainian, English and Russian |
| Server pairing | Single-use, 10-minute pairing tokens and server-specific credentials implemented |
| Agent Gateway | Authenticated WebSocket connection, protocol handshake, heartbeat, connection fencing, live status snapshots and bounded log ingestion implemented |
| Live server logs | Implemented: WebSocket ingestion, PostgreSQL retention, `logs.read` authorization and Dashboard history refreshed every two seconds |
| Paper plugin | Initial Java 21 plugin for Paper 1.21.4; outbound connection, pairing, heartbeat and status reporting implemented |
| Remote Minecraft commands | Implemented: permission-checked queue, Paper/Bukkit dispatch, durable plugin-side deduplication journal, retry/reconciliation, explicit unknown outcomes and bounded command feedback capture |
| Historical monitoring | Implemented: 24-hour and 7-day TPS/MSPT/RAM history with PostgreSQL aggregation |
| Backups, file manager, plugin manager, worlds, economy and automation | Planned modules, not implemented yet |
| Production deployment | Not configured or validated |

### What the first server connection supports

1. An account owner creates a server in the Dashboard.
2. ORVEX issues a one-time pairing token that expires after 10 minutes.
3. The owner places the token and API URL in the Paper plugin configuration.
4. The plugin exchanges the token for a server-specific credential.
5. The plugin opens an outbound WebSocket connection to the Agent Gateway.
6. The API validates the protocol handshake and accepts heartbeat and server status messages.
7. The Dashboard displays the connection state and available live status fields.
8. Users with the `commands.execute` permission submit Minecraft commands from the monitoring view and follow their execution state.

The initial status snapshot includes online player count, maximum player count, JVM memory information, process uptime, and server version metadata where reported by the plugin. Heartbeat and status snapshots are sent every 15 seconds.

The plugin does not require an inbound port to be opened on the Minecraft server for ORVEX connectivity. Use HTTPS/WSS in deployed environments. Plain HTTP is intended only for localhost development.

### What is not available yet

The current log view captures INFO-and-higher records from the Bukkit server logger. It does not read raw log files or provide host-file access, and filtering of chat-like messages from third-party plugins is best-effort. Player moderation, backups, file operations, plugin installation, world management, and scheduled automation remain planned.

A successful CI build confirms that the code compiles and automated checks pass. It does not prove that a deployed ORVEX environment or a live Paper server integration is operational.

## Product direction

The intended product is a modular server-management platform:

- **Dashboard:** account overview, connected servers, status, configuration and operations.
- **API:** identity, authorization, server resources and application services.
- **Agent Gateway:** persistent authenticated connection between ORVEX and each Paper server.
- **Paper plugin:** server-side integration that reports state and executes explicitly supported operations.
- **Modules:** optional capabilities such as monitoring, moderation, backups, file management, plugin management, worlds, economy and automation.
- **Integrations:** planned Telegram and Discord notifications and team workflows.

Owners will be able to create custom staff roles and grant permissions per operation. Web-panel permissions remain separate from Minecraft permission groups. ORVEX will not silently grant in-game administrator privileges.

## Architecture and technology

| Component | Technology |
|---|---|
| Backend API | Rust, Axum, Tokio |
| Application architecture | Modular monolith, Clean Architecture / Ports and Adapters |
| Database | PostgreSQL |
| Database access | SQLx |
| Background processing | Rust worker, PostgreSQL transactional outbox/inbox |
| Dashboard | React, TypeScript, Vite |
| Minecraft integration | Java 21, Paper API |
| Agent transport | Authenticated WebSocket over TLS in deployed environments |
| API style | Versioned REST API plus Agent WebSocket protocol |
| CI | GitHub Actions |

The backend is structured as a modular monolith rather than a collection of early microservices. PostgreSQL is the source of truth. Account- and server-scoped operations are authorized on the server, and background events use durable database-backed processing.

## Repository structure

```text
ORVEX/
├── apps/
│   ├── api/                    # Axum API and identity/server endpoints
│   ├── worker/                 # Outbox processing and SMTP delivery
│   ├── dashboard/              # React + TypeScript web application
│   └── paper-plugin/           # Java Paper server plugin
├── crates/
│   ├── domain/                 # Domain models and business rules
│   ├── application/             # Use cases and ports
│   └── infrastructure-postgres/ # SQLx adapters and migrations
├── .github/workflows/          # Rust, Dashboard and Paper Plugin CI
└── README.md
```

## Requirements

For the current development components:

- Rust stable toolchain with `rustfmt` and `clippy`.
- PostgreSQL 17 for the Rust integration test workflow and local API development.
- Node.js 22 for Dashboard build and tests.
- Java 21 and Gradle 8.10.2 for the Paper plugin build.
- Paper 1.21.4 for testing the current plugin.

## Development

### Backend

Configure the environment using [apps/api/.env.example](apps/api/.env.example). Supply a PostgreSQL database URL, a strong JWT signing secret, a separate TOTP encryption key, and the required browser origin allowlist. Keep real secrets outside Git.

Run the API from the repository root:

```bash
cargo run -p orvex-api
```

The API validates its configuration, connects to PostgreSQL, applies embedded migrations, and then starts the HTTP listener. See [apps/api/README.md](apps/api/README.md) for the environment variables, endpoint details, cookie model, security controls and operational notes.

### Dashboard

```bash
cd apps/dashboard
npm install
npm run dev
```

Set `VITE_ORVEX_API_BASE_URL` to the API origin when the API is hosted separately. The API must allow the exact Dashboard origin through `ORVEX_CORS_ALLOWED_ORIGINS`.

Build and test:

```bash
npm run typecheck
npm run build
npm test
```

See [apps/dashboard/README.md](apps/dashboard/README.md) for routes and account-management details.

### Background worker

Configure [apps/worker/.env.example](apps/worker/.env.example) with the database connection and SMTP relay settings, then run:

```bash
cargo run -p orvex-worker
```

The worker delivers verification, recovery, invitation and security notification emails from the PostgreSQL outbox. Email delivery will not work until a real SMTP provider is configured.

### Paper plugin

The current plugin targets Paper 1.21.4 and Java 21. Build it with Gradle:

```bash
gradle -p apps/paper-plugin clean build
```

Follow the pairing and installation steps in [apps/paper-plugin/README.md](apps/paper-plugin/README.md). A reachable ORVEX API endpoint is required to complete pairing and connect a server.

### Automated checks

The GitHub Actions workflows run:

- Rust formatting: `cargo fmt --all -- --check`
- Rust linting: `cargo clippy --workspace --all-targets -- -D warnings`
- Rust tests: `cargo test --workspace`
- Dashboard build and TypeScript compilation.
- Paper plugin Gradle build.

## Security model

Security is a core design requirement, but the project has not completed a production security review.

Implemented controls include:

- Argon2id password hashing.
- Short-lived access JWTs and rotating refresh sessions stored in HttpOnly cookies.
- SHA-256 hashes for one-time tokens and server credentials at rest.
- TOTP-based second-factor authentication and one-time recovery codes.
- Email and source-based login throttling.
- Account-scoped authorization and explicit permission checks.
- Separate credentials for each connected server.
- One-time pairing tokens with a 10-minute expiry.
- Authenticated WebSocket connections, message-size limits and connection fencing.
- Audit records for supported security and administrative operations.
- No credentials in WebSocket URLs or application logs.

Operators must still configure TLS termination, secret storage, database backups, network restrictions, SMTP, provider credentials, monitoring and deployment hardening before exposing an instance to real users. Do not use this repository as a production control panel yet.

For security issues, do not publish working exploit details in a public issue. Contact the repository owner privately through GitHub.

## Roadmap

The next engineering milestones are expected to be:

1. Expand server-log coverage and filtering while preserving bounded retention and account-scoped access.
2. Build player lookup and moderation workflows with explicit permissions and audit events.
3. Add real-world operational recovery and load tests for command execution.
4. Add reliable deployment, email delivery, operational monitoring and security review.
5. Expand the module system after the core server-management workflows are stable.

The roadmap may change as implementation and testing reveal new requirements.

## Contributing

ORVEX is being developed in public, and feedback on architecture, usability and feature priorities is welcome.

Before opening a pull request:

- Check the current project status and existing issues.
- Keep changes focused and include tests for behavior changes.
- Preserve account and server tenant isolation.
- Enforce permissions in the API/plugin path, not only by hiding Dashboard controls.
- Never commit API keys, tokens, passwords, private server data or production configuration.
- Run the relevant checks listed above.

The project is intended to become open source, but **a formal license has not been selected yet**. Until a license is added to the repository, do not assume that the code is available for unrestricted reuse, redistribution or modification.

## Documentation

- [API runtime and endpoints](apps/api/README.md)
- [Dashboard setup and features](apps/dashboard/README.md)
- [Paper plugin installation and protocol](apps/paper-plugin/README.md)

## License

Pending. ORVEX is intended to be open source, but the repository does not yet contain a selected license.
