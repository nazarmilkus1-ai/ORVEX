# ORVEX container image license audit

Audit date: 2026-12-11  
Source branch: `chore/reproducible-dependency-locks`  
Audited application commit: `e24beedbaed57e70bb7ee748518cf074eed650574ded18f283b995efd76abcc6`  
Container Build and staging workflow: [48860104258](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48860104258)

## Scope

The CI audit scans the final runtime filesystem for each image, generates an SPDX 2.3 SBOM, inventories package license expressions, and extracts legal-text files found under the configured documentation and license directories.

It does not scan intermediate builder stages. It does not establish that every license expression applies to every file in a package. Debian and Alpine package metadata often aggregates licenses from multiple source files. Package-level metadata is not a substitute for mapping installed files to their source-package copyright sections.

## Fresh results

| Runtime image | Base distribution | Runtime package records | No usable license expression | Packages with unresolved LicenseRef | Manual-review flags | Extracted legal texts | Audit artifact |
|---|---|---:|---:|---:|---:|---:|---:|
| API | Debian 12.15 (bookworm) | 106 | 21 | 79 | 103 | 105 | `16561778022` |
| Worker | Debian 12.15 (bookworm) | 91 | 15 | 68 | 89 | 90 | `16560699088` |
| Dashboard | Alpine 3.21.3 | 68 | 6 | 9 | 41 | 5 | `16561468815` |

The counts are scanner findings, not counts of incompatible packages. The manual-review heuristic flags copyleft families, custom LicenseRef expressions, and non-standard identifiers. It does not mean every flagged package is prohibited or that every listed license applies to every file in that package.

Each audit artifact contains the SPDX SBOM, package inventory CSV, generated audit report, and legal-text files extracted from the final runtime image. GitHub artifact retention is 30 days.

## Evidence and remaining work

The current package versions, evidence-backed candidate mappings, exact package lists without usable SPDX expressions, and source-to-binary review limits are documented in [CONTAINER_IMAGE_LICENSE_TRIAGE_2026-12-11.md](CONTAINER_IMAGE_LICENSE_TRIAGE_2026-12-11.md).

Key open review areas include Debian archive keyring, GCC runtime files, glibc utilities and shared libraries, GnuTLS components, Kerberos shared objects, and Alpine `aom-libs`, `libmd`, `xz-libs`, and `tzdata`. The five Nginx copyright files extracted from the Dashboard image support a BSD-2-Clause candidate for covered code, but exact source-to-binary scope remains to be confirmed.

The original SPDX `LicenseRef` and `NOASSERTION` values remain unchanged. Candidate mappings are not legal clearance.

## Reproducibility and supply chain

- API and Worker runtime package installation uses the fixed Debian snapshot `20261210T000000Z` for `bookworm`, `bookworm-updates`, and `bookworm-security`.
- APT signature verification remains enabled. Only per-source `Valid-Until` checks are disabled for the historical snapshot metadata.
- API, Worker, and Dashboard base images are pinned to verified image-index digests. The exact references and platform scope are recorded in [CONTAINER_BASE_IMAGE_PINS.md](../security/CONTAINER_BASE_IMAGE_PINS.md).
- Builder-stage dependencies are outside the final-runtime SBOM. They are covered separately by committed language/package lockfiles and the dependency-lock workflow.

These controls improve input reproducibility. They do not prove that every build output is byte-for-byte reproducible.

## Current disposition

**Status: runtime inventory complete; license review open; no commercial distribution clearance.**

- All three final runtime images have fresh SBOMs, package inventories, and extracted legal-text bundles.
- The 21/15/6 packages without usable license expressions and the 103/89/41 heuristic review flags remain review work, not legal incompatibility findings.
- Complete exact source-to-binary mapping and verify required notices, attribution, source-offer, and corresponding-source obligations before distribution.
- Re-run the final-image audit whenever a base image, package set, or Dockerfile changes.

This is a technical inventory, not legal advice or release approval.


## Exact-head artifact refresh — 17 Dec 2026

Container Build run [50138390739](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50138390739) completed successfully on PR #7 head `c3d23c7e68b6597f8db9970a04ff058f2594f5da6a14516fc6ac8d1a45de61d8`. The three final-image audit artifacts were downloaded and inspected directly.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct path matches | Shared-source candidates | No direct/shared match |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17155058168` | `ef6ac5f0e78299c69c0dea37af10ea18d26b3e799caa716a2c9fc183115ff971` | 106 | 19 | 79 | 21 | 103 | 106 | 105 | 2 | 0 |
| Worker / Debian 12 | `17154443826` | `7b7a4b7bcdc6d56023ad1e61d793bcc5e00d0138c3daf0a9bd504539fab84788` | 91 | 14 | 68 | 15 | 89 | 91 | 90 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | `17154977170` | `00bc0b6e86f36e8515e46f87871c051342cc824c72c0cc1ff9630120ef47ce0e` | 68 | 0 | 9 | 6 | 41 | 8 | 5 | 9 | 54 |

### What the refreshed maps actually prove

- API: all 107 rows in `package-notice-map.csv` are classified as `COPYRIGHT_NOTICE` (105 direct package-path matches and 2 shared-source candidates). The audit maps 0 packages to license/copying texts and 0 to patent notices. A direct copyright-file match is not proof that the required license text for that package has been delivered.
- Worker: all 92 notice-map rows are also `COPYRIGHT_NOTICE` (90 direct matches and 2 shared-source candidates). The audit maps 0 packages to license/copying texts and 0 to patent notices.
- Dashboard: 54 packages have no direct/shared notice match; 9 are shared-source candidates; 5 have direct copyright-file matches; and 1 Brotli package has a verified source-notice candidate. The extracted bundle has 7 license-text mappings, 3 patent-notice mappings, and 5 copyright-notice mappings. These are evidence categories, not 15 distinct cleared packages.
- Dashboard source mapping records 68 package rows; 63 have an exact Alpine aports commit and 5 Nginx-related rows still lack one. The source commit, where present, pins the recipe revision, not the license scope of every installed file.
- API and Worker still contain Debian packages with `NOASSERTION` and unresolved `LicenseRef` terms. The source-to-binary scope of GCC, glibc, GnuTLS, Kerberos, libxcrypt and other mixed-license packages remains open. Preserve the original SPDX values.

The 0 direct/shared-match count for API/Worker must not be read as complete license notice coverage: the matched documents are copyright notices only. The image audit remains a technical inventory, not legal advice or release approval. No commercial distribution clearance is established.
