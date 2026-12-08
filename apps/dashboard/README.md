# ORVEX Dashboard

Initial React + TypeScript dashboard shell for account verification and password recovery.

## Routes

- `/` — entry page
- `/auth/verify-email?token=...` — consumes a one-time email verification token
- `/auth/forgot-password` — requests a password reset email
- `/auth/reset-password?token=...` — consumes a one-time password reset token
- `/auth/login` and `/auth/register` — temporary route placeholders until the full session flow is connected

## Development

```bash
npm install
npm run dev
```

## Production build

```bash
npm run build
```

Set `VITE_ORVEX_API_BASE_URL` when the API is hosted on a different origin. When omitted, the dashboard calls the API on the same origin under `/api/v1`.

The dashboard does not persist access or refresh tokens in browser local storage. Session handling will be implemented with the dedicated authentication flow.
