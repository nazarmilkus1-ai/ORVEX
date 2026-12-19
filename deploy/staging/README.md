# ORVEX staging stack

This Compose stack is a staging deployment template. It is not a production-ready hosting setup.

## Services

- PostgreSQL 17. The standalone `compose.upstream.yml` profile provisions it with a persistent named volume. The default `compose.yml` connects to an existing PostgreSQL service on the external `shared-db` network.
- ORVEX API. Applies embedded migrations during startup and exposes readiness internally.
- Dashboard. Serves the built SPA and proxies `/api/*` to the API, including WebSocket upgrades for Paper agents.
- Optional SMTP outbox worker, enabled with the `email` profile.

The API and database have no published host ports. The Dashboard binds to loopback only. Put a TLS reverse proxy or managed HTTPS ingress in front of the Dashboard before exposing it publicly. Use the exact external HTTPS origin in `ORVEX_CORS_ALLOWED_ORIGINS` and `ORVEX_PUBLIC_BASE_URL`.

Choose one database mode before starting:

- **Shared database (default `compose.yml`)**. Use an existing PostgreSQL 17 container attached to the external Docker network `shared-db`. It must expose the network alias `shared-postgres` and contain the `orvex` database and role. This is the layout used by the ORVEX staging VPS.
- **Standalone database (`compose.upstream.yml`)**. Use this when no shared PostgreSQL service exists. Compose creates PostgreSQL 17 and stores its data in the `orvex-postgres` named volume.

## Configure

1. Copy `.env.example` to `.env` in this directory and restrict access with `chmod 600 .env`.
2. Generate independent secrets:
   - `openssl rand -hex 32` for `POSTGRES_PASSWORD`. The hexadecimal form keeps the password safe inside the PostgreSQL connection URL.
   - `openssl rand -base64 48` for `ORVEX_JWT_SECRET`.
   - `openssl rand -base64 32` for `ORVEX_TOTP_ENCRYPTION_KEY`.
3. Replace every example domain and placeholder. Keep the public base URL and Dashboard CORS origin aligned.
4. If the default Docker subnet overlaps with the host network, choose an unused CIDR in `ORVEX_STAGING_SUBNET`. Set `ORVEX_DASHBOARD_IP` to an unused address inside that subnet and keep `ORVEX_TRUSTED_PROXY_IPS` equal to that Dashboard IP.
5. For Google, Discord or Telegram sign-in, configure all three provider values: client ID, client secret and the exact callback URI. Register the same callback URI in the provider console. Leave all three values empty to disable that provider.
6. Keep `.env` out of Git and store a protected backup of the TOTP encryption key.
7. Review the external reverse proxy and firewall. Do not publish PostgreSQL, API, or the Dashboard's internal container port directly.

Run the preflight before building:

```bash
bash preflight.sh
```

The preflight checks required secrets, rejects the example placeholders, validates the TOTP key length and checks the selected Compose configuration. It never prints secret values. Optional SMTP settings stay disabled by default. Before starting the email worker, configure a real SMTP relay and run `bash preflight.sh --email`.

For the standalone database mode, select its Compose file for both preflight and startup:

```bash
ORVEX_COMPOSE_FILE=compose.upstream.yml bash preflight.sh
```

## Start

From this directory, start the shared-database layout after confirming the `shared-db` network and `shared-postgres` alias exist:

```bash
docker compose --env-file .env -f compose.yml up -d --build
docker compose --env-file .env -f compose.yml ps
docker compose --env-file .env -f compose.yml logs -f api dashboard
```

For a standalone install with its own PostgreSQL container, use the upstream file instead:

```bash
docker compose --env-file .env -f compose.upstream.yml up -d --build
docker compose --env-file .env -f compose.upstream.yml ps
docker compose --env-file .env -f compose.upstream.yml logs -f api dashboard postgres
```

The API runs migrations before becoming ready. The Dashboard starts after API readiness succeeds. Do not switch database modes on an existing installation without planning the database migration and volume ownership.

To enable email delivery after configuring a real SMTP relay, add `--profile email` to the `up` command and use the same Compose file selected for the installation.

The worker uses STARTTLS. A relay that does not support STARTTLS is not compatible with this worker configuration. The example SMTP values point to a disabled placeholder and must be replaced before enabling the profile. Email delivery is at-least-once, so duplicate delivery is possible after an uncertain SMTP outcome.

## Verify

- Open the external HTTPS Dashboard URL.
- Confirm `GET /health/ready` returns `200` through the Dashboard proxy.
- Register a staging account and confirm email delivery before relying on email verification, password recovery, invitations or alerts.
- If OAuth is enabled, test each configured provider callback and verify that state and PKCE validation complete.
- Create a Paper server in the Dashboard and pair a disposable Paper 26.3 build 277 / Java 25 instance.
- Verify the server becomes online, sends heartbeat and status snapshots, and returns offline after credential revocation.
- Confirm a revoked credential cannot reconnect.
- Review API, Dashboard, worker and PostgreSQL logs. Do not publish `/metrics` publicly.

## Boundaries and deployment requirements

- This template does not provision DNS, TLS certificates, SMTP accounts, backups, external object storage, monitoring or alerting. Container Build CI also starts an isolated disposable Compose stack with generated temporary secrets, verifies Dashboard and API readiness, and checks that database migrations ran. This CI smoke test does not replace a real-host deployment or a live Paper-server test.
- Do not use a staging database for production accounts or real Minecraft servers.
- Use a unique database password, JWT key and TOTP key per environment. Do not reuse development secrets.
- The Dashboard container uses a configurable fixed internal address. It is the API immediate reverse-proxy peer. Configure the external TLS ingress to overwrite `X-Forwarded-For` with exactly one validated client IP; the Dashboard proxy passes that header to the API. If the ingress cannot guarantee this, leave the trusted-proxy setting empty and accept that rate limiting uses the Dashboard proxy address.
- The Dashboard image currently runs `npm install` because the repository does not yet contain a Dashboard lockfile. Add and review a committed `package-lock.json` before treating image builds as reproducible.
- Rust dependencies are also not pinned by a committed workspace `Cargo.lock` at the time of this staging review. Generate and commit it before treating backend image builds as reproducible.
- The Paper plugin connection is outbound from the Minecraft host. No inbound Minecraft-host port is required for the Agent WebSocket connection.
- A successful container health check is not an end-to-end Paper integration test. Complete the disposable Paper test before calling the environment verified.
