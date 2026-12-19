# ORVEX provider integration acceptance

This runbook is for a controlled staging environment. It does not claim that a real SMTP relay or OAuth provider has been tested. Do not use production credentials or real customer accounts during the first pass.

## Preconditions

- Deploy the exact reviewed API, Dashboard and Worker image digests to an isolated staging stack.
- Use a dedicated staging domain with valid HTTPS and no production cookies.
- Use separate provider applications and SMTP credentials created for staging.
- Keep credentials in the configured secret files. Never paste them into issues, logs, CI output or this checklist.
- Confirm database backups and a tested staging restore point before changing provider configuration.
- Record the commit SHA, image digests, provider names, test date and pass/fail result. Redact email addresses and all tokens.

## SMTP acceptance

### Configuration

- Set `ORVEX_SMTP_RELAY`, `ORVEX_SMTP_PORT`, `ORVEX_SMTP_USERNAME` and `ORVEX_EMAIL_FROM` to values supplied by the provider.
- Put the SMTP password in `secrets/smtp_password`; verify the documented owner and mode.
- Confirm `ORVEX_PUBLIC_BASE_URL` resolves to the staging HTTPS origin. Production Compose derives it from `ORVEX_DOMAIN`.
- Run `sudo bash preflight.sh --email` before starting the Worker profile.
- Start the Worker using the digest-pinned image. Do not build an unpinned image on the production host.
- Confirm Worker readiness and metrics are reachable only on the private monitoring network.

### Functional checks

Use a dedicated test mailbox and perform each operation once:

1. Register a staging account. Confirm a verification email arrives and its link verifies the account.
2. Request password reset. Confirm the link expires as configured and a second use is rejected.
3. Request an email change. Confirm the new address receives the confirmation link and the current address receives the security alert.
4. Complete the email change. Confirm the previous address receives the completion alert.
5. Create a staff invitation. Confirm the recipient receives the invitation and an expired/used invitation is rejected by the API.
6. Trigger a new-browser login alert using a controlled test session.

For every message, verify sender, recipient, subject, HTTPS link host, token single-use behavior, expiry, and absence of secrets in application logs. Confirm the provider accepted the message and the mailbox received it. A successful outbox acknowledgement alone is not proof of inbox delivery.

### Transport and deliverability

- Verify the SMTP provider's TLS policy and certificate validation from the staging host.
- Confirm the sender domain's SPF and DKIM records with the provider.
- Configure DMARC according to the domain owner's policy. Start with monitoring before enforcing a restrictive policy.
- Check provider suppression, bounce and complaint dashboards.
- Verify rate limits and daily sending quotas with the provider.
- Document duplicate-message behavior. The outbox is at-least-once, so a timeout after provider acceptance can result in a duplicate email.
- Confirm provider credentials can be rotated without exposing them in environment dumps or logs.

## OAuth acceptance

Configure one staging application per provider. Use the exact callback path:

- Google: `https://<staging-host>/api/v1/auth/oauth/google/callback`
- Discord: `https://<staging-host>/api/v1/auth/oauth/discord/callback`
- Telegram: `https://<staging-host>/api/v1/auth/oauth/telegram/callback`

For each enabled provider:

1. Set the client ID and redirect URI together in the staging environment.
2. Store the client secret in the matching secret file.
3. Restart the API and confirm startup accepts the complete provider configuration.
4. Complete a first-time sign-in with a dedicated test identity.
5. Repeat sign-in and confirm the existing identity is reused without creating duplicate users.
6. Deny consent and confirm the user receives a safe failure state.
7. Alter the callback URI in a test configuration and confirm startup rejects it.
8. Replay a previously consumed OAuth state and confirm the callback rejects it.
9. Confirm state, nonce and PKCE validation through the complete provider flow.
10. Confirm account linking requires the intended authenticated session and does not silently merge accounts solely because email strings match.
11. Confirm a disabled provider is absent from the sign-in UI and its callback cannot establish a session.
12. Review API logs and browser network traces for leaked authorization codes, tokens, client secrets or state values.

Provider console settings must match the configured callback exactly, including scheme, hostname, path and trailing-slash behavior.

## Evidence and exit criteria

Mark a provider complete only when all applicable checks pass on the same recorded commit and staging configuration. Attach sanitized provider delivery/event IDs, HTTP result codes, timestamps and CI run links. Do not attach message bodies, access tokens, refresh tokens, OAuth codes, client secrets or personal mailbox contents.

A provider is not production-approved when only configuration parsing or Compose validation has passed. Production approval also requires owner-controlled provider credentials, a successful real staging round trip, deliverability checks, alerting for provider failures, and a documented credential-rotation owner.

## Current status

- CI validates production Compose, secret-file permissions and configuration preflight.
- Disposable staging exercises Identity registration and verification state transitions by reading the outbox token from PostgreSQL. It does not send mail through an external SMTP provider.
- OAuth provider configuration is validated by API startup. Current disposable staging does not complete browser-based OAuth flows against Google, Discord or Telegram.
- Real SMTP delivery, sender-domain deliverability and real OAuth callbacks remain external release gates.
