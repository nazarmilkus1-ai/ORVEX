# ORVEX

Open-source platform for managing Minecraft Paper servers through a unified web dashboard and a secure server agent.

## Project status

ORVEX is in the initial engineering phase. Product requirements and architecture are being documented before feature implementation.

## Planned stack

- Backend: Rust, Axum, Tokio
- Database: PostgreSQL
- Cache and ephemeral coordination: Redis, introduced when required
- Dashboard: React, TypeScript, Vite
- Minecraft integration: Java Paper plugin
- API: versioned REST and WebSocket Agent Protocol

## Repository layout

The repository will become a monorepo containing the backend, dashboard, Paper plugin, shared contracts, infrastructure, and documentation.

## Development principles

- Modular monolith before microservices
- PostgreSQL is the source of truth
- Explicit authorization on every server-scoped operation
- Typed, versioned contracts between backend and Paper plugin
- Automated tests and CI from the beginning
- No production deployment without explicit approval

## License

The project is intended to be open source. The exact license has not yet been selected.
