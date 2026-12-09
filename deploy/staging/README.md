# ORVEX staging stack

This Compose stack is a staging deployment template. It is not a production-ready hosting setup.

## Services

- PostgreSQL 17 with a persistent named volume.
- ORVEX API. Applies embedded migrations during startup and exposes readiness internally.
- Dashboard. Serves the built SPA and proxies `/api/*` to the API, including WebSocket upgrades for Paper agents.
- Optional SMTP outbox worker, enabled with the `email` profile.

The API and database have no published host ports. The Dashboard binds to loopback only. Put a TLS reverse proxy or managed HTTPS ingress in front of the Dashboard before exposing it publicly. Use the exact external HTTPS origin in `ORVEX_CORS_ALLOWED_ORIGINS` and `ORVEX_PUBLIC_BASE_URL`.

## Configure

1. Copy `.env.example` to `.env` in this directory.
2. Generate independent secrets:
   - `openssl rand -hex 32` for `POSTGRES_PASSWORD`.
   - `openssl rand -base64 48` for `ORVEX_JWT_SECRET`.
   - `openssl rand -base64 32` for `ORVEX_TOTP_ENCRYPTION_KEY`.
3. Set the real HTTPS Dashboard origin. Do not use the example domain.
4. Keep `.env` out of Git and store a protected backup of the TOTP encryption key.
5. Review the external reverse proxy and firewall. Do not publish PostgreSQL, API, or the Dashboard's internal container port directly.

## Start

From this directory:

```bash
docker compose --env-file .env -f compose.yml up -d --build
docker compose --env-file .env -f compose.yml ps
docker compose --env-file .env -f compose.yml logs -f api dashboard
```

The API runs migrations before becoming ready. The Dashboard starts after API readiness succeeds.

To enable email delivery after configuring a real SMTP relay:

```bash
docker compose --env-file .env -f compose.yml --profile email up -d --build
```

The worker uses STARTTLS. A relay that does not support STARTTLS is not compatible with this worker configuration. Email delivery is at-least-once, so duplicate delivery is possible after an uncertain SMTP outcome.

## Verify

- Open the external HTTPS Dashboard URL.
- Confirm `GET /health/ready` returns `200` through the Dashboard proxy.
- Register a staging account and confirm email delivery before relying on email verification, password recovery, invitations or alerts.
- Create a Paper server in the Dashboard and pair a disposable Paper 1.21.4 / Java 21 instance.
- Verify the server becomes online, sends heartbeat and status snapshots, and returns offline after credential revocation.
- Confirm a revoked credential cannot reconnect.
- Review API, Dashboard, worker and PostgreSQL logs. Do not publish `/metrics` publicly.

## Boundaries and deployment requirements

- This template does not provision DNS, TLS certificates, SMTP accounts, backups, external object storage, monitoring or alerting.
- Do not use a staging database for production accounts or real Minecraft servers.
- Use a unique database password, JWT key and TOTP key per environment. Do not reuse development secrets.
- The Dashboard container has a fixed internal address (`172.30.0.10`) and is the API immediate reverse-proxy peer. The staging example trusts only this address. Configure the external TLS ingress to overwrite `X-Forwarded-For` with exactly one validated client IP; the Dashboard proxy passes that header to the API. If the ingress cannot guarantee this, leave the trusted-proxy setting empty and accept that rate limiting uses the Dashboard proxy address.
- The Dashboard image currently runs `npm install` because the repository does not yet contain a Dashboard lockfile. Add and review a committed `package-lock.json` before treating image builds as reproducible.
- The Paper plugin connection is outbound from the Minecraft host. No inbound Minecraft-host port is required for the Agent WebSocket connection.
- A successful container health check is not an end-to-end Paper integration test. Complete the disposable Paper test before calling the environment verified.
