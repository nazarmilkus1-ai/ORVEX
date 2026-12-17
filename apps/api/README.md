# ORVEX API runtime

## Required environment

Copy `.env.example` into the deployment environment and replace every placeholder.

- `ORVEX_DATABASE_URL`: PostgreSQL connection URL.
- `ORVEX_JWT_SECRET`: shared HS256 verification key, at least 32 bytes.
- `ORVEX_TOTP_ENCRYPTION_KEY`: separate Base64-encoded 32-byte key for AES-256-GCM encryption of authenticator secrets. Keep it stable and store it in deployment secrets. Losing or changing it makes existing TOTP secrets unreadable.
- `ORVEX_JWT_ISSUER` and `ORVEX_JWT_AUDIENCE`: token issuer and audience. Defaults are shown in the example.
- `ORVEX_BIND` and `ORVEX_PORT`: listener address. Defaults are `0.0.0.0` and `8080`.
- `ORVEX_DB_MAX_CONNECTIONS`: pool size, default 10.
- `ORVEX_DB_ACQUIRE_TIMEOUT_SECONDS`: pool acquisition timeout, 1–120 seconds, default 5.
- `ORVEX_LOG`: tracing filter, default `info`.
- `ORVEX_CORS_ALLOWED_ORIGINS`: comma-separated explicit HTTPS origins allowed to call the API from a browser. HTTP is accepted only for localhost development origins. Wildcards and URL paths are rejected. Set the exact Dashboard origin even for same-origin deployments. Login, refresh and logout require an exact Origin match to prevent cross-site request forgery.

Do not put real credentials in Git. Use deployment secrets. The API never logs the database URL or JWT key.

Set `ORVEX_CORS_ALLOWED_ORIGINS` to the exact browser origin, for example `https://dashboard.example.com` or `http://localhost:5173` during local development. The API checks the Origin header on login, refresh and logout. Wildcards are not accepted. Credentialed CORS is limited to this allowlist.

The refresh token is stored only as a host-only `__Host-orvex_refresh` cookie with `HttpOnly`, `Secure`, `SameSite=Lax`, and `Path=/`. It is never returned in JSON. The Dashboard sends requests with credentials enabled. The Dashboard and API should use the same site (for example, two subdomains of one domain) so the Lax cookie is sent. For unrelated sites, put the API behind a same-origin reverse proxy or BFF.

## Startup and health

Startup validates configuration, connects to PostgreSQL, applies embedded migrations, checks the database, and only then binds the HTTP listener.

- `GET /health` and `GET /health/live`: process liveness. These do not depend on PostgreSQL.
- `GET /health/ready`: readiness. Returns 200 only while PostgreSQL answers a query, otherwise 503.
- `GET /metrics`: Prometheus text exposition with total HTTP requests, cumulative request duration, and response counts by status class. Restrict this endpoint to the monitoring network at the reverse proxy or firewall.
- Every HTTP response includes an `x-request-id` header. Request logs include the ID, method, path, status, and elapsed time.

SIGINT and SIGTERM trigger graceful HTTP shutdown and close the database pool.

## Identity and authorization

### Public authentication endpoints

- `POST /api/v1/auth/register`: creates a user, an account, an active membership, and the account's protected Owner role. Passwords must contain at least 12 characters. Registration creates a 24-hour email-verification token and an `identity.email_verification_requested` event in the PostgreSQL outbox.
- `POST /api/v1/auth/verify-email`: consumes a valid one-time verification token.
- `POST /api/v1/auth/email-change/confirm`: consumes a valid one-time token to confirm a requested primary email change.
- `POST /api/v1/auth/resend-verification`: requests a replacement confirmation email. Responses do not reveal whether the address exists.
- `POST /api/v1/auth/password-reset/request`: requests a password reset email. Responses do not reveal whether the address exists.
- `POST /api/v1/auth/password-reset/confirm`: consumes a one-time reset token and changes the password.
- `POST /api/v1/auth/login`: accepts a verified email and password. If the user has multiple active account memberships, it returns the account choices after password verification. The client repeats login with the selected `account_id`. If TOTP is enabled, it returns a short-lived second-factor challenge instead of issuing a session. An exact allowed `Origin` header is required.
- `POST /api/v1/auth/2fa/verify`: consumes a five-minute login challenge using a current authenticator code or a one-time recovery code. No access or refresh token is issued before this succeeds.
- `POST /api/v1/auth/refresh`: reads the HttpOnly refresh cookie, rotates it in the same transaction, and returns a new access token. The previous token is revoked.
  - Reuse of a rotated token outside the 10-second parallel-request grace period revokes every still-active refresh session in that token family and records `auth.refresh_token_reuse_detected`.
  - A duplicate request inside the grace period is rejected without revoking the newly issued session or clearing the browser cookie. This avoids a common race when multiple tabs refresh at once.
- `POST /api/v1/auth/logout`: revokes the refresh session from the HttpOnly cookie and clears the cookie. An exact allowed `Origin` header is required.

Registration request:

```json
{
  "email": "owner@example.com",
  "password": "use-a-long-unique-password",
  "display_name": "Server owner",
  "account_name": "My Minecraft network"
}
```

Login request:

```json
{
  "email": "owner@example.com",
  "password": "use-a-long-unique-password"
}
```

Access tokens are HS256 JWTs valid for 15 minutes and returned in JSON. Every access token includes the ID of the refresh-session row that issued it. The API checks that this exact session is still active, idle-unexpired, and younger than the 90-day absolute session limit on every protected request. Logout, remote session revocation, password reset/change, refresh-token reuse detection, absolute session expiry, and account membership suspension therefore invalidate associated access tokens immediately. Refresh rotation issues a new access token bound to the replacement session. Refresh tokens are random opaque values valid for 30 days of inactivity and are sent only as an HttpOnly cookie. The API never returns refresh tokens in JSON. Only SHA-256 hashes of refresh, email-verification, and password-reset tokens are stored in PostgreSQL. Passwords are hashed with Argon2id through the Argon2 crate defaults. The API never returns password hashes or stored token hashes.

Email requests are written to the PostgreSQL outbox in the same transaction as their one-time tokens. Event types are `identity.email_verification_requested` and `identity.password_reset_requested`. The event payload contains the recipient address and one-time token for the mail worker. The API applies a per-address cooldown of 60 seconds and a maximum of five requests per action per day. The response is generic to prevent account enumeration.

Verification tokens expire after 24 hours. Password reset tokens expire after one hour. Both are single-use, stored only as SHA-256 hashes, and replaced outstanding tokens are invalidated. Password reset and authenticated password change revoke all refresh sessions for the user. Session-bound access JWTs are rejected immediately after revocation.

The API creates durable email events. The runnable SMTP worker is `apps/worker`. Configure `ORVEX_DATABASE_URL`, `ORVEX_SMTP_RELAY`, `ORVEX_SMTP_PORT`, `ORVEX_SMTP_USERNAME`, `ORVEX_SMTP_PASSWORD`, `ORVEX_EMAIL_FROM`, and an HTTPS `ORVEX_PUBLIC_BASE_URL` using the worker's `.env.example`. Run the worker with `cargo run -p orvex-worker`. The worker leases outbox events, sends verification and reset emails over SMTP, retries failures with backoff, and acknowledges an event only after successful delivery. The worker claims email verification, password reset, account invitation, and new-browser sign-in alert events. It leaves all other outbox events untouched.

Do not expose tokens in logs or analytics. SMTP credentials belong only in deployment secrets.

### Profile, team and invitations

- `GET /api/v1/account/profile`: returns the authenticated user's ID, email, display name, email verification timestamp and account creation timestamp. Requires `account.read`.
- `PUT /api/v1/account/profile`: updates only the authenticated user's own display name and optional preferences. It is self-service and does not require `account.read`; it cannot update another user's profile. Email changes are handled by a separate confirmation flow.
- `POST /api/v1/account/email-change/request`: requires the current password and a new email address. It sends a one-time confirmation link to the new address and a security notice to the current address. The existing email remains primary until confirmation.
- `GET /api/v1/account/members`: lists members of the active account, their status, join date and assigned role names. Requires `users.read`.
- `PUT /api/v1/account/members/{user_id}/status`: suspends or reactivates a member with a required reason. Requires `users.manage`. Suspension revokes refresh sessions for that account immediately. The protected Owner membership cannot be changed.
- `DELETE /api/v1/account/members/{user_id}`: permanently removes a membership, with a required reason. Requires `users.manage`. Refresh sessions for that account are revoked. The protected Owner membership and the current actor cannot be removed.
- Member suspension, reactivation and removal are recorded transactionally in `account_member_audit_events`. The audit event is retained even after membership deletion.
- `GET /api/v1/account/audit/member-events`: returns the account-scoped member lifecycle audit history. Requires `audit.read`. Supports `limit` (1–100, default 50) and a paired `before` timestamp plus `before_id` cursor for stable descending pagination. Actor and target display names are included; reasons and event timestamps are retained.
- `GET /api/v1/account/audit/events`: returns account-scoped administrative audit events for role creation, permission-set changes, and member role assignments/removals. Requires `audit.read`. Uses the same bounded cursor pagination. Event details are structured JSON and the actor, target type/ID and timestamp are included.
- `GET /api/v1/account/invitations`: lists unexpired pending invitations. Requires `users.manage`.
- `POST /api/v1/account/invitations`: creates a seven-day, single-use invitation for an email address. An optional custom `role_id` sets the initial role. Requires `users.manage`.
- `DELETE /api/v1/account/invitations/{invitation_id}`: revokes a pending invitation. Requires `users.manage`.
- `POST /api/v1/invitations/accept`: an authenticated, email-verified user accepts an invitation using its token. The token is SHA-256 hashed in PostgreSQL, checked against the user's verified email, and consumed in the same transaction as membership creation. The invited role is assigned atomically.
- Reissuing an invitation to the same address revokes its previous pending invitation. Invitations cannot grant the protected Owner role. A user already active in the account cannot be invited again.
- Invitation email events use the durable outbox and SMTP worker. The email contains a link to `/auth/accept-invitation`. The recipient must sign in using the invited email before accepting.

### Email address change

- The request endpoint validates the new address, rechecks the current password, and applies the existing per-address email request throttle (60-second cooldown, at most five requests per day).
- A 32-character random token is stored only as a SHA-256 hash. It expires after 30 minutes, is single-use, and previous pending requests for the user are invalidated.
- The new address is not written to `users` until its token is confirmed. The current address remains active during the pending period.
- Confirmation updates `email`, `email_normalized` and `email_verified_at` in one PostgreSQL transaction, consumes pending tokens, revokes all refresh sessions, records `auth.email_changed`, and sends a security alert to the previous address.
- The request and completion are audited. Token values and passwords are never written to audit records.
- The SMTP worker must be configured and running for confirmation and security emails to be delivered. The API returns an accepted response without exposing whether the new address is already registered.

### Account roles and permissions

All protected endpoints require a bearer access token.

- `GET /api/v1/me`: returns the authenticated subject, active account ID, and currently effective permissions. Requires `account.read`.
- `PUT /api/v1/account/password`: changes the authenticated user's password after verifying the current password. All refresh sessions for that user are revoked.
- `GET /api/v1/account/roles`: lists roles in the active account and their permissions. Requires `roles.read`.
- `POST /api/v1/account/roles`: creates a custom role. Requires `roles.manage`. New roles start with no permissions.
- `GET /api/v1/account/permissions`: lists the permission catalog. Requires `roles.read`.
- `PUT /api/v1/account/roles/{role_id}/permissions`: replaces the permission set for a custom role. Requires `roles.manage`.
- `PUT /api/v1/account/members/{user_id}/roles/{role_id}`: assigns a custom role to an active member. Requires `users.manage` or `roles.manage`.
- `DELETE /api/v1/account/members/{user_id}/roles/{role_id}`: removes a custom role assignment. Requires `users.manage` or `roles.manage`.

The Owner role is created automatically for the account creator. It receives all seeded permissions and cannot be renamed through the custom-role API, have its permissions changed, or be assigned/removed as an ordinary role. PostgreSQL composite foreign keys ensure that a role and membership in an assignment belong to the same account.

The authorization middleware verifies JWT signature, expiry, issuer and audience, then resolves active membership and effective permissions from PostgreSQL on every protected request. Role changes and membership suspension therefore take effect on the next request instead of waiting for an old permission claim to expire. Unknown or unavailable authorization data fails closed.

### Current scope and remaining work

Implemented: local email/password registration, email verification and resend requests, password reset request and confirmation, authenticated password change, login, access-token issuance, refresh rotation and revocation, account creation, profile read/update, member directory, member suspension/reactivation/removal with a paginated audit-history endpoint, email invitations and acceptance, Owner role, custom roles, permission catalog, role assignment, role-creation, role-permission and member role-assignment audit events, and live database-backed authorization.

Still required before calling Identity production-complete: deploy and configure the SMTP worker; provide real OAuth credentials and callback URLs for each enabled provider; run end-to-end tests for email delivery, OAuth, 2FA, invitations, member management and session revocation; configure operational monitoring and incident response; and complete an independent security review. The listed identity and authorization endpoints are implemented. Access JWTs are bound to their issuing refresh-session row. The API checks that row on every protected request, so logout, password changes, password resets, session revocation, account suspension, refresh-token reuse detection and session expiry invalidate associated access tokens immediately.

Do not expose the HS256 secret to dashboard clients. Supply it only as a deployment secret. Never commit real credentials.


### Login throttling and browser-change audit

- Login failures are counted by a SHA-256 hash of the normalized email address. The raw email is not stored in the throttle table.
- Eight failed attempts within 15 minutes temporarily block further login attempts for that email for 15 minutes. A successful password check clears the counter.
- The response for a blocked address remains the same generic unauthorized response used for invalid credentials. Unknown addresses are also counted, which avoids making the throttle a user-existence oracle.
- The limiter is PostgreSQL-backed and shared across API instances. Its table stores only the email hash, rolling-window counters, block expiry and update time.
- When a user with existing sessions signs in with a User-Agent value not seen in their prior sessions, ORVEX records `auth.login_new_browser` in the account audit stream. This is a browser-signature change signal, not reliable device identification. User-Agent values can be changed or spoofed.
- A second limiter counts failed attempts by source IP: 60 failures in 15 minutes temporarily block that source for 15 minutes. The source key is HMAC-SHA256 using the API secret. Raw IP addresses are not written to PostgreSQL. Stale source records are removed after 24 hours.
- `ORVEX_TRUSTED_PROXY_IPS` is an optional comma-separated list of exact proxy IP addresses. The API uses `X-Forwarded-For` only when the immediate TCP peer matches this list and the header contains exactly one valid IP. Otherwise, it uses the immediate peer address. Do not list public client networks or proxies that do not overwrite the header.
- On a previously unseen User-Agent signature, the API writes `auth.login_new_browser` and a durable `identity.new_browser_login_detected` outbox event in the login transaction. The SMTP worker emails the account address. Delivery depends on the worker and SMTP provider being configured and running.
- Read the new-browser event through `GET /api/v1/account/audit/events` with `audit.read`.


### Account security audit

Security-relevant identity actions are written to the account audit stream in the same PostgreSQL transaction as the session or credential change where applicable. Events include successful and failed password logins, new-browser sign-ins, refresh-session rotation and revocation, password changes and resets, email verification, and email-change requests and confirmations. Failed attempts are associated only with known users and their active account memberships. Audit records contain action identifiers and session IDs, never passwords, access tokens, refresh tokens, verification tokens, reset tokens, or password hashes. Read events through `GET /api/v1/account/audit/events` with the `audit.read` permission.



### Two-factor authentication

- `GET /api/v1/account/2fa/status` returns whether the authenticated user has TOTP enabled.
- `POST /api/v1/account/2fa/enroll` rechecks the current password, creates a pending authenticator secret, and returns its Base32 value plus an `otpauth://` URI. Pending setup expires after 15 minutes and permits at most five confirmation attempts. After the fifth failed code, start enrollment again.
- `POST /api/v1/account/2fa/confirm` verifies the first six-digit code, enables TOTP, and returns ten one-time recovery codes. Recovery codes are displayed only once.
- `POST /api/v1/account/2fa/disable` requires the current password and a valid TOTP or unused recovery code.
- Login uses RFC 6238 TOTP with the interoperable SHA-1, six-digit, 30-second profile. A valid time step is recorded and cannot be reused.
- Authenticator secrets are encrypted at rest with AES-256-GCM. The 32-byte encryption key comes from `ORVEX_TOTP_ENCRYPTION_KEY` and is not stored in PostgreSQL. Preserve this key across restarts and backups. There is no key-rotation workflow yet.
- Login challenge tokens are random, stored only as SHA-256 hashes, expire after five minutes, and allow at most five attempts each. Failed second-factor attempts also increment the existing email and source-IP login throttles. Existing challenges are rejected while either login throttle is active.
- Ten recovery codes are generated during enrollment. Only their SHA-256 hashes are stored, and each code is consumed once. Disabling 2FA removes all associated recovery codes.
- Enabling, disabling, and successful second-factor login are written to the account audit stream.

### Social sign-in and external identities

- `GET /api/v1/auth/oauth/providers` lists only providers configured by the deployment.
- `GET /api/v1/auth/oauth/{provider}/start` begins an authorization-code flow with PKCE. The provider callback is `GET /api/v1/auth/oauth/{provider}/callback`.
- OAuth state is random, stored in PostgreSQL only as a SHA-256 hash, bound to a Secure, HttpOnly, SameSite=Lax browser cookie, expires after ten minutes, and is consumed once. The PKCE verifier and OIDC nonce are short-lived server-side state.
- Google ID tokens are validated against Google JWKS, issuer, audience, expiry and nonce. The userinfo subject and email must match the verified ID token, and the email must be verified.
- Discord uses the OAuth2 `identify email` scope and retrieves the authenticated user from Discord HTTPS user endpoint. The provider `verified` email flag is required before automatic account creation or email-based linking. The callback issuer is checked.
- Telegram uses its OpenID Connect authorization flow. The ID token signature is checked against Telegram JWKS, together with issuer, audience, expiry and nonce. Telegram does not provide an email address in this flow, so a Telegram identity must first be linked from an authenticated ORVEX account. After linking, it can be used for sign-in.
- A verified Google or Discord email matching an existing verified ORVEX email links that provider identity to the existing user. Otherwise, a verified provider email creates a new ORVEX user, account and protected Owner role. The initial account name is based on the provider display name.
- `GET /api/v1/account/auth-providers` lists linked identities. `POST /api/v1/account/auth-providers/{provider}/link` begins a linking flow for the authenticated user. One identity per provider is allowed per ORVEX user, and a provider identity cannot be linked to two users.
- The callback issues a two-minute, single-use login ticket in an HttpOnly cookie. `POST /api/v1/auth/oauth/exchange` exchanges it for a session. Users with multiple active account memberships must select the account. Existing TOTP requirements remain enforced before a session is issued.
- Social signup, sign-in and identity linking are written to the account audit stream. Provider access tokens are not persisted. OAuth state and login tickets are stored hashed or short-lived in PostgreSQL.
- Configure each provider with a complete set of environment variables: `ORVEX_{GOOGLE|DISCORD|TELEGRAM}_CLIENT_ID`, `ORVEX_{GOOGLE|DISCORD|TELEGRAM}_CLIENT_SECRET` and `ORVEX_{GOOGLE|DISCORD|TELEGRAM}_REDIRECT_URI`. Register the exact callback URL for each provider. `ORVEX_CORS_ALLOWED_ORIGINS` must include the Dashboard origin whenever any social provider is enabled.
- The `.env.example` values are empty by default. No provider credentials are included in the repository. Social sign-in remains disabled until the deployment configures provider credentials and callback URLs.
### Active account sessions

- `GET /api/v1/account/sessions` requires `sessions.read` and returns active, unexpired sessions for the authenticated user and selected account.
- `DELETE /api/v1/account/sessions/{session_id}` requires `sessions.manage`. It revokes only a session belonging to the authenticated user and account, and writes `auth.session_revoked` to the account audit stream in the same transaction.
- The current browser session is identified by comparing the HttpOnly refresh-cookie hash on the server. It cannot be revoked through the remote-session endpoint; use logout instead.
- Refresh sessions have a 30-day inactivity expiry and a 90-day absolute lifetime measured from the original login. Token rotation extends the inactivity expiry but preserves the original `created_at`, so continuous activity cannot extend a session beyond 90 days.
- When the absolute lifetime is reached, the API revokes every active refresh token in that session family, writes `auth.session_absolute_expired` to the account audit stream, returns `401 Unauthorized`, and clears the refresh cookie. The user must sign in again.
- Access tokens remain short-lived (15 minutes) and are bound to their issuing refresh-session row. The API checks the session on every protected request. Once the 90-day absolute lifetime is reached, the associated access token is rejected immediately, even if its JWT expiry is later.
- Session metadata includes creation time, expiry, last refresh time and a bounded User-Agent string. IP addresses and refresh-token values are not stored or exposed.
- The migration grants the two session permissions to existing Owner roles and to future Owner roles through the permission catalog.


### Account profile preferences

- `GET /api/v1/account/profile` returns the authenticated user's display name, avatar preset, preferred locale, theme, email verification state and account creation time.
- `PUT /api/v1/account/profile` updates the display name and optionally accepts `avatar_key` (`emerald`, `ocean`, `violet`, `amber`, `rose`, `slate`), `locale` (`uk`, `en`, `ru`) and `theme` (`dark`, `light`, `system`).
- Profile preferences are stored on the user record in PostgreSQL and follow the user across account memberships.
- Avatar selection currently uses a built-in initials badge with a selectable color preset. User image uploads are not enabled.
- Theme selection is applied by the Dashboard. System mode follows the operating system color preference.
- Locale preference is stored and applied to the document language metadata. Full translation of all Dashboard screens is a separate localization stage.
- Migration `0020_profile_preferences.sql` adds constrained defaults and prevents unsupported preference values.


### Stable API error codes and Dashboard localization

All API errors use the JSON envelope `{ "error": { "code": "...", "message": "..." } }`. The `code` field is the stable machine-readable contract. Clients must branch on this code, not parse the human-readable message. The API message remains a safe English fallback for clients that do not ship translations. The Dashboard maps known codes to Ukrainian, English or Russian text using its local catalog. Unknown codes retain the API fallback message.

Current stable codes include `invalid_input`, `invalid_or_expired_token`, `unauthorized`, `forbidden`, `not_found`, `service_unavailable`, and the documented identity conflict codes. HTTP status remains authoritative for transport-level handling. Do not place secrets, credentials, tokens or personal data in error messages.


## API error contract

Every API error uses the JSON envelope `{ "error": { "code": "...", "message": "..." } }`. The `code` is a stable machine-readable identifier. Clients should select localized text by code and use `message` only as a fallback for codes they do not recognize. The response object contains no additional error fields. Error messages must remain safe for clients and must not expose credentials, tokens, SQL details, or internal diagnostics.

The Rust test suite checks the envelope shape, non-empty safe message, stable code, and HTTP status mapping for the public error constructors.


## Paper server pairing and Agent Protocol v1

- `POST /api/v1/servers` creates a server in the authenticated account and returns a one-time pairing token. Requires `servers.manage`.
- Pairing tokens expire after 10 minutes, are single-use, and are stored only as SHA-256 hashes.
- Pairing tokens and server credentials are generated from 32 bytes supplied by the operating system CSPRNG (256 bits of random input), encoded as 64 lowercase hexadecimal characters.
- `POST /api/v1/agent/pair` exchanges a valid pairing token for a server-specific credential. The credential is returned once; only its SHA-256 hash is stored. A successful re-pair revokes the previous active credential.
- `GET /api/v1/servers` lists servers in the current account and their connection metadata. Requires `servers.read`.
- `POST /api/v1/servers/{server_id}/pairing-token` rotates the pending pairing token for a server. Requires `servers.manage`.
- `DELETE /api/v1/servers/{server_id}/agent-credential` revokes the active server credential and disconnects its current connection. Requires `servers.manage`.
- `GET /api/v1/agent/connect` upgrades to an outbound TLS WebSocket connection authenticated by the server credential in the Authorization header. Credentials must never be placed in URL query parameters.
- The initial Paper plugin is in `apps/paper-plugin`. It exchanges the one-time token, saves the server credential locally, connects over WebSocket, sends hello, and publishes heartbeat/status snapshots every 15 seconds.
- Protocol v1 requires a `hello` envelope before heartbeat or status messages. Heartbeats are expected at least every 45 seconds. The server status snapshot is validated and stored as current state.
- Each connection has a fencing ID. A newer connection replaces the previous one, and old sockets cannot update the server state after replacement.
- Agent messages are limited to 64 KiB. Unknown message types, invalid payloads, and protocol mismatches close the connection.
- The server list reports a connection as `stale` when the last heartbeat is older than 45 seconds. A disconnected socket is marked `offline`.
- The protocol supports `hello`, `heartbeat`, `server.status`, `welcome`, `heartbeat.ack`, `server.status.ack`, `command.execute`, `command.ack`, and `command.result`.


Pairing and credential lifecycle is audited in `account_audit_events`. PostgreSQL enforces at most one unused pairing token and one active agent credential per server, including concurrent pairing attempts. The API records the last credential use time. A connection that stops heartbeating for 45 seconds is marked `stale`; a clean disconnect is marked `offline`.


### Agent Protocol integration tests

The API test suite includes a PostgreSQL-backed integration test that applies the repository migrations to an isolated test database and starts a local WebSocket listener. It verifies:

- one-time pairing token exchange and rejection of token reuse;
- authenticated WebSocket connection and protocol v1 hello/welcome handshake;
- heartbeat acknowledgement and persisted server status;
- connection fencing when a second socket replaces the first;
- rejection of stale socket updates without clearing the newer connection;
- credential revocation, pending pairing-token invalidation and rejection of new connections using the revoked credential.

Run it with `cargo test -p orvex-api pairing_websocket_handshake_heartbeat_status_and_revocation`. The CI workflow runs the complete workspace test suite against PostgreSQL 17.

This is an automated PostgreSQL-backed API integration test. The Container Build workflow also starts a real Paper 26.3 build 277 process with the plugin against a disposable staging stack. External hosting, public TLS ingress and long-running production behavior remain separate verification steps.


## Live server logs

- The Paper plugin sends bounded log batches over the authenticated Agent Protocol WebSocket using `server.logs`. The API acknowledges a batch only after its PostgreSQL transaction commits; retries reuse the batch ID and event IDs.
- `GET /api/v1/servers/{server_id}/logs?limit=100` requires the account-scoped `logs.read` permission. The limit is 1–200 and results are newest first.
- Log rows are scoped to the owning account and server. PostgreSQL enforces the account/server relationship and unique event IDs per server.
- Retention is bounded to seven days and the latest 10,000 records per server. The plugin keeps at most 500 unsent records in memory and sends batches of up to 20 entries.
- Each message is limited to 2 KiB. The plugin captures INFO and higher records from the Bukkit server logger, suppresses common chat-line formats, and masks IPv4 addresses and common credential-shaped values before transmission.
- Chat filtering is best-effort because third-party plugins may write arbitrary text to the server logger. Treat server logs as sensitive operational data and grant `logs.read` only to trusted staff.
- The Dashboard displays the latest 100 records and refreshes the snapshot every two seconds. This is a bounded history view, not host-file access or a complete copy of every file under the server directory.

## Remote Minecraft commands

- `POST /api/v1/servers/{server_id}/commands` requires `commands.execute` and accepts a single command string up to 256 characters. The target server must have a fresh online connection.
- `GET /api/v1/servers/{server_id}/commands` returns the latest 50 command records. `GET /api/v1/servers/{server_id}/commands/{command_id}` returns one account-scoped command and its execution state.
- Commands are stored in PostgreSQL with a 60-second deadline and an audit event. The Agent Gateway dispatches queued commands to the currently fenced Paper connection.
- Agent messages are `command.execute`, `command.ack`, and `command.result`. The API distinguishes queued, sent, running, succeeded, failed, expired and unknown states. Command results may include bounded plain-text output (up to 8 KiB and 100 lines), stored as `result_output` with an `output_truncated` flag.
- A Paper command acknowledgement means the plugin accepted the request for dispatch. A successful result means Bukkit accepted the command for dispatch; it is not proof that every command-specific side effect completed.
- Commands run through Paper's Bukkit console sender on the server main thread. The plugin does not expose the host operating system shell or arbitrary process execution.
- The API retries unfinished deliveries every 10 seconds with the same command UUID until the original 60-second deadline. The Paper plugin's durable journal prevents a repeated UUID from dispatching twice and returns the saved result. If the plugin restarts after recording `started` but before persisting completion, the result is `unknown` and the command is never replayed.
- Terminal command history is account-scoped and pruned on command creation: records older than seven days and records beyond the latest 500 terminal commands per server are deleted.

## Historical server metrics

- Every accepted `server.status` snapshot is stored in `server_metric_samples` in the same PostgreSQL transaction as the current status update.
- Samples include timestamp, online/max players, TPS, MSPT, JVM memory and uptime. The table is indexed by server and timestamp and cascades when a server is deleted.
- Ingestion prunes samples older than 30 days for the reporting server.
- `GET /api/v1/servers/{server_id}/metrics?range=24h` returns account-scoped five-minute buckets. `range=7d` returns 30-minute buckets.
- The endpoint requires `servers.read`, returns averages and sample counts, and responds with not found for servers outside the active account.
- The dashboard refreshes historical data every 60 seconds. Current status continues to refresh every 10 seconds.
- The staging smoke test verifies that a real Paper plugin status update appears in the historical metrics endpoint.


## Live player directory

- `GET /api/v1/servers/{server_id}/players`: returns the current online players for a server. Requires the `players.read` permission. The account scope comes from the authenticated session, never from a client-supplied account ID.
- Agent Protocol v1 accepts `players.snapshot` after the authenticated hello/welcome handshake. A snapshot includes a unique `snapshot_id`, `observed_at_ms`, and up to 200 players containing only a Minecraft UUID and username.
- The API validates usernames, rejects duplicate UUIDs and stale timestamps, and serializes writes against the active server connection. Acknowledgements are sent only after the transaction commits. Repeated or stale snapshots are acknowledged without overwriting newer presence.
- Players omitted from a newer complete snapshot are marked offline. Connection replacement, heartbeat timeout, disconnect, and credential revocation also mark the corresponding players offline.
- Presence records for offline players are pruned after 30 days. The feature does not store IP addresses, chat, inventory, or location.
