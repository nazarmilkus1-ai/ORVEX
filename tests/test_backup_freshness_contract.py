from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
CHECK = ROOT / "deploy/backup/check-freshness.sh"
SERVICE = ROOT / "deploy/backup/orvex-postgres-backup-watchdog.service"
TIMER = ROOT / "deploy/backup/orvex-postgres-backup-watchdog.timer"
BACKUP_SERVICE = ROOT / "deploy/backup/orvex-postgres-backup.service"
README = ROOT / "deploy/backup/README.md"


class BackupFreshnessContractTests(unittest.TestCase):
    def test_check_uses_latest_restic_snapshot_and_configured_age_limit(self):
        script = CHECK.read_text(encoding="utf-8")
        self.assertIn("restic snapshots --latest 1 --json", script)
        self.assertIn("ORVEX_BACKUP_MAX_AGE_HOURS", script)
        self.assertIn("RESTIC_PASSWORD_FILE", script)
        self.assertIn("date -u -d", script)
        self.assertIn("The Restic repository has no snapshots", script)

    def test_watchdog_is_hardened_and_notifies_on_failure(self):
        service = SERVICE.read_text(encoding="utf-8")
        self.assertIn("User=orvex-backup", service)
        self.assertIn("Group=orvex-backup", service)
        self.assertIn("OnFailure=orvex-postgres-backup-alert@%n.service", service)
        self.assertIn("NoNewPrivileges=true", service)
        self.assertIn("ProtectSystem=strict", service)

    def test_watchdog_timer_runs_periodically(self):
        timer = TIMER.read_text(encoding="utf-8")
        self.assertIn("OnBootSec=5m", timer)
        self.assertIn("OnUnitActiveSec=30m", timer)
        self.assertIn("orvex-postgres-backup-watchdog.service", timer)

    def test_backup_and_watchdog_share_the_failure_notification_contract(self):
        backup = BACKUP_SERVICE.read_text(encoding="utf-8")
        watchdog = SERVICE.read_text(encoding="utf-8")
        self.assertIn("OnFailure=orvex-postgres-backup-alert@%n.service", backup)
        self.assertIn("OnFailure=orvex-postgres-backup-alert@%n.service", watchdog)


if __name__ == "__main__":
    unittest.main()
