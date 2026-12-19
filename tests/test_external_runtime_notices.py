import csv
import hashlib
import re
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
LICENSES = ROOT / "docs" / "legal" / "licenses"
MANIFEST = ROOT / "docs" / "legal" / "external-runtime-notice-map.tsv"
DOCKERFILE = ROOT / "apps" / "dashboard" / "Dockerfile"

SOURCE_FILES = {
    ("nginx/njs", "LICENSE"): "NJS-0.8.10-LICENSE",
    ("bellard/quickjs", "LICENSE"): "QUICKJS-2024.07.24-LICENSE",
    ("webmproject/libwebp", "COPYING"): "LIBWEBP-1.4.0-COPYING",
    ("eggert/tz", "LICENSE"): "TZDATA-2025B-LICENSE",
    ("eggert/tz", "strftime.c"): "TZDATA-2025B-STRFTIME-BSD-NOTICE",
    ("nginx/nginx", "LICENSE"): "NGINX-1.27.5-LICENSE",
    ("tukaani-project/xz", "COPYING"): "XZ-5.6.3-COPYING",
    ("tukaani-project/xz", "COPYING.0BSD"): "XZ-5.6.3-COPYING-0BSD",
}


class ExternalRuntimeNoticeTests(unittest.TestCase):
    def test_manifest_rows_are_versioned_and_notice_bytes_match(self):
        with MANIFEST.open(newline="", encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle, delimiter="\\t"))

        self.assertEqual(len(rows), 12)
        self.assertEqual(
            {row["package"] for row in rows},
            {
                "nginx", "nginx-module-geoip", "nginx-module-image-filter",
                "nginx-module-njs", "nginx-module-xslt", "libwebp",
                "libsharpyuv", "tzdata", "xz-libs",
            },
        )

        for row in rows:
            self.assertEqual(row["ecosystem"], "apk")
            self.assertEqual(row["notice_kind"], "LICENSE_TEXT")
            self.assertRegex(row["source_commit"], r"^[0-9a-f]{40}$")
            self.assertRegex(row["package_recipe_commit"], r"^[0-9a-f]{40}$")
            self.assertTrue(row["bundled_path"].startswith("usr/share/licenses/ORVEX/"))
            source_name = SOURCE_FILES[(row["source_repository"], row["source_path"])]
            source = LICENSES / source_name
            self.assertTrue(source.is_file(), source_name)
            self.assertEqual(
                hashlib.sha256(source.read_bytes()).hexdigest(),
                row["sha256"],
                source_name,
            )

    def test_dashboard_image_copies_every_unique_external_notice_and_manifest(self):
        with MANIFEST.open(newline="", encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle, delimiter="\\t"))
        dockerfile = DOCKERFILE.read_text(encoding="utf-8")

        for source_name in set(SOURCE_FILES.values()):
            source = f"docs/legal/licenses/{source_name}"
            targets = {
                row["bundled_path"]
                for row in rows
                if SOURCE_FILES[(row["source_repository"], row["source_path"])] == source_name
            }
            self.assertEqual(len(targets), 1, source_name)
            target = next(iter(targets))
            self.assertIn(f"COPY {source} /{target}", dockerfile)

        self.assertIn(
            "COPY docs/legal/external-runtime-notice-map.tsv "
            "/usr/share/doc/ORVEX/external-runtime-notice-map.tsv",
            dockerfile,
        )


if __name__ == "__main__":
    unittest.main()
