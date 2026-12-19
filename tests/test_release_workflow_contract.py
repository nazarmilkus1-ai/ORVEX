import re
import unittest
from pathlib import Path


WORKFLOW = Path(__file__).resolve().parents[1] / ".github" / "workflows" / "release-images.yml"


class ReleaseWorkflowContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = WORKFLOW.read_text(encoding="utf-8")

    def test_release_is_tag_only_and_uses_least_privilege_permissions(self):
        self.assertRegex(self.source, r"(?m)^on:\s*\n\s+push:\s*\n\s+tags:\s*\n\s+- [\"']v\*[\"']")
        self.assertRegex(self.source, r"(?m)^permissions:\s*\n(?:\s+\w+:\s+\w+\s*\n)+")
        for permission in ("contents: read", "packages: write", "id-token: write", "attestations: write"):
            self.assertIn(permission, self.source)

    def test_all_release_images_have_digest_pinned_spdx_generation(self):
        for component in ("api", "worker", "dashboard"):
            with self.subTest(component=component):
                label = {"api": "API", "worker": "Worker", "dashboard": "Dashboard"}[component]
                block = self._step(f"Generate {label} image SPDX SBOM")
                self.assertRegex(block, r"uses: anchore/sbom-action@[0-9a-f]{40}")
                self.assertIn(f"image: ${{{{ steps.publish.outputs.{component}_image }}}}@${{{{ steps.publish.outputs.{component}_digest }}}}", block)
                self.assertIn("format: spdx-json", block)
                self.assertIn("syft-version: v1.42.1", block)
                self.assertIn(f"output-file: release-image-lock/{component}.spdx.json", block)

    def test_all_release_images_have_digest_bound_provenance_and_sbom_attestations(self):
        for component in ("api", "worker", "dashboard"):
            with self.subTest(component=component):
                label = {"api": "API", "worker": "Worker", "dashboard": "Dashboard"}[component]
                provenance = self._step(f"Attest {label} image provenance")
                sbom = self._step(f"Attest {label} image SPDX SBOM")
                for block in (provenance, sbom):
                    self.assertRegex(block, r"uses: actions/attest@[0-9a-f]{40}")
                    self.assertIn(f"subject-name: ${{{{ steps.publish.outputs.{component}_image }}}}", block)
                    self.assertIn(f"subject-digest: ${{{{ steps.publish.outputs.{component}_digest }}}}", block)
                    self.assertIn("push-to-registry: true", block)
                    self.assertIn("create-storage-record: false", block)
                self.assertIn(f"sbom-path: release-image-lock/{component}.spdx.json", sbom)

    def test_release_evidence_contains_image_lock_and_all_sboms(self):
        artifact = self._step("Upload immutable release evidence")
        self.assertIn("release-image-lock/images.env", artifact)
        self.assertIn("release-image-lock/*.spdx.json", artifact)
        self.assertIn("if-no-files-found: error", artifact)
        self.assertIn("retention-days: 90", artifact)

    def _step(self, name):
        marker = f"      - name: {name}\n"
        self.assertEqual(self.source.count(marker), 1, f"Expected exactly one step named {name}")
        start = self.source.index(marker)
        next_step = self.source.find("\n      - name:", start + len(marker))
        return self.source[start:] if next_step < 0 else self.source[start:next_step]


if __name__ == "__main__":
    unittest.main()
