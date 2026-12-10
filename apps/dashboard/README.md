# ORVEX Dashboard

React, TypeScript and Vite application for ORVEX account access.

## Routes

- `/` — entry page
- `/auth/register` — creates an ORVEX user and account
- `/auth/login` — signs in with email/password or a configured external provider, including the second-factor challenge when TOTP is enabled
- `/auth/oauth/callback` — exchanges a one-time social login ticket, handles account selection and completes any required TOTP challenge
- `/auth/verify-email?token=...` — consumes a one-time email verification token
- `/auth/confirm-email-change?token=...` — confirms a requested primary email change and ends existing refresh sessions
- `/auth/forgot-password` — requests a password reset email
- `/auth/reset-password?token=...` — consumes a one-time password reset token
- `/dashboard` — profile, team, invitations and role overview for the restored browser session
- `/dashboard/monitoring` — live monitoring for connected Paper servers, including TPS, MSPT, players, JVM memory, uptime and last update time
- `/auth/accept-invitation?token=...` — sign in with the invited email and accept a single-use account invitation

## Development

```bash
npm install
npm run dev
```

## Build

```bash
npm run typecheck
npm run build
```

## API connection

Set `VITE_ORVEX_API_BASE_URL` to the API origin, without a trailing slash. When omitted, the Dashboard calls the API on the same origin under `/api/v1`.

For a separately hosted API, add the exact Dashboard origin to the API's `ORVEX_CORS_ALLOWED_ORIGINS` allowlist.

## Account management

- Edit the personal display name and view the verified email address.
- Request a primary email change after re-entering the current password. The current address stays active until the new address is confirmed.
- View account members, their active/suspended state and assigned roles when permitted.
- Create and revoke seven-day email invitations. An invitation may assign a custom initial role or leave the member without a role.
- Create custom roles. New roles start without permissions.
- Configure each custom role's permissions individually from the permission catalog.
- Assign custom roles to existing account members when authorized.
- Suspend and reactivate members with a required reason. Suspension revokes refresh sessions scoped to the account.
- Remove a member from the current account with a confirmation and required reason. Their global ORVEX user and other account memberships are unaffected.
- Owner and the current user are protected from member lifecycle actions. The API enforces these rules regardless of Dashboard visibility.
- View the account-scoped member lifecycle audit history when granted `audit.read`, including actor, target, required reason and timestamp.
- View role creation, permission changes, and member role assignments/removals in a separate account audit stream, including actor, target role and structured change details.
- Both audit streams load 50 entries at a time and support stable cursor-based loading of older entries.
- All member lifecycle operations are recorded in the account audit table.
- Invitation acceptance requires a signed-in, email-verified account whose address matches the invitation.

## Email address changes

- The account profile section accepts a new email address and the current password.
- ORVEX emails a one-time confirmation link to the new address and a security notice to the current address.
- The new address becomes primary only after confirmation. Confirmation revokes all refresh sessions, so the user signs in again.
- The confirmation link expires after 30 minutes and can be used once.

## Authentication and browser storage

- Registration submits display name, account name, email and password to the API.
- Login receives an access token in JSON only after password and any enabled TOTP/recovery-code challenge succeed. The API sets the refresh token as an HttpOnly cookie.
- Sign in with configured Google or Discord providers. A verified provider email can create a new ORVEX account or link to an existing verified email.
- Telegram sign-in is available after linking Telegram from the account's "Способи входу" section. Telegram's OIDC profile does not provide an email address, so it cannot create a new email-based ORVEX account by itself.
- In "Способи входу", connect one identity per provider. An identity already linked to another ORVEX user cannot be attached again.
- Social login still enforces account selection and TOTP when required. The Dashboard exchanges a short-lived, one-use HttpOnly ticket and never receives provider access tokens.
- Enable TOTP in the account security section after confirming the current password. Add the displayed Base32 key to an authenticator app and confirm setup with a six-digit code within 15 minutes. Setup allows five failed code attempts. After activation, save the ten one-time recovery codes. Disabling TOTP requires the current password and a valid TOTP or unused recovery code.
- If the email has multiple active account memberships, the API returns the account choices only after password verification. The user selects an account, then the Dashboard repeats login with that account ID. The API verifies the password again before issuing a session.
- The access token remains in JavaScript memory only. It is not written to localStorage, sessionStorage or IndexedDB.
- The refresh token is held in a host-only HttpOnly, Secure, SameSite=Lax cookie set by the API. JavaScript cannot read it.
- The Dashboard restores the session after reload by calling the refresh endpoint with credentials enabled.
- The API rotates the refresh cookie and the Dashboard renews the access token before expiry.
- Browser tabs coordinate refresh rotation with the Web Locks API when supported, preventing concurrent refresh requests from racing over the same cookie.
- Logout revokes the server-side refresh session and clears the cookie.
- Login, refresh and logout require an exact Origin match. Configure `ORVEX_CORS_ALLOWED_ORIGINS` with the Dashboard's full origin.
- Dashboard and API should be on the same site, such as subdomains of one domain. For unrelated sites, use a same-origin reverse proxy or BFF.


The account audit section also displays security events: successful and failed sign-ins, sign-ins from a previously unseen User-Agent signature (`auth.login_new_browser`), session rotation and logout, password changes and recovery, and email verification. Access is controlled by the `audit.read` permission. A changed User-Agent is only a signal, not proof of a new physical device. Secret credentials are never rendered in audit details.


## Active sessions

- The account Dashboard displays the current session and other active sessions with creation time, last activity, expiry and browser User-Agent when available.
- Users with `sessions.manage` can revoke another active session. The current session is ended through logout.
- Session data is account-scoped and returned only for the authenticated user. User-Agent is informational and may be missing or changed by a client.


## Profile preferences

- The personal profile editor supports a display name and a built-in initials avatar with six color presets.
- Theme options are dark, light and system. System follows the browser operating system preference.
- Preferred language can be saved as Ukrainian, English or Russian. The selected locale is applied to the document language metadata; full screen-by-screen translation is not yet complete.
- Preferences are stored in the user's PostgreSQL profile and are restored when the Dashboard loads.


## Dashboard localization

The Dashboard supports Ukrainian (`uk`), English (`en`) and Russian (`ru`). The selected locale is stored in the user's PostgreSQL profile, applied immediately in the current interface, and restored after the profile loads. Text labels, form hints, status messages and supported accessibility attributes use the local translation catalog in `src/i18n.ts`. Unknown API error messages remain as returned by the API; known interface messages are localized.


## Automated tests

Run the Dashboard tests with:

```bash
npm test
```

The API error translation tests run on Node.js 22 using the built-in test runner. They cover every registered stable API error code in Ukrainian, English and Russian, plus unknown-code and missing-code fallback behavior.


## Paper server connection

The Dashboard now has a **Connected servers** section.

- Create a server with `POST /api/v1/servers`. The response includes a one-time pairing token valid for 10 minutes.
- Copy the token into `plugins/ORVEX/config.yml` on the Paper server and set `api-url`.
- Start Paper. The ORVEX plugin exchanges the pairing token for a server-specific credential and clears the one-time token from its config.
- The Dashboard lists connection state, Paper/Minecraft/plugin versions, last heartbeat, player count, and available JVM metrics.
- Generate a replacement token if the original expires. Revoke the agent credential to disconnect the server.
- Pairing tokens and server credentials are shown only when issued. The API stores only SHA-256 hashes.

The first Paper plugin release targets Paper 1.21.4 and Java 21. It reports server status and maintains an outbound WebSocket connection. Users with `commands.execute` can submit a Minecraft command from the monitoring card and follow its queued, sent, running, succeeded, failed, expired or unknown state. Captured command feedback is available in a collapsible output panel, limited to 8 KiB and 100 lines per command. Commands are dispatched by Bukkit on the Paper main thread, never through the host operating-system shell.

## Server monitoring

The dedicated `/dashboard/monitoring` route displays live metrics for every server the account can read. Data refreshes every 10 seconds without overlapping requests.

Users with the `logs.read` permission also see the server log panel. It displays the latest 100 records and refreshes every two seconds. The API retains up to seven days and 10,000 records per server.

- Connection state, Paper and Minecraft versions, and last agent update.
- TPS, MSPT, online/max players, JVM memory used/maximum, and server uptime.
- TPS health: 18 or higher is healthy, 15–17.9 is degraded, below 15 is critical.
- MSPT health: up to 50 ms is healthy, above 50 through 75 ms is elevated, above 75 ms is high load.
- Missing metrics are shown as unavailable instead of being treated as zero.
- JVM memory usage includes a bounded percentage indicator.
- Each server card includes historical charts for TPS, MSPT or RAM usage. Select a 24-hour or 7-day range and switch the metric shown on the chart.
- History is sampled whenever the Paper agent sends a status update. The API aggregates samples into five-minute buckets for 24 hours and 30-minute buckets for seven days.
- Samples older than 30 days are pruned during status ingestion. Historical values are averages for TPS, MSPT, memory and online players. The maximum player limit is retained per bucket.
- The history endpoint is `GET /api/v1/servers/{server_id}/metrics?range=24h|7d`. It is account-scoped, requires `servers.read`, and returns aggregated buckets rather than raw samples.
- Monitoring requires the `servers.read` permission. The API remains the source of truth; the Dashboard does not synthesize missing server telemetry.

The staging smoke test checks the authenticated current-status payload, the historical metrics API response after a real Paper plugin sends telemetry, and the Dashboard monitoring route served by the SPA fallback.
