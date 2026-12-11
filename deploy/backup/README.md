# ORVEX PostgreSQL backup and restore

This procedure creates encrypted PostgreSQL logical backups in a Restic repository. Restic supports local repositories and S3-compatible object storage. For production, use an off-site S3-compatible bucket with private access, TLS, versioning/object lock where supported, and credentials restricted to the backup prefix.

The backup contains the ORVEX database schema and data. It does not back up the host, container images, application binaries, TLS certificates, or external provider credentials. Provision PostgreSQL roles and the application runtime separately.

## Requirements

- PostgreSQL client tools. Use pg_dump/pg_restore from the same major version as the server or a newer supported client.
- Restic.
- flock and standard Linux utilities.
- A dedicated PostgreSQL backup account with the privileges required to read all application tables and sequences.
- A Restic repository and a password file.
- S3 credentials with access limited to the selected backup bucket/prefix. Restic repository encryption is enabled by default.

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

2. Copy backup.env.example to /etc/orvex/backup.env. Set the database URL, Restic repository, S3 credentials and retention values. Protect it:

   ```bash
   sudo chown root:orvex-backup /etc/orvex/backup.env
   sudo chmod 0640 /etc/orvex/backup.env
   ```

3. Create a strong Restic repository password file. Keep a separate recovery copy in an approved password vault or offline secure store. Losing this password makes the encrypted backups unrecoverable.

   ```bash
   openssl rand -base64 48 | sudo tee /etc/orvex/restic-password >/dev/null
   sudo chown orvex-backup:orvex-backup /etc/orvex/restic-password
   sudo chmod 0600 /etc/orvex/restic-password
   ```

4. Initialize the repository exactly once. Run as the backup service account with the protected environment:

   ```bash
   sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic init'
   ```

   Do not run init automatically from backup.sh. A wrong repository URL must fail closed rather than silently creating an empty repository.

## Schedule

Install the systemd units and adjust /opt/orvex to the checked-out release directory:

```bash
sudo install -m 0644 deploy/backup/orvex-postgres-backup.service /etc/systemd/system/
sudo install -m 0644 deploy/backup/orvex-postgres-backup.timer /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now orvex-postgres-backup.timer
sudo systemctl start orvex-postgres-backup.service
sudo systemctl status orvex-postgres-backup.service
sudo systemctl list-timers orvex-postgres-backup.timer
```

The default schedule runs daily at 02:30 UTC with up to 15 minutes of randomized delay. The default retention keeps 7 daily, 4 weekly and 12 monthly snapshots. Review these values against the recovery-point and storage-cost requirements.

The service runs as a dedicated non-root account with systemd filesystem and privilege restrictions. Ensure that the service account can reach PostgreSQL and the object-storage endpoint.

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

Monitor the systemd service result and alert on missed or failed backups. A successful command alone is not an operational alerting system.

## Restore drill

1. Provision a new, empty PostgreSQL database. Do not point the restore script at the active production database.
2. List snapshots and choose a specific snapshot ID:

   ```bash
   sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic snapshots'
   ```

3. Set ORVEX_RESTORE_DATABASE_URL for the empty target database, then run:

   ```bash
   sudo -u orvex-backup env ORVEX_RESTORE_DATABASE_URL='postgres://orvex:REDACTED@restore-db.internal:5432/orvex_restore?sslmode=require' bash deploy/backup/restore.sh SNAPSHOT_ID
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
