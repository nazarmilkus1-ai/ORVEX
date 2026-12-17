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
R:COPYING-target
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
            result = subprocess.run(
                [str(SCRIPT), str(bundle), str(manifest),
                 "usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt", str(inventory)],
                check=False,
                capture_output=True,
                text=True,
                env=env,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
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
            self.assertEqual(by_path["usr/share/doc/demo/COPYING-target"]["file_class"], "LEGAL_NAME_CANDIDATE")
            self.assertEqual(by_path["usr/share/doc/demo/LICENSE-internal"]["file_class"], "LEGAL_NAME_CANDIDATE")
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

    def test_skips_external_and_in_tree_symlinks_but_collects_regular_files(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            database = root / "installed"
            doc_root = root / "rootfs"
            package_dir = doc_root / "usr/share/doc/demo"
            package_dir.mkdir(parents=True)
            (package_dir / "NOTICE").write_text("trusted package notice\n", encoding="utf-8")
            (package_dir / "COPYING-target").write_text("in-tree symlink target\n", encoding="utf-8")

            outside = root / "outside.txt"
            outside.write_text("external secret must not be collected\n", encoding="utf-8")
            (package_dir / "LICENSE-external").symlink_to(outside)
            (package_dir / "LICENSE-internal").symlink_to(package_dir / "COPYING-target")

            database.write_text(
                """P:demo-doc
V:1.0-r0
o:demo
F:usr/share/doc/demo
R:NOTICE
R:COPYING-target
R:LICENSE-external
R:LICENSE-internal
""",
                encoding="utf-8",
            )
            bundle = root / "NOTICE.txt"
            manifest = root / "notice-map.tsv"
            inventory = root / "doc-files.tsv"
            env = os.environ.copy()
            env.update({
                "APK_INSTALLED_DB": str(database),
                "APK_DOC_ROOT": str(doc_root),
            })

            result = subprocess.run(
                [str(SCRIPT), str(bundle), str(manifest), "usr/share/licenses/ORVEX/NOTICE.txt", str(inventory)],
                check=False,
                capture_output=True,
                text=True,
                env=env,
            )
            self.assertEqual(result.returncode, 0, result.stderr)

            bundle_text = bundle.read_text(encoding="utf-8")
            self.assertIn("trusted package notice", bundle_text)
            self.assertNotIn("external secret must not be collected", bundle_text)
            self.assertIn("in-tree symlink target", bundle_text)
            with manifest.open(newline="", encoding="utf-8") as handle:
                notice_rows = list(csv.DictReader(handle, delimiter="\t"))
            self.assertEqual({row["source_path"] for row in notice_rows}, {"usr/share/doc/demo/NOTICE", "usr/share/doc/demo/COPYING-target", "usr/share/doc/demo/LICENSE-internal"})
            with inventory.open(newline="", encoding="utf-8") as handle:
                inventory_rows = list(csv.DictReader(handle, delimiter="\t"))
            by_path = {row["doc_path"]: row for row in inventory_rows}
            self.assertEqual(set(by_path), {"usr/share/doc/demo/NOTICE", "usr/share/doc/demo/COPYING-target", "usr/share/doc/demo/LICENSE-internal"})
            self.assertEqual(by_path["usr/share/doc/demo/COPYING-target"]["file_class"], "LEGAL_NAME_CANDIDATE")
            self.assertEqual(by_path["usr/share/doc/demo/LICENSE-internal"]["file_class"], "LEGAL_NAME_CANDIDATE")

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
