# ORVEX production deployment template

This is a single-host production topology template. It does not deploy anything by itself and it is not a substitute for an infrastructure/security review.

## Network layout

- Caddy is the only service publishing host ports. It terminates HTTPS and obtains/renews certificates through ACME.
- Dashboard Nginx emits a Content-Security-Policy: scripts and API connections are same-origin only; styles allow the current Google Fonts stylesheet and inline style attributes used by the responsive metrics UI; fonts are limited to Google Fonts and local assets.
- Dashboard is reachable by Caddy on the edge network and reaches API through the private backend network.
- API, PostgreSQL and the optional worker have no published host ports.
- PostgreSQL is attached only to an internal Docker network. There is no public database listener.
- API metrics are not routed through the Dashboard proxy.
- The Dashboard has a fixed backend address (172.31.0.10), which is the only trusted reverse-proxy peer configured in the API.

Open TCP ports 80 and 443 on the host firewall. Do not open 5432, 8080 or 8088. Check that 172.31.0.0/24 does not overlap with the host LAN, VPN or other Docker networks before deployment. Change the backend subnet and Dashboard address together if it overlaps.

## Secrets

The API and worker support NAME_FILE variables. The process reads the secret from the mounted file at startup. Compose mounts secrets under /run/secrets; secret values are not placed in the container environment or Compose command line.

Provision these files using a host secret manager or a controlled offline procedure. Do not commit them:

| File | Contents |
| --- | --- |
| secrets/postgres_password | PostgreSQL password, generated as hex |
| secrets/api_database_url | Full URL: postgres://orvex:URL_ENCODED_PASSWORD@postgres:5432/orvex |
| secrets/jwt_secret | At least 32 random bytes, base64 or plain text |
| secrets/totp_encryption_key | Base64 encoding of exactly 32 random bytes |
| secrets/smtp_password | SMTP account password, required when enabling the email profile |
| secrets/google_client_secret | Google OAuth client secret. Keep empty while Google sign-in is disabled. |
| secrets/discord_client_secret | Discord OAuth client secret. Keep empty while Discord sign-in is disabled. |
| secrets/telegram_client_secret | Telegram OAuth client secret. Keep empty while Telegram sign-in is disabled. |
| secrets/grafana_admin_password | Grafana administrator password. Required only for the monitoring profile. |
| secrets/alertmanager_webhook_url | HTTPS webhook URL for Alertmanager. Required only for the monitoring profile. Treat it as a credential. |

The PostgreSQL password and API database URL must contain the same password. URL-encode reserved characters in the URL. Use independent random values for database, JWT and TOTP secrets. The Compose file-backed secrets are bind-mounted, so Docker Compose does not remap their UID/GID/mode. Set the directory to root:10001 mode 0710. Set postgres_password to root:root mode 0400 because the PostgreSQL entrypoint reads it as root. Set api_database_url, jwt_secret, totp_encryption_key, smtp_password, all three OAuth client-secret files, grafana_admin_password and alertmanager_webhook_url to root:10001 mode 0440 so the ORVEX UID/GID 10001 process can read them. Use a dedicated host group with GID 10001 and no unrelated human members. Add the deployment account to this group so it can traverse the secrets directory and read the application secret files. The PostgreSQL password remains root-only. The preflight checks these exact ownership and permission values. It also requires `.env` to be owned by root:root with mode 0600. Keep an encrypted offline recovery copy of the TOTP key and database credentials. Rotate credentials through a planned maintenance procedure, not by replacing files without coordinating dependent services.

The API, Worker and Dashboard images are published by the tag-triggered release workflow to GHCR. Production Compose consumes only immutable digest references. If the GHCR packages are private, authenticate the host with a least-privilege token that has `read:packages`; never put the token in `.env`. The release artifact records image digests and source commit labels. The Compose secrets in this template are file-backed Docker secrets. A host secret manager should materialize the files before Compose starts. This is not a remote secret-manager integration and Docker standalone file-backed secrets are not encrypted at rest by Docker. Protect the host disk and secret directory.

OAuth client-secret files are mounted read-only into the API. Keep a disabled provider's secret file empty and leave its client ID and redirect URI empty. To enable a provider, populate its client-secret file and set its client ID and exact HTTPS callback URL in .env. Configure all three values together. The API rejects partial provider configuration at startup. Callback URLs must match the provider console and use the exact path /api/v1/auth/oauth/<provider>/callback.

## Configure

1. Copy .env.example to .env, keep `ORVEX_SECRETS_DIR` aligned with the directory holding every Compose secret, and set the real domain and ACME contact. Protect `.env` as root:root mode 0600 (`sudo chown root:root .env && sudo chmod 0600 .env`). The preflight rejects weaker permissions.
2. Create a version tag (`v0.1.0`, for example) for the reviewed release commit. The `Release container images` workflow builds API, Worker and Dashboard, publishes them to GHCR, and uploads an `orvex-release-image-lock-*` artifact with digest-pinned references. Download that artifact and copy its three `ORVEX_*_IMAGE` values into `.env`. Set `ORVEX_RELEASE` to the same version without the leading `v`. Replace Caddy, PostgreSQL, Prometheus, Alertmanager and Grafana placeholders with verified immutable `name:tag@sha256:<64 hex>` references. Do not deploy placeholders.
3. Create the secret files listed above. Generate secrets with a cryptographically secure random generator. Create empty `secrets/grafana_admin_password` and `secrets/alertmanager_webhook_url` files when monitoring is disabled. When enabling monitoring, set a unique Grafana password and put the HTTPS webhook URL on one line in `secrets/alertmanager_webhook_url`. The receiver must accept the standard Alertmanager webhook JSON payload. Keep the URL secret.
4. Confirm DNS A/AAAA records point to this host and inbound TCP 80/443 are allowed.
5. Confirm the backend subnet does not overlap with existing networks.
6. Set the secret directory to root:10001 mode 0710, postgres_password to root:root mode 0400, and the remaining secret files to root:10001 mode 0440.
7. Run sudo bash preflight.sh. It validates image digests, file permissions and the Compose model without starting services.

Pull and start:

    docker login ghcr.io -u YOUR_GITHUB_USERNAME
    docker compose --env-file .env -f compose.yml pull
    docker compose --env-file .env -f compose.yml up -d
    docker compose --env-file .env -f compose.yml ps
    docker compose --env-file .env -f compose.yml logs -f caddy api dashboard postgres

Enable email delivery only after replacing the SMTP example values in `.env`, setting the SMTP account password in `secrets/smtp_password`, and applying the documented file permissions. Validate the email profile before starting it:

    sudo bash preflight.sh --email
    docker compose --env-file .env -f compose.yml --profile email up -d --build

## Private monitoring profile

The optional monitoring profile runs Prometheus, Alertmanager and Grafana on the internal backend network. Prometheus scrapes API `/metrics` and the email Worker on port 9090, evaluates alert rules and forwards firing/resolved alerts to Alertmanager. Alertmanager sends grouped notifications to the configured HTTPS webhook receiver. The Worker exposes `/health/live`, database-backed `/health/ready`, and Prometheus counters for batch errors, claimed/published/retried events, lease loss, repeated delivery retries and the last completed batch timestamp. Docker marks the Worker unhealthy when PostgreSQL readiness fails.

Create `secrets/grafana_admin_password` with a unique strong password and put the HTTPS receiver URL in `secrets/alertmanager_webhook_url`. Apply root:10001 ownership and mode 0440 to both files. Validate and start both profiles:

    sudo bash preflight.sh --email --monitoring
    docker compose --env-file .env -f compose.yml --profile email --profile monitoring up -d --build

Grafana is bound to host loopback port 3000 and Prometheus to loopback port 9090. Do not expose either port in the firewall. For remote administration, use an SSH tunnel to the host. Open Grafana at http://127.0.0.1:3000 after connecting the tunnel. Alertmanager is private on the backend network and has no published host port. Configure an HTTPS webhook endpoint that accepts the standard Alertmanager webhook payload. The URL is read from the file-backed secret and is never placed in Compose environment variables. Test delivery with a controlled alert before production. Worker metrics are process-local counters and reset after restart. Queue depth, SMTP provider delivery confirmation, backup and TLS monitoring are not yet instrumented.

## Verification and recovery

- Verify the Dashboard loads over HTTPS and the certificate chain is valid.
- Verify HTTP redirects to HTTPS and HSTS is present.
- Verify the Dashboard can reach API readiness through its same-origin proxy.
- Verify PostgreSQL and API have no published host ports.
- Verify API metrics are not reachable from the public network.
- Test registration, email verification, password reset and every enabled OAuth callback.
- Complete a Paper plugin connection test from a disposable external Paper server.
- Configure the encrypted PostgreSQL backup job from deploy/backup and perform a restore drill on the target host.
- Test certificate renewal, host restart, database restart and recovery from the latest backup.

The backup job and this deployment stack are separate. Do not assume that a running database volume is a backup.

## Remaining production gates

- Use a managed secret manager with audit/rotation policy for a multi-host or team-operated environment.
- Configure off-host encrypted backups and prove restoration.
- Configure a production HTTPS webhook receiver and test Alertmanager delivery.
- Add backup-job, TLS certificate, queue-depth and SMTP-provider monitoring. Current Prometheus rules evaluate API/Worker scrape health, API 5xx rate, API p95 latency, Worker batch errors, repeated delivery retries and stale batch completion.
- Complete a third-party security review and provider-specific OAuth/SMTP tests.
- Pin and review all image digests before each release.
- Review firewall, SSH access, host patching, Docker daemon access and encrypted host storage.
- No production deployment or provider credentials are included in this repository change.
