import csv
import hashlib
import os
import subprocess
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).resolve().parents[1] / "scripts" / "collect_apk_doc_notices.sh"


class AlpineDocNoticeCollectorTests(unittest.TestCase):
    def test_collects_plural_and_embedded_legal_names_and_indexes_other_docs(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            database = root / "installed"
            doc_root = root / "rootfs"
            bundle = root / "NOTICE.txt"
            manifest = root / "notice-map.tsv"
            inventory = root / "doc-files.tsv"
            files = {
                "usr/share/doc/demo/LICENSES": "License collection text\n",
                "usr/share/doc/demo/README.license": "Embedded license text\n",
                "usr/share/doc/demo/copyrights.txt": "Copyright notice text\n",
                "usr/share/doc/demo/README.md": "General documentation\n",
                "usr/share/licenses/demo/COPYRIGHT": "License directory notice\n",
            }
            for rel_path, content in files.items():
                target = doc_root / rel_path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(content, encoding="utf-8")
            database.write_text(
                """P:demo-doc
V:1.0-r0
o:demo
F:usr/share/doc/demo
R:LICENSES
R:README.license
R:copyrights.txt
R:README.md
F:usr/share/licenses/demo
R:COPYRIGHT

P:demo-runtime
V:1.0-r0
o:demo
F:usr/share/doc/demo-runtime
R:LICENSE
""",
                encoding="utf-8",
            )
            env = os.environ.copy()
            env.update({
                "APK_INSTALLED_DB": str(database),
                "APK_DOC_ROOT": str(doc_root),
            })
            subprocess.run(
                [str(SCRIPT), str(bundle), str(manifest),
                 "usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", str(inventory)],
                check=True,
                capture_output=True,
                text=True,
                env=env,
            )
            bundle_text = bundle.read_text(encoding="utf-8")
            self.assertIn("License collection text", bundle_text)
            self.assertIn("Embedded license text", bundle_text)
            self.assertIn("Copyright notice text", bundle_text)
            self.assertIn("License directory notice", bundle_text)
            self.assertNotIn("General documentation", bundle_text)

            with manifest.open(newline="", encoding="utf-8") as handle:
                notice_rows = list(csv.DictReader(handle, delimiter="\t"))
            self.assertEqual(
                {row["source_path"] for row in notice_rows},
                set(files) - {"usr/share/doc/demo/README.md"},
            )
            with inventory.open(newline="", encoding="utf-8") as handle:
                inventory_rows = list(csv.DictReader(handle, delimiter="\t"))
            by_path = {row["doc_path"]: row for row in inventory_rows}
            self.assertEqual(len(inventory_rows), 5)
            self.assertEqual(by_path["usr/share/doc/demo/LICENSES"]["file_class"], "LEGAL_NAME_CANDIDATE")
            self.assertEqual(by_path["usr/share/doc/demo/README.license"]["file_class"], "LEGAL_NAME_CANDIDATE")
            self.assertEqual(by_path["usr/share/doc/demo/copyrights.txt"]["file_class"], "LEGAL_NAME_CANDIDATE")
            self.assertEqual(by_path["usr/share/doc/demo/README.md"]["file_class"], "OTHER_DOC_FILE")
            self.assertEqual(by_path["usr/share/licenses/demo/COPYRIGHT"]["file_class"], "LICENSE_DIRECTORY_FILE")
            self.assertEqual(
                by_path["usr/share/doc/demo/LICENSES"]["sha256"],
                hashlib.sha256(files["usr/share/doc/demo/LICENSES"].encode()).hexdigest(),
            )
            self.assertEqual(
                by_path["usr/share/doc/demo/README.md"]["sha256"],
                "",
                "non-candidate documentation is indexed without hashing its contents",
            )

    def test_fails_when_apk_database_is_missing(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            result = subprocess.run(
                [str(SCRIPT), str(root / "NOTICE.txt"), str(root / "map.tsv")],
                capture_output=True,
                text=True,
                env={**os.environ, "APK_INSTALLED_DB": str(root / "missing")},
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("APK installed database not found", result.stderr)


if __name__ == "__main__":
    unittest.main()
