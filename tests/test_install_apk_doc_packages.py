import os
import subprocess
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "install_apk_doc_packages.sh"


class AlpineDocPackageInstallerTests(unittest.TestCase):
    def test_installs_only_exact_version_doc_packages_for_runtime_origins(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            database = root / "installed"
            apk_log = root / "apk.log"
            fake_apk = root / "apk"
            database.write_text(
                """P:libpng
V:1.6.47-r0
o:libpng

P:libpng-utils
V:1.6.47-r0
o:libpng

P:libpng-doc
V:1.6.47-r0
o:libpng

P:libpsl
V:0.21.5-r3
o:libpsl

P:unavailable
V:1.0-r0
o:unavailable

P:old-version
V:1.0-r0
o:old-version
""",
                encoding="utf-8",
            )
            fake_apk.write_text(
                """#!/bin/sh
set -eu
if [ "$1" = "search" ] && [ "$2" = "--exact" ]; then
    requested=""
    for arg in "$@"; do requested="$arg"; done
    case "$requested" in
        libpng-doc) printf '%s\n' 'libpng-doc-1.6.47-r0' ;;
        libpsl-doc) printf '%s\n' 'libpsl-doc-0.21.5-r3' ;;
        old-version-doc) printf '%s\n' 'old-version-doc-9.9-r0' ;;
    esac
    exit 0
fi
if [ "$1" = "add" ]; then
    shift
    [ "$1" = "--no-cache" ]
    shift
    : > "$APK_TEST_LOG"
    for constraint in "$@"; do
        printf '%s\n' "$constraint" >> "$APK_TEST_LOG"
        package="$(printf '%s' "$constraint" | cut -d= -f1)"
        version="$(printf '%s' "$constraint" | cut -d= -f2-)"
        origin="$(printf '%s' "$package" | sed 's/-doc$//')"
        printf 'P:%s\nV:%s\no:%s\n\n' "$package" "$version" "$origin" >> "$APK_TEST_DATABASE"
    done
    exit 0
fi
exit 2
""",
                encoding="utf-8",
            )
            fake_apk.chmod(0o755)
            env = os.environ.copy()
            env.update({
                "APK_BIN": str(fake_apk),
                "APK_TEST_LOG": str(apk_log),
                "APK_TEST_DATABASE": str(database),
            })
            subprocess.run(
                [str(SCRIPT), str(database)],
                check=True,
                capture_output=True,
                text=True,
                env=env,
            )
            self.assertEqual(
                apk_log.read_text(encoding="utf-8").splitlines(),
                ["libpng-doc=1.6.47-r0", "libpsl-doc=0.21.5-r3"],
            )

    def test_fails_when_installed_database_is_missing(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            result = subprocess.run(
                [str(SCRIPT), str(Path(temp_dir) / "missing")],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("APK installed database not found", result.stderr)


if __name__ == "__main__":
    unittest.main()
