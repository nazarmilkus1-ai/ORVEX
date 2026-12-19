# ORVEX release-readiness security review — 2026-12-19

## Scope and method

Static review of the integrated candidate at PR #16 HEAD `22abc600c047b352c65055198b8b3c39f240a8da74a80d81e00225bb2ff17da3`. Reviewed authentication middleware, identity flows, production Compose/Caddy/Nginx configuration, production preflight, PostgreSQL backup/restore scripts, migration release order, and exact-head CI results.

This is an engineering review, not an independent penetration test, formal security audit, legal opinion, or production deployment approval.

## Verified controls

- Access tokens use HS256 with issuer, audience, and expiry validation. Access lifetime is 15 minutes.
- Authenticated requests perform a live database lookup for active account membership, permissions, and a non-revoked, non-expired refresh session. Permission changes and session revocation therefore affect subsequent requests.
- Refresh tokens are opaque random values stored as hashes, delivered in a `__Host-` cookie with Secure, HttpOnly, SameSite=Lax and Path=/ attributes. Refresh rotation and reuse handling are implemented.
- Passwords use Argon2id via the Argon2 crate defaults, with a 12-character minimum and 1024-byte maximum. Password reset/change revoke active refresh sessions.
- TOTP secrets are encrypted with AES-256-GCM. Accepted TOTP steps are tracked to prevent replay. Recovery codes are one-time hashes. Login and 2FA challenges have bounded attempts.
- Login has per-email and per-source throttling. Registration has a per-source request limit. OAuth authorization uses state, nonce, PKCE, short-lived persisted state and one-time state consumption.
- Production containers use digest-pinned images, read-only filesystems, dropped capabilities, no-new-privileges, resource limits, segmented networks and file-backed secrets with ownership/mode checks.
- Backup uses Restic encryption, validates the uploaded snapshot by reading it back, checks the PostgreSQL archive, applies retention, and runs repository integrity checks. Restore requires an explicit snapshot and a separately provisioned empty target; it does not use destructive `--clean` or `--create`.
- Exact-head PR #16 CI and disposable Paper 26.3 staging passed, including Rust, Dashboard, Paper plugin, container builds, SBOM/runtime audit, Compose/preflight, backup/restore, migrations and identity/server lifecycle.

## Finding

### MEDIUM — Email-triggering identity endpoints lack source-level throttling

**Evidence:** `apps/api/src/identity.rs` — `request_password_reset` accepts only application state and the email payload, then calls `reserve_email_request`. That helper limits each normalized email/action to five requests per day and one request per 60 seconds. Unlike login and registration, the reset-request path does not resolve the client IP or reserve a source-IP quota. The production Caddyfile contains no request-rate policy.

**Impact:** A caller distributing requests across many distinct email addresses can generate a large volume of reset outbox events and email work while remaining below each individual email's quota. This becomes relevant when the optional email worker is enabled. The same pattern should be checked on resend-verification and other public email-triggering routes.

**Recommendation:** Add a database-backed source quota for public email-triggering endpoints, using the trusted-proxy IP resolution already used by login/registration. Keep the per-email quota as a separate control. Add integration tests for source limits, proxy spoofing, and concurrent requests before enabling public SMTP delivery.

**Disposition:** Open. No change made in this review. Do not enable public email delivery until the source-level quota is implemented and tested, or an equivalent independently verified edge rate limit is in place.

## Release gates still open

1. Resolve the finding above before enabling SMTP for public traffic.
2. Run an independent application and infrastructure security assessment. CI is not a penetration test.
3. Configure real OAuth provider credentials, exact redirect URIs, SMTP relay, TLS domain and operational alert destinations. Exercise each enabled integration against its real provider.
4. Perform a restore drill against a separately provisioned environment using the intended off-site backup repository and credentials. Record recovery time and data-loss point.
5. Verify production secrets, host firewall, ingress exposure, backups, monitoring, alert delivery, patch process and incident access on the actual host.
6. Resolve remaining container license/manual-review items. SBOM generation and notice delivery do not equal legal clearance.
7. Establish signed release artifacts and provenance/attestation verification before distributing production images or the Paper plugin.

## Decision

The integrated candidate has strong automated checks and useful production controls, but it is **not yet approved for public production use**. The email source-throttling gap and operational/independent-review gates remain open. No production deployment or merge to `main` is authorized by this document.
