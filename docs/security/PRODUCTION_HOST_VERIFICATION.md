# ORVEX production host verification checklist

Status: prepared from the production Compose template on PR #16. This is a verification runbook, not evidence that a production host has passed. No host was accessed and no services were started.

Target release source: reviewed PR #16 commit `2072baa49f926bcc1e32b05c6f6a80d40f03b25e89295a464da5bd10ebb707d6`. Do not deploy this branch until the PR is approved and merged through the intended release process. Use the exact reviewed release commit and image digests.

## 1. Host identity and baseline

- [ ] Record host provider, region, instance ID, OS/version, architecture, kernel, CPU, RAM and storage layout.
- [ ] Confirm the host is dedicated to ORVEX or document all co-located workloads and resource reservations.
- [ ] Apply supported OS security updates and establish an update/reboot schedule.
- [ ] Confirm time synchronization is active and UTC timestamps are reliable.
- [ ] Confirm Docker Engine and Docker Compose plugin versions meet the release's tested requirements.
- [ ] Restrict Docker socket and sudo access to named administrators. Docker access is effectively host-root access.
- [ ] Confirm encrypted storage for database volumes, Caddy state, backup temporary files and host-level secret material.
- [ ] Document SSH access policy, key-only access, allowed admin source ranges, MFA at provider control plane, and emergency access.
- [ ] Record monitoring/alert recipient and incident owner.

Evidence: sanitized command output and host inventory. Never attach private keys, tokens, secret values or full environment files.

## 2. DNS, firewall and network

- [ ] Set production DNS A/AAAA records to the intended host and verify propagation.
- [ ] Allow inbound TCP 80 and 443 only for public application ingress, plus UDP 443 only if HTTP/3 is intentionally enabled.
- [ ] Keep 5432, 8080, 8088, 9090 and 3000 closed to public ingress. The latter two are loopback-only monitoring ports in the template.
- [ ] Confirm PostgreSQL, API and Worker have no published host ports.
- [ ] Confirm API metrics are not exposed through Caddy or Dashboard proxy.
- [ ] Check that Docker subnet 172.31.0.0/24 does not overlap host LAN, VPN, provider networks or other Docker networks.
- [ ] Confirm host outbound access is limited/documented for GHCR, ACME, SMTP (when enabled), OAuth providers (when enabled), and backup object storage.
- [ ] Confirm the configured reverse-proxy trust address matches the Dashboard's fixed backend address and cannot be reached by untrusted containers.

## 3. Release and image integrity

- [ ] Identify the approved release tag and source commit. Do not use a floating branch or `:latest`.
- [ ] Obtain the release workflow artifact containing API, Worker and Dashboard image digests.
- [ ] Verify artifact provenance and ensure all three image references match the same approved release version.
- [ ] Replace every Caddy, PostgreSQL, Prometheus, Alertmanager and Grafana placeholder with a reviewed immutable digest.
- [ ] Confirm GHCR authentication uses a least-privilege read-only package token, if packages are private. Keep the token outside `.env`.
- [ ] Record the three application image digests and infrastructure image digests in the deployment evidence.
- [ ] Run the repository preflight before pulling or starting services.

## 4. Secrets and filesystem permissions

- [ ] Materialize secrets using an approved host secret-management procedure. Do not commit secrets or paste values into tickets/logs.
- [ ] Confirm `.env` is root:root mode 0600.
- [ ] Confirm secret directory is root:10001 mode 0710.
- [ ] Confirm `postgres_password` is root:root mode 0400.
- [ ] Confirm other application secret files are root:10001 mode 0440.
- [ ] Confirm all secret paths are regular files, not symlinks.
- [ ] Confirm database password in `postgres_password` matches the URL-encoded password in `api_database_url`.
- [ ] Confirm JWT and TOTP encryption secrets are independent random values. Store a protected offline recovery copy of the TOTP key.
- [ ] Keep disabled OAuth provider IDs, redirect URIs and secret files empty. For an enabled provider, configure the complete triplet and exact HTTPS callback.
- [ ] Keep SMTP disabled until the provider acceptance procedure is completed. Enable the email profile only after real SMTP settings and credentials are installed.
- [ ] Keep monitoring disabled until Grafana password and HTTPS Alertmanager webhook are configured and tested.

## 5. Preflight and deployment

- [ ] Review `deploy/production/README.md`, `compose.yml`, `.env.example` and `preflight.sh` for the exact release commit.
- [ ] Run `sudo bash preflight.sh` and retain the success output.
- [ ] If enabling email, run `sudo bash preflight.sh --email`.
- [ ] If enabling monitoring, run `sudo bash preflight.sh --monitoring`, combined with `--email` only when email is enabled.
- [ ] Review `docker compose config --quiet` result; do not publish the rendered config because it can contain sensitive configuration.
- [ ] Pull digest-pinned images and start the stack under an approved maintenance/change window.
- [ ] Confirm all expected services are healthy and restart policies are active.
- [ ] Confirm only Caddy publishes public ports. Verify Docker network membership and host listeners.
- [ ] Capture image digests, service health, deployment timestamp and release commit.

## 6. Application acceptance

- [ ] Verify HTTPS certificate chain and hostname.
- [ ] Verify HTTP redirects to HTTPS and HSTS is present.
- [ ] Verify Dashboard loads and same-origin API readiness succeeds.
- [ ] Verify API readiness fails safely when PostgreSQL is unavailable, then recovers after DB health returns.
- [ ] Exercise registration, verification, login, logout, refresh rotation, password reset and account recovery in a controlled test account.
- [ ] Exercise role/permission checks with owner and non-owner staff test accounts.
- [ ] Exercise TOTP enrollment, challenge, replay rejection and recovery-code one-time use.
- [ ] Test each enabled OAuth provider end-to-end, including state/nonce/PKCE and callback URL. Do not count startup configuration validation as an OAuth acceptance test.
- [ ] Test SMTP delivery for verification, password reset, email change, invitations and login/security notifications. Confirm SPF, DKIM and DMARC alignment.
- [ ] Connect a disposable external Paper server using the release plugin and verify registration, authenticated server lifecycle and expected command/API flow.
- [ ] Verify logs do not contain passwords, bearer tokens, OAuth codes, TOTP secrets or full connection strings.

## 7. Backup and recovery acceptance

- [ ] Provision a dedicated non-root backup account and separate off-host Restic repository.
- [ ] Restrict object-storage credentials to the required bucket/prefix. Prefer instance identity over static credentials.
- [ ] Store Restic password, PGPASSFILE and AWS credentials as protected regular files with documented ownership/modes.
- [ ] Place temporary plaintext PostgreSQL dump storage on encrypted storage.
- [ ] Install and enable the systemd backup timer. Confirm first scheduled run succeeds.
- [ ] Confirm the uploaded snapshot is read back and archive validation succeeds.
- [ ] Configure alerting for missed and failed backups. Current app monitoring does not provide backup-job monitoring.
- [ ] Complete the external restore drill on a separate recovery host and empty target database.
- [ ] Record measured RPO and RTO. Compare them with targets approved by the product owner.
- [ ] Validate schema/migrations, key table aggregates, constraints, indexes and a read-only application health check after restore.
- [ ] Keep production traffic and production provider credentials out of the recovery environment.

## 8. Operational readiness

- [ ] Test host reboot and automatic service recovery.
- [ ] Test PostgreSQL restart and application reconnection.
- [ ] Test Caddy certificate renewal in a controlled manner.
- [ ] Test restore from the latest off-host snapshot.
- [ ] Verify disk, memory, CPU and database-volume alert thresholds.
- [ ] Verify API 5xx/latency, Worker batch failures/retries and stale Worker activity alerts.
- [ ] Add and test backup-job, TLS expiry, queue-depth and SMTP-provider delivery monitoring. These are documented gaps in the current template.
- [ ] Document incident contacts, credential rotation, rollback, restore and data-retention procedures.
- [ ] Schedule independent security assessment and legal/license review.
- [ ] Define signed release artifact and provenance requirements before public release.

## 9. Go / no-go record

A production launch is **NO-GO** while any of these remain unverified: host baseline, firewall exposure, immutable image references, secret permissions, HTTPS, core auth/authorization acceptance, enabled provider flows, off-host backup, external restore, monitoring/alert delivery, rollback and incident ownership.

Record each item as PASS / FAIL / NOT RUN, with timestamp, operator, release commit, evidence reference and remediation owner. Never mark a test PASS based only on CI when it requires the real host or external provider.

## Current evidence boundary

- PR #16 exact head `2072baa49f926bcc1e32b05c6f6a80d40f03b25e89295a464da5bd10ebb707d6` has 11 successful checks, including disposable staging and encrypted PostgreSQL backup/restore.
- This does not establish host configuration, DNS/firewall, real SMTP delivery, browser-based OAuth, off-host object storage, external recovery, provider alert delivery or independent security review.
- No production deployment, host access or external restore was performed while preparing this checklist.
