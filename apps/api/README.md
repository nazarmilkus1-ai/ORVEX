# ORVEX API runtime

## Required environment

Copy `.env.example` into the deployment environment and replace every placeholder.

- `ORVEX_DATABASE_URL`: PostgreSQL connection URL.
- `ORVEX_JWT_SECRET`: shared HS256 verification key, at least 32 bytes.
- `ORVEX_JWT_ISSUER` and `ORVEX_JWT_AUDIENCE`: token issuer and audience. Defaults are shown in the example.
- `ORVEX_BIND` and `ORVEX_PORT`: listener address. Defaults are `0.0.0.0` and `8080`.
- `ORVEX_DB_MAX_CONNECTIONS`: pool size, default 10.
- `ORVEX_DB_ACQUIRE_TIMEOUT_SECONDS`: pool acquisition timeout, 1–120 seconds, default 5.
- `ORVEX_LOG`: tracing filter, default `info`.

Do not put real credentials in Git. Use deployment secrets. The API never logs the database URL or JWT key.

## Startup and health

Startup validates configuration, connects to PostgreSQL, applies embedded migrations, checks the database, and only then binds the HTTP listener.

- `GET /health` and `GET /health/live`: process liveness. These do not depend on PostgreSQL.
- `GET /health/ready`: readiness. Returns 200 only while PostgreSQL answers a query, otherwise 503.
- `GET /metrics`: Prometheus text exposition with total HTTP requests, cumulative request duration, and response counts by status class. Restrict this endpoint to the monitoring network at the reverse proxy or firewall.
- Every HTTP response includes an `x-request-id` header. Request logs include the ID, method, path, status, and elapsed time.

SIGINT and SIGTERM trigger graceful HTTP shutdown and close the database pool.

## Authentication and authorization baseline

`GET /api/v1/me` requires an `Authorization: Bearer <JWT>` header. The API validates HS256 signature, expiration, issuer and audience. Claims must include:

- `sub`: non-empty user subject.
- `account_id`: UUID for the active ORVEX account.
- `exp`, `iss`, `aud`: token expiry, configured issuer and configured audience.
- `permissions`: array of exact permission keys.

The identity endpoint additionally requires `account.read`. Missing or invalid credentials return 401. A valid token without the required permission returns 403. Permission checks use exact matches and default to deny.

Example claims payload:

```json
{
  "sub": "user-uuid",
  "account_id": "00000000-0000-4000-8000-000000000000",
  "exp": 2000000000,
  "iss": "orvex",
  "aud": "orvex-dashboard",
  "permissions": ["account.read"]
}
```

This is a verification boundary, not a user login system. No endpoint in this stage issues tokens. A future Identity service must authenticate users, issue short-lived tokens, manage refresh/revocation, and resolve account membership and permissions from authoritative storage. Do not mint production tokens manually or expose the HS256 secret to dashboard clients.
