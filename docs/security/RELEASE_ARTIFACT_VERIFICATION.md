# ORVEX release artifact verification

This procedure verifies the exact API, Worker and Dashboard images produced by a tagged release. It is an operator acceptance procedure, not proof that a release has been published.

## Required inputs

- An approved immutable release tag, for example `vX.Y.Z`.
- The GitHub Actions run for the `Release container images` workflow.
- The downloaded `orvex-release-evidence-vX.Y.Z` artifact.
- GitHub CLI with artifact-attestation verification support.
- Read access to the ORVEX packages in GHCR.

Do not create a release tag until PR #7, PR #8 and PR #16 have been reviewed and merged in order, the exact release commit has passed required CI, and the release owner has approved the change.

## 1. Inspect the image lock

Download and extract the workflow artifact. Inspect `images.env`.

It must contain exactly three application image references:

- `ORVEX_API_IMAGE`
- `ORVEX_WORKER_IMAGE`
- `ORVEX_DASHBOARD_IMAGE`

Each reference must include both the release tag and an immutable `@sha256:<64 lowercase hex>` digest. All three images must refer to the same release tag and source revision.

Reject:
- floating `:latest` references,
- missing or malformed digests,
- different release versions across components,
- image labels whose source revision differs from the approved release commit.

## 2. Verify signed build provenance

For each image reference in the lock file, run:

```bash
gh attestation verify oci://ghcr.io/OWNER/orvex-api@sha256:DIGEST --owner OWNER
gh attestation verify oci://ghcr.io/OWNER/orvex-worker@sha256:DIGEST --owner OWNER
gh attestation verify oci://ghcr.io/OWNER/orvex-dashboard@sha256:DIGEST --owner OWNER
```

Replace OWNER and DIGEST with the exact values from the image lock. Do not copy the example values literally.

For every image, confirm the verified provenance subject digest equals the digest in `images.env`, and the source repository and source commit match the approved ORVEX release.

A successful signature check alone is insufficient if the repository, workflow identity, source ref or source commit is unexpected.

## 3. Verify SPDX SBOM attestations

Verify the SBOM attestation for each exact OCI image:

```bash
gh attestation verify oci://ghcr.io/OWNER/orvex-api@sha256:DIGEST --owner OWNER --predicate-type https://spdx.dev/Document
gh attestation verify oci://ghcr.io/OWNER/orvex-worker@sha256:DIGEST --owner OWNER --predicate-type https://spdx.dev/Document
gh attestation verify oci://ghcr.io/OWNER/orvex-dashboard@sha256:DIGEST --owner OWNER --predicate-type https://spdx.dev/Document
```

Confirm the attestation subject digest matches the corresponding image digest. Confirm the predicate is SPDX JSON and names the expected image/component. Keep the three generated `.spdx.json` files with the release evidence.

The SPDX SBOM describes detected image contents. It is not, by itself, a legal opinion, a license compatibility determination, or a vulnerability-free guarantee.

## 4. Compare image and SBOM evidence

- [ ] All three images have immutable SHA-256 digests.
- [ ] All three images have valid signed provenance.
- [ ] All three images have valid SPDX SBOM attestations.
- [ ] All attestations identify the expected repository and approved release source commit.
- [ ] The SBOM file in the release artifact matches the corresponding SBOM attestation predicate.
- [ ] The image lock and SBOM files are retained with the release record.
- [ ] The final deployment configuration references the exact image digests, not mutable tags.

## 5. Failure handling

If any verification fails:
- mark the release NO-GO;
- do not deploy the affected image;
- preserve the workflow run URL, artifact, image digest and verifier output;
- inspect the release workflow and GitHub attestation records;
- rebuild from the approved source only after correcting the cause;
- generate a new release candidate and repeat the entire verification.

Do not disable signature or predicate verification to make a release pass.

## Evidence boundary

The release workflow is tag-triggered. Until an approved tag is pushed and the workflow completes, no release images, SBOM attestations or provenance attestations exist for that candidate. CI image SBOMs from pull-request builds are separate evidence and do not substitute for SBOMs generated from the exact published release images.
