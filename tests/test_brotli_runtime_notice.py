import hashlib
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
LICENSE = ROOT / "docs" / "legal" / "licenses" / "BROTLI-1.1.0-LICENSE"
DOCKERFILE = ROOT / "apps" / "dashboard" / "Dockerfile"
EXPECTED_SHA256 = "3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94"
UPSTREAM = "https://github.com/google/brotli/blob/v1.1.0/LICENSE"


class BrotliRuntimeNoticeTests(unittest.TestCase):
    def test_pinned_upstream_license_text_is_unchanged(self):
        content = LICENSE.read_bytes()
        self.assertEqual(hashlib.sha256(content).hexdigest(), EXPECTED_SHA256)
        self.assertIn(b"Copyright (c) 2009, 2010, 2013-2016 by the Brotli Authors.", content)
        self.assertIn(b"THE SOFTWARE IS PROVIDED \\"AS IS\\"", content)

    def test_dashboard_runtime_image_copies_license_into_scanned_license_directory(self):
        dockerfile = DOCKERFILE.read_text(encoding="utf-8")
        self.assertIn(
            "COPY docs/legal/licenses/BROTLI-1.1.0-LICENSE "
            "/usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE",
            dockerfile,
        )


if __name__ == "__main__":
    unittest.main()
