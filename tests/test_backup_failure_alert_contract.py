from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
BACKUP_SERVICE = ROOT / "deploy/backup/orvex-postgres-backup.service"
ALERT_SERVICE = ROOT / "deploy/backup/orvex-postgres-backup-alert@.service"
NOTIFIER = ROOT / "deploy/backup/notify-failure.sh"
README = ROOT / "deploy/backup/README.md"


class BackupFailureAlertContractTests(unittest.TestCase):
    def test_backup_service_wires_failure_notification(self):
        service = BACKUP_SERVICE.read_text(encoding="utf-8")
        self.assertIn("OnFailure=orvex-postgres-backup-alert@%n.service", service)

    def test_notification_runs_as_dedicated_backup_user(self):
        service = ALERT_SERVICE.read_text(encoding="utf-8")
        self.assertIn("User=orvex-backup", service)
        self.assertIn("Group=orvex-backup", service)
        self.assertIn("NoNewPrivileges=true", service)
        self.assertIn("ProtectSystem=strict", service)

    def test_notifier_uses_protected_https_file_and_sanitized_payload(self):
        script = NOTIFIER.read_text(encoding="utf-8")
        self.assertIn("/etc/orvex/backup-alert-webhook", script)
        self.assertIn("^https://[^[:space:]]+$", script)
        self.assertIn("stat -c '%u:%a'", script)
        self.assertIn("Content-Type: application/json", script)
        self.assertIn("OrvexPostgresBackupFailed", script)
        self.assertNotIn("journalctl", script)
        self.assertNotIn("RESTIC_PASSWORD", script)

    def test_runbook_documents_install_and_test(self):
        readme = README.read_text(encoding="utf-8")
        self.assertIn("sudo install -m 0644 deploy/backup/orvex-postgres-backup-alert@.service /etc/systemd/system/", readme)
        self.assertIn("orvex-postgres-backup-alert@.service", readme)
        self.assertIn("OnFailure=", readme)
        self.assertIn("deploy/backup/notify-failure.sh", readme)
        self.assertIn("backup-alert-webhook", readme)
        self.assertIn("controlled failure", readme)


if __name__ == "__main__":
    unittest.main()
