# ORVEX container image license audit

Audit date: 2026-12-11  
Source branch: `chore/reproducible-dependency-locks`  
Source commit: `f46660195fd7aefdca79d01674280cdee4b770adba08b35a5944f45c614a1244`  
Container Build and staging workflow: [48797636702](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48797636702)

## Scope

The CI audit scans the final runtime filesystem for each image, generates an SPDX 2.3 SBOM, inventories package license expressions, and extracts legal-text files found under the configured documentation and license directories.

It does not scan intermediate builder stages. It does not establish that every license expression applies to every file in a package. Debian and Alpine package metadata often aggregates licenses from multiple source files. Each flagged package needs review against its exact distribution copyright/license files.

## Results

| Runtime image | Base distribution | Runtime package records | No usable license expression | Unresolved LicenseRef terms | Manual-review flags | Extracted legal texts |
|---|---|---:|---:|---:|---:|---:|
| API | Debian 12 (bookworm) | 106 | 21 | 79 | 103 | 105 |
| Worker | Debian 12 (bookworm) | 91 | 15 | 68 | 89 | 90 |
| Dashboard | Alpine 3.21.3 | 68 | 6 | 9 | 41 | 5 |

CI artifacts (30-day retention):
- API image audit: artifact `16528526927`.
- Worker image audit: artifact `16528249700`.
- Dashboard image audit: artifact `16528653066`.

Each artifact contains the SPDX SBOM, a package inventory CSV, the audit report, and the legal-text files extracted from the final image.

## Findings requiring review

### API and Worker

The Debian runtime package inventories contain numerous packages whose source-package copyright metadata references GPL, LGPL, GFDL, BSD, and other license families. The scanner marks these for manual review. It also reports packages with `NOASSERTION` or unresolved `LicenseRef` values.

These results are not proof that every listed license applies to the exact binary files installed in the image. The corresponding Debian `copyright` files must be checked package by package. The extracted legal-text files are evidence for review, not a completed attribution audit.

### Dashboard

The Alpine runtime includes Nginx and its packaged modules. The scanner reports unresolved license references for Nginx, its GeoIP/image-filter/njs/xslt modules, and tzdata. It also flags several packages with GPL/LGPL or combined license expressions.

The Nginx module copyright files were extracted, but the package metadata still needs manual reconciliation with the exact Alpine package source and module licensing.

## Current disposition

**Status: manual review required.**

- All three final runtime images have SBOMs and package inventories.
- No image is cleared for proprietary commercial distribution by this audit.
- The 21/15/6 packages without usable license expressions and the 103/89/41 manual-review flags remain open findings.
- Review exact Debian and Alpine package copyright files, determine which license terms apply to installed binaries, and preserve required notices before release.
- Re-run the audit whenever a base image, package set, or Dockerfile changes.

## Reproducibility and supply-chain note

The current Dockerfiles use mutable image tags: `debian:bookworm-slim`, `node:22-bookworm-slim`, and `nginx:1.27-alpine`. The builder images are outside the final-runtime SBOM. Before a reproducible release, pin each FROM image to a verified digest and record the target platform. A tag alone does not identify immutable image bytes.

This report is a technical inventory, not legal advice or release clearance.


## First-pass manual triage

A first pass compared unresolved package entries with the copyright texts extracted from the same final images. Evidence-backed candidate mappings and remaining exceptions are documented in [CONTAINER_IMAGE_LICENSE_TRIAGE.md](CONTAINER_IMAGE_LICENSE_TRIAGE.md).

Highlights:
- Debian API/Worker: candidate mappings identified for `base-files`, `libgcrypt20`, `librtmp1`, `libselinux1`, `libsemanage`, `libssh2-1`, `libtasn1-6`, and `tzdata`.
- Dashboard: the five extracted Nginx COPYRIGHT files contain two-condition BSD-style terms, supporting a BSD-2-Clause candidate mapping. Alpine `tzdata` has Public-Domain package metadata but no extracted notice.
- GCC runtime libraries, glibc, libcrypt, GnuTLS, Debian archive keyring, Kerberos package scope, and Alpine `aom-libs`, `libmd`, and `xz-libs` remain open.
- The original SPDX `LicenseRef` values have not been rewritten. Candidate mappings are not legal clearance.



## Base-image digest pinning (2026-12-11)

All six `FROM` declarations across API, Worker, and Dashboard Dockerfiles are now pinned to verified multi-platform image-index digests. The exact references, registry evidence, and platform scope are recorded in [CONTAINER_BASE_IMAGE_PINS.md](../security/CONTAINER_BASE_IMAGE_PINS.md).

This removes mutable base-image tags as an input to those stages. It does not yet make the API/Worker runtime package installation fully reproducible: their `apt-get update` and package installs still use live Debian repositories without snapshot pinning or explicit package versions. Fresh Container Build SBOMs and audits are required before treating the pinned images as re-audited.
