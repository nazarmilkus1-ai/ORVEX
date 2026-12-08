# ORVEX

Open-source platform for managing Minecraft Paper servers through a unified web dashboard and a secure server agent.

## Project status

ORVEX is in active foundation engineering. The repository already contains a Rust API runtime, PostgreSQL persistence, account identity and authorization, background event processing, and a React dashboard. The engineering foundation is substantial, but the product foundation is not yet complete and ORVEX is not ready for production use.

### Implemented foundation

- Rust workspace with domain, application, PostgreSQL infrastructure, API, and worker crates/apps.
- Axum API runtime with environment configuration, database pool, migrations, readiness and health endpoints, graceful shutdown, request IDs, structured request logs, and Prometheus metrics.
- PostgreSQL server domain persistence with tenant scoping, optimistic concurrency, and transactional outbox/inbox processing.
- Identity and account flows: registration, password login, email verification, refresh-token rotation, password recovery/change, confirmed email change, and account profile preferences.
- Authorization: account membership, custom roles, permission catalog, role assignment, and server-side permission checks.
- Account security: security audit events, active-session management, login throttling, new-browser alerts, and 2FA enrollment support.
- Background worker for outbox processing and SMTP email delivery. A real SMTP provider is not configured yet.
- React/TypeScript dashboard with authentication, profile, account/team and role-management surfaces, session management, audit views, and uk/en/ru localization.
- CI workflows for Dashboard and Rust formatting, linting, and tests.

### Not implemented yet

- Remote command execution, historical metrics and production-grade agent operations.
- Server pairing, one-time tokens, server-specific credentials and authenticated Agent WebSocket gateway are implemented for protocol v1. PostgreSQL enforces one pending token and one active credential per server.
- Basic live status snapshots are implemented. End-to-end server commands, historical metrics, logs, player and moderation operations remain future work.
- Backup, file, plugin, world, economy, and automation modules.
- Production email provider, production infrastructure, deployment, secrets management, and operational monitoring.
- Social sign-in provider integrations are not complete.
- Exact open-source license has not been selected.

## Planned stack

- Backend: Rust, Axum, Tokio
- Database: PostgreSQL
- Cache and ephemeral coordination: Redis, introduced when required
- Dashboard: React, TypeScript, Vite
- Minecraft integration: Java Paper plugin
- API: versioned REST and WebSocket Agent Protocol

## Repository layout

- `apps/api`: HTTP API runtime and identity/account endpoints.
- `apps/worker`: background outbox processing and email delivery.
- `apps/dashboard`: React and TypeScript web dashboard with server creation and pairing-token controls.
- `apps/paper-plugin`: Java Paper plugin for outbound pairing, WebSocket connection, heartbeat and server status.
- `crates/domain`: domain models and rules.
- `crates/application`: application use cases and ports.
- `crates/infrastructure-postgres`: SQLx persistence, migrations, inbox and outbox.

## Development principles

- Modular monolith before microservices.
- PostgreSQL is the source of truth.
- Explicit authorization on every account- and server-scoped operation.
- Typed, versioned contracts between backend and Paper plugin.
- Automated tests and CI from the beginning.
- No production deployment without explicit approval.

## License

The project is intended to be open source. The exact license has not yet been selected.
