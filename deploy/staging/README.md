# ORVEX staging stack

This Compose stack is a staging deployment template. It is not a production-ready hosting setup.

## Services

- PostgreSQL 17 with a persistent named volume.
- ORVEX API. Applies embedded migrations during startup and exposes readiness on loopback port `18080`.
- Optional SMTP outbox worker, enabled with the `email` profile.

The database is not published, and the API is bound to `127.0.0.1:18080` only. Put a TLS reverse proxy or managed HTTPS ingress in front of the API before exposing it publicly. Use the exact external HTTPS origin in `ORVEX_CORS_ALLOWED_ORIGINS` and `ORVEX_PUBLIC_BASE_URL`.

## Configure

1. Copy `.env.example` to `.env` in this directory and restrict access with `chmod 600 .env`.
2. Generate independent secrets:
   - `openssl rand -hex 32` for `POSTGRES_PASSWORD`. The hexadecimal form keeps the password safe inside the PostgreSQL connection URL.
   - `openssl rand -base64 48` for `ORVEX_JWT_SECRET`.
   - `openssl rand -base64 32` for `ORVEX_TOTP_ENCRYPTION_KEY`.
3. Replace every example domain and placeholder. Keep the public base URL and allowed browser CORS origin aligned.
4. If you use a reverse proxy, set `ORVEX_TRUSTED_PROXY_IPS` to its exact IP address(es) and configure it to overwrite `X-Forwarded-For` with one validated client IP. Leave `ORVEX_TRUSTED_PROXY_IPS` empty when clients reach the API directly.
5. For Google, Discord or Telegram sign-in, configure all three provider values: client ID, client secret and the exact callback URI. Register the same callback URI in the provider console. Leave all three values empty to disable that provider.
6. Keep `.env` out of Git and store a protected backup of the TOTP encryption key.
7. Review the external reverse proxy and firewall. Do not publish PostgreSQL or the API's internal container port directly.

Run the preflight before building:

```bash
bash preflight.sh
```

The preflight checks required secrets, rejects the example placeholders, validates the TOTP key length and checks the Compose configuration. It never prints secret values. Optional SMTP settings stay disabled by default. Before starting the email worker, configure a real SMTP relay and run `bash preflight.sh --email`.

## Start

From this directory:

```bash
docker compose --env-file .env -f compose.yml up -d --build
docker compose --env-file .env -f compose.yml ps
docker compose --env-file .env -f compose.yml logs -f api
```

The API runs migrations before becoming ready.

To enable email delivery after configuring a real SMTP relay:

```bash
docker compose --env-file .env -f compose.yml --profile email up -d --build
```

The worker uses STARTTLS. A relay that does not support STARTTLS is not compatible with this worker configuration. The example SMTP values point to a disabled placeholder and must be replaced before enabling the profile. Email delivery is at-least-once, so duplicate delivery is possible after an uncertain SMTP outcome.

## Verify

- Confirm `GET http://127.0.0.1:18080/health/ready` returns `200`, or confirm the same route through the external HTTPS reverse proxy.
- Register a staging account via `POST /api/v1/auth/register` and confirm email delivery before relying on email verification, password recovery, invitations or alerts.
- If OAuth is enabled, test each configured provider callback and verify that state and PKCE validation complete.
- Create a Paper server via `POST /api/v1/servers`, then pair a disposable Paper 1.21.4 / Java 21 instance with the returned pairing token.
- Verify the server becomes online, sends heartbeat and status snapshots, and returns offline after credential revocation.
- Confirm a revoked credential cannot reconnect.
- Review API, worker and PostgreSQL logs. Do not publish `/metrics` publicly.

## Boundaries and deployment requirements

- This template does not provision DNS, TLS certificates, SMTP accounts, backups, external object storage, monitoring or alerting. Container Build CI also starts an isolated disposable Compose stack with generated temporary secrets, verifies API readiness, and checks that database migrations ran. This CI smoke test does not replace a real-host deployment or a live Paper-server test.
- Do not use a staging database for production accounts or real Minecraft servers.
- Use a unique database password, JWT key and TOTP key per environment. Do not reuse development secrets.
- If a TLS reverse proxy is placed in front of the API, configure its exact address in `ORVEX_TRUSTED_PROXY_IPS` and have it overwrite `X-Forwarded-For` with one validated client IP. If the ingress cannot guarantee this, leave the trusted-proxy setting empty and accept that rate limiting uses the proxy address.
- The API and Worker images build from the committed `Cargo.lock`; the dependency-lock workflow verifies lock state and generated third-party notices.
- The Paper plugin connection is outbound from the Minecraft host. No inbound Minecraft-host port is required for the Agent WebSocket connection.
- A successful container health check is not an end-to-end Paper integration test. Complete the disposable Paper test before calling the environment verified.
