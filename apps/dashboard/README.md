# ORVEX Dashboard

React, TypeScript and Vite application for ORVEX account access.

## Routes

- `/` — entry page
- `/auth/register` — creates an ORVEX user and account
- `/auth/login` — signs in and opens the account dashboard
- `/auth/verify-email?token=...` — consumes a one-time email verification token
- `/auth/forgot-password` — requests a password reset email
- `/auth/reset-password?token=...` — consumes a one-time password reset token
- `/dashboard` — account overview for the active in-memory session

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

## Authentication and browser storage

- Registration submits display name, account name, email and password to the API.
- Login receives access and refresh tokens from the API.
- If the email has multiple active account memberships, the API returns the account choices only after password verification. The user selects an account, then the Dashboard repeats login with that account ID. The API verifies the password again before issuing a session.
- Access and refresh tokens remain in JavaScript memory only. They are not written to localStorage, sessionStorage, cookies or IndexedDB.
- The refresh token rotates when the access token is close to expiry while the Dashboard is open.
- Reloading the page ends the in-memory browser session. The user signs in again.
- Logout revokes the refresh token through the API.
- A persistent production browser session requires a same-origin backend-for-frontend (BFF) or API cookie-session implementation using HttpOnly, Secure and SameSite cookies. This Dashboard does not persist bearer tokens in browser storage.
