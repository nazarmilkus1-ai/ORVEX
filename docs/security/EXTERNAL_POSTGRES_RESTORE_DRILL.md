# ORVEX external PostgreSQL restore drill

Status: procedure only. This document does not claim that an external restore has been executed.

## Purpose and safety boundary

Prove that an operator can recover an ORVEX database from an encrypted off-host Restic repository when the application host is unavailable.

The drill must use a separately provisioned recovery host, a separate empty PostgreSQL database, and a dedicated recovery identity. Never point the drill at the production database or reuse production application credentials. Do not switch production traffic during this exercise.

A successful CI restore against disposable infrastructure is useful regression evidence, but it is not an external recovery drill.

## Roles and evidence

Assign two people where practical:

- Drill operator: provisions recovery infrastructure and runs the restore.
- Reviewer: confirms the selected snapshot, target isolation, validation results and cleanup.

Record in a restricted operations ticket:

- drill date, operator and reviewer;
- ORVEX commit and deployed database migration version;
- source environment and backup repository identifier (never credentials);
- selected snapshot ID, snapshot timestamp and reported size;
- recovery host, PostgreSQL major version and region;
- start/end timestamps for each phase;
- measured RPO and RTO;
- validation results, exceptions and follow-up owner.

Do not attach database dumps, customer data, password files, access tokens, connection strings or unredacted logs.

## Preconditions

- A recovery host exists outside the primary application host and failure domain.
- The Restic repository is off-host and accessible through a recovery-only identity.
- The recovery identity has read-only access to the required backup repository/prefix. It must not have permission to delete snapshots or change retention.
- The Restic repository password is available through the approved secret vault, independently of object-storage credentials.
- PostgreSQL client tools are compatible with the source PostgreSQL major version. Record both client and target server versions.
- The recovery target is a new, empty database on an isolated PostgreSQL instance. Network policy denies application and public ingress.
- A dedicated recovery PGSERVICEFILE and PGPASSFILE identify only the recovery target. Password files are mode 0600 and are never copied from production.
- The recovery environment has encrypted temporary storage. The restore script writes a temporary plaintext dump before restoring.
- The operator has the current migration inventory and a sanitized set of expected data invariants.
- A recent backup exists and the repository check has passed. If repository integrity is uncertain, stop and investigate before restoring.

## Drill procedure

### 1. Establish isolation

1. Create a temporary recovery host in a separate failure domain from production.
2. Provision a PostgreSQL instance and a new empty database, for example `orvex_restore_drill`.
3. Configure firewall/security-group rules so only the operator and recovery host can reach PostgreSQL. Do not expose the database publicly.
4. Create a dedicated least-privilege database role for the restore. It must not have access to the production database.
5. Configure the `orvex-restore` libpq service entry to point to this recovery instance and database. Confirm the hostname and database name with the reviewer before proceeding.
6. Mount encrypted temporary storage and set `TMPDIR` to that mount.
7. Store Restic password and object-storage read credentials in protected files. Do not put secrets in shell history, command arguments, tickets or logs.

### 2. Select and verify a snapshot

Run as the dedicated backup/recovery service account with the protected environment:

```bash
sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic snapshots --tag orvex --tag postgres'
sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; restic check'
```

- Select a specific snapshot ID. Do not use a moving alias such as `latest` for the drill record.
- Confirm its timestamp is within the intended recovery-point window.
- Confirm the snapshot belongs to the intended environment and repository.
- Record the snapshot ID and timestamp. Have the reviewer verify both.
- If the repository check fails, the snapshot is missing, or its timestamp is outside the recovery window, stop. Do not attempt a production cutover.

### 3. Restore to the isolated target

1. Confirm the configured `ORVEX_RESTORE_DATABASE_SERVICE` resolves to the recovery database, not production.
2. Confirm the target is empty and that the recovery role cannot connect to the production database.
3. Run the existing restore script with the explicit snapshot ID:

```bash
sudo -u orvex-backup bash -c 'set -a; . /etc/orvex/backup.env; set +a; bash /opt/orvex/deploy/backup/restore.sh SNAPSHOT_ID'
```

4. Capture start/end timestamps and the exit status. Do not record secrets or dump contents.
5. If the restore fails, preserve sanitized logs, keep the target isolated and investigate. Do not retry against another database until the target mapping is re-reviewed.

The restore script checks the selected archive and refuses targets containing user relations. It restores in a single transaction without `--clean` or `--create`. This is a guardrail, not a substitute for confirming the target host and database identity.

### 4. Validate recovered data

Run checks without exposing personal data:

- Confirm PostgreSQL reports the expected server major version.
- Confirm all expected ORVEX schemas and migrations are present.
- Compare migration version with the recorded source version.
- Compare table row counts or approved aggregate invariants. Do not export row contents.
- Verify foreign-key constraints and application-required indexes.
- Verify expected account, membership, role/permission, server and audit-record aggregates.
- Run API read-only health checks against the isolated recovery database using a staging build.
- Perform a controlled test login with a dedicated synthetic account only if the test environment has its own auth secrets and mail delivery disabled or redirected to a test sink.
- Confirm no production SMTP, OAuth, webhook, Discord or Telegram credentials are configured in the recovery environment.
- Record any missing external state. The database backup does not include application images, TLS certificates, host configuration, provider credentials, object storage credentials or PostgreSQL cluster-global roles.

Do not connect the restored database to production services during the drill.

### 5. Measure recovery objectives

Calculate:

- RPO observed = drill time minus the timestamp of the selected snapshot.
- RTO observed = elapsed time from declared recovery start until all required validation checks pass.

Record the actual measurements. Compare them with the service objectives approved by the project owner. Do not invent or assume an RPO/RTO target where none has been approved.

Break RTO into provisioning, repository access, snapshot selection, restore, migrations and validation. This identifies the slowest recovery phase.

### 6. Close and clean up

- Reviewer signs off on the evidence and any exceptions.
- Keep only sanitized logs and measurements in the restricted ticket.
- Remove temporary credentials and revoke the recovery identity after the drill.
- Destroy the temporary recovery host and database after evidence review, following the approved data-handling policy.
- Confirm no temporary dump remains on disk or in host snapshots.
- Open follow-up work for every failed check or objective miss.
- Update the next drill date and recovery documentation.

## Pass criteria

The drill passes only when all are true:

- The recovery identity accessed the off-host repository without production credentials.
- A specific, in-window snapshot was selected and independently confirmed.
- Restore completed into the isolated empty target.
- Migration and data-invariant checks passed.
- The restored database supported the required read-only application checks.
- No production traffic or production database was touched.
- Measured RPO/RTO were recorded and reviewed against approved objectives.
- Temporary credentials and infrastructure were cleaned up.

A failed or partial drill is still useful evidence. Record the failure and corrective action. Do not describe it as a successful recovery.

## Scope limitations

The current automated Container Build validates encrypted PostgreSQL backup, retention and restore in disposable CI infrastructure. It does not prove access to a separately administered off-host repository, recovery credentials, external object-storage availability, recovery-host provisioning, or a real operational RPO/RTO. This runbook defines those manual checks; it does not mark them complete.
