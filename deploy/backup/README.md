# ORVEX PostgreSQL backup and restore

This procedure creates encrypted PostgreSQL logical backups in a Restic repository. Restic supports local repositories and S3-compatible object storage. For production, use an off-site S3-compatible bucket with private access, TLS, versioning/object lock where supported, and credentials restricted to the backup prefix.

The backup contains the ORVEX database schema and data. It does not back up the host, container images, application binaries, TLS certificates, or external provider credentials. Provision PostgreSQL roles and the application runtime separately.

## Requirements

- PostgreSQL client tools. Use pg_dump/pg_restore from the same major version as the server or a newer supported client.
- Restic.
- jq, used to capture the exact snapshot ID emitted by Restic after each backup.
- flock and standard Linux utilities.
- A dedicated PostgreSQL backup account with the privileges required to read all application tables and sequences.
- A protected libpq service file and a mode-0600 password file.
- A Restic repository and a password file.
- S3 credentials with access limited to the selected backup bucket/prefix, stored in a separate mode-0600 AWS shared credentials file. An instance role is preferred when available. Restic repository encryption is enabled by default.

## Configure

1. Create a dedicated service account and directories:

   ```bash
   sudo useradd --system --home /var/lib/orvex-backup --shell /usr/sbin/nologin orvex-backup
   sudo install -d -o orvex-backup -g orvex-backup -m 0700 /var/lib/orvex-backup
   sudo install -d -o orvex-backup -g orvex-backup -m 0700 /var/lib/orvex-backup/tmp
   sudo install -d -o orvex-backup -g orvex-backup -m 0700 /var/cache/orvex-backup
   sudo install -d -o orvex-backup -g orvex-backup -m 0700 /run/orvex-backup
   sudo install -d -o root -g orvex-backup -m 0750 /etc/orvex
   ```

2. Install and edit the PostgreSQL connection files. The service file contains host/database/user settings only. Passwords live in the separate PGPASSFILE:

   ```bash
   sudo install -o root -g orvex-backup -m 0640 deploy/backup/pg_service.conf.example /etc/orvex/pg_service.conf
   sudo install -o orvex-backup -g orvex-backup -m 0600 /dev/null /etc/orvex/pgpass
   sudoedit /etc/orvex/pg_service.conf
   sudoedit /etc/orvex/pgpass
   ```

   Add one password-file entry per database using `host:port:database:user:password`. Escape colons and backslashes in passwords with a backslash. Keep the password file owned by the backup service account with mode 0600. Configure both `orvex-backup` and `orvex-restore` services. Neither file belongs in source control. Do not set `PGPASSWORD` or put database passwords in process arguments.

3. Create an AWS shared credentials file when the host does not use an instance role. Use the standard INI format. Keep it owned by the backup service account with mode 0600. Do not put static AWS credentials in environment variables or backup.env:

   ```ini
   [default]
   aws_access_key_id = REPLACE_WITH_ACCESS_KEY
   aws_secret_access_key = REPLACE_WITH_SECRET_KEY
   ```

   ```bash
   sudo install -o orvex-backup -g orvex-backup -m 0600 /dev/null /etc/orvex/aws-credentials
   sudoedit /etc/orvex/aws-credentials
   ```

   Restrict the credentials to the required bucket/prefix. Set `AWS_SHARED_CREDENTIALS_FILE` in backup.env, or omit it when using an instance role. The scripts reject AWS secret environment variables. AWS credentials and Restic password files must be regular files, not symlinks, owned by the backup service account, and set to mode 0600. The scripts enforce all three checks before accessing the repository.

4. Copy backup.env.example to /etc/orvex/backup.env. Set the service names, file paths, Restic repository and retention values. Protect it:

   ```bash
   sudo chown root:orvex-backup /etc/orvex/backup.env
   sudo chmod 0640 /etc/orvex/backup.env
   ```

5. Create a strong Restic repository password file. Keep a separate recovery copy in an approved password vault or offline secure store. The file must be a regular, non-symlink file owned by the backup service account with mode 0600. Losing this password makes the encrypted backups unrecoverable.

   ```bash
   openssl rand -base64 48 | sudo tee /etc/orvex/restic-password >/dev/null
   sudo chown orvex-backup:orvex-backup /etc/orvex/restic-password
   sudo chmod 0600 /etc/orvex/restic-password
   ```

6. Initialize the repository exactly once. Run as the backup service account with the protected environment:

   ```bash
   sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic init'
   ```

   Do not run init automatically from backup.sh. A wrong repository URL must fail closed rather than silently creating an empty repository.

## Schedule

Install the systemd units and adjust /opt/orvex to the checked-out release directory:

```bash
sudo install -m 0644 deploy/backup/orvex-postgres-backup.service /etc/systemd/system/
sudo install -m 0644 deploy/backup/orvex-postgres-backup.timer /etc/systemd/system/
sudo install -m 0644 deploy/backup/orvex-postgres-backup-alert@.service /etc/systemd/system/
sudo install -m 0644 deploy/backup/orvex-postgres-backup-watchdog.service /etc/systemd/system/
sudo install -m 0644 deploy/backup/orvex-postgres-backup-watchdog.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now orvex-postgres-backup.timer orvex-postgres-backup-watchdog.timer
sudo systemctl start orvex-postgres-backup.service
sudo systemctl status orvex-postgres-backup.service
sudo systemctl list-timers orvex-postgres-backup.timer orvex-postgres-backup-watchdog.timer
```

The default schedule runs daily at 02:30 UTC with up to 15 minutes of randomized delay. The default retention keeps 7 daily, 4 weekly and 12 monthly snapshots. Review these values against the recovery-point and storage-cost requirements.

The backup and watchdog services run as a dedicated non-root account with systemd filesystem and privilege restrictions. Ensure that the service account can reach PostgreSQL and the object-storage endpoint. Set `ORVEX_BACKUP_MAX_AGE_HOURS` in backup.env. The default example uses 26 hours, allowing for the daily schedule and its randomized delay.

## Verify backups

Every backup:
- creates a PostgreSQL custom-format dump;
- validates the local archive with pg_restore --list;
- uploads it to the encrypted Restic repository;
- reads the stored object back and validates its archive structure;
- applies retention and runs restic check.

Run a full repository data verification regularly. It reads all stored pack data and can be expensive:

```bash
sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic check --read-data'
```

Failed backup service and stale-snapshot watchdog runs trigger `orvex-postgres-backup-alert@.service` through the backup service's `OnFailure=` directive. Install this template unit alongside `orvex-postgres-backup.service` and `orvex-postgres-backup.timer` before enabling the schedule. The alert unit runs `deploy/backup/notify-failure.sh` as the `orvex-backup` account and posts a sanitized Alertmanager-compatible firing payload to the HTTPS webhook in /etc/orvex/backup-alert-webhook. The URL is a credential: keep the file owned by orvex-backup with mode 0600. The notification contains only the systemd unit and result, never command output or secret values. Test delivery with a controlled failure before production. A separate watchdog runs every 30 minutes. It reads the newest Restic snapshot timestamp and fails if its age exceeds `ORVEX_BACKUP_MAX_AGE_HOURS`; its `OnFailure=` hook sends the same sanitized alert. A missed backup while the host is powered off is caught up by the persistent backup timer. The watchdog cannot alert if its own timer is disabled or the host is offline, so monitor both timers from an independent external monitor.

## Restore drill

1. Provision a new, empty PostgreSQL database. Do not point the restore script at the active production database.
2. Configure the `orvex-restore` service entry and its matching PGPASSFILE line for the new empty database. List snapshots and choose a specific snapshot ID:

   ```bash
   sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic snapshots'
   ```

3. Run restore with the protected environment file. The script selects the target using `ORVEX_RESTORE_DATABASE_SERVICE`; no password appears in command arguments:

   ```bash
   sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; bash deploy/backup/restore.sh SNAPSHOT_ID'
   ```

4. Verify migrations, expected table counts, account login, server records and application behavior before switching traffic.

restore.sh checks that the target database has no user tables, views, sequences or foreign tables before restoring. It uses a single transaction and does not use pg_restore --clean or --create. Existing objects are never dropped.

## Operational requirements and limitations

- Restic encrypts backup contents. Protect the repository password separately from the object storage credentials and keep an offline recovery copy.
- The temporary pg_dump archive is plaintext while the backup runs. TMPDIR must be on an encrypted filesystem or a protected encrypted volume. The service uses mode 0600 files, a private temporary namespace and removes the temporary directory on exit.
- Use a separate bucket/prefix and credentials for each environment. Restrict access and enable provider-side versioning/object lock where available.
- Test restoration on a schedule. A backup that has never been restored is not a verified recovery path.
- The backup captures one database. PostgreSQL cluster-global roles, tablespaces and server configuration must be provisioned separately.
- This repository provides scripts and a systemd schedule template. It does not create the S3 bucket, provision credentials, configure firewall rules, or deploy the backup service.
