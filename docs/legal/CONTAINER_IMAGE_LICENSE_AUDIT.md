# ORVEX container image license audit — API and Worker

Audit period: 2026-12-11 to 2026-12-19
Original branch: `chore/reproducible-dependency-locks` (PR #7, merged into `main` on 2026-12-19)
Scope: API and Worker Debian runtime images.

## Scope

The CI audit scans the final runtime filesystem for each image, generates an SPDX 2.3 SBOM, inventories package license expressions, and extracts legal-text files found under the configured documentation and license directories.

It does not scan intermediate builder stages. It does not establish that every license expression applies to every file in a package. Debian package metadata often aggregates licenses from multiple source files. Package-level metadata is not a substitute for mapping installed files to their source-package copyright sections.

Only the API and Worker runtime images are in scope.

## Initial results — 11 Dec 2026

Container Build run [48860104258](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48860104258), commit `e24beedbaed57e70bb7ee748518cf074eed650574ded18f283b995efd76abcc6`.

| Runtime image | Base distribution | Runtime package records | No usable license expression | Packages with unresolved LicenseRef | Manual-review flags | Extracted legal texts | Audit artifact |
|---|---|---:|---:|---:|---:|---:|---:|
| API | Debian 12.15 (bookworm) | 106 | 21 | 79 | 103 | 105 | `16561778022` |
| Worker | Debian 12.15 (bookworm) | 91 | 15 | 68 | 89 | 90 | `16560699088` |

The counts are scanner findings, not counts of incompatible packages. The manual-review heuristic flags copyleft families, custom LicenseRef expressions, and non-standard identifiers. It does not mean every flagged package is prohibited or that every listed license applies to every file in that package.

Each audit artifact contains the SPDX SBOM, package inventory CSV, generated audit report, and legal-text files extracted from the final runtime image. GitHub artifact retention is 30 days.

### Evidence and remaining work

Initial package versions, evidence-backed candidate mappings, exact package lists without usable SPDX expressions, and source-to-binary review limits are documented in [CONTAINER_IMAGE_LICENSE_TRIAGE_2026-12-11.md](CONTAINER_IMAGE_LICENSE_TRIAGE_2026-12-11.md). The package-to-license evidence map is [CONTAINER_IMAGE_SOURCE_MAPPING_2026-12-11.md](CONTAINER_IMAGE_SOURCE_MAPPING_2026-12-11.md).

Key open review areas include Debian archive keyring, GCC runtime files, glibc utilities and shared libraries, GnuTLS components, Kerberos shared objects, libxcrypt, libgcrypt, librtmp and libssh2. The original SPDX `LicenseRef` and `NOASSERTION` values remain unchanged. Candidate mappings are not legal clearance.

### Reproducibility and supply chain

- API and Worker runtime package installation uses the fixed Debian snapshot `20261210T000000Z` for `bookworm`, `bookworm-updates`, and `bookworm-security`.
- APT signature verification remains enabled. Only per-source `Valid-Until` checks are disabled for the historical snapshot metadata.
- API and Worker base images are pinned to verified image-index digests. The exact references and platform scope are recorded in [CONTAINER_BASE_IMAGE_PINS.md](../security/CONTAINER_BASE_IMAGE_PINS.md).
- Builder-stage dependencies are outside the final-runtime SBOM. They are covered separately by committed language/package lockfiles and the dependency-lock workflow.

These controls improve input reproducibility. They do not prove that every build output is byte-for-byte reproducible.

## Exact-head artifact refresh — 17 Dec 2026

Container Build run [50138390739](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50138390739) completed on PR #7 head `c3d23c7e68b6597f8db9970a04ff058f2594f5da6a14516fc6ac8d1a45de61d8`. The API and Worker final-image audit artifacts were downloaded and inspected directly.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct path matches | Shared-source candidates | No direct/shared match |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17155058168` | `ef6ac5f0e78299c69c0dea37af10ea18d26b3e799caa716a2c9fc183115ff971` | 106 | 19 | 79 | 21 | 103 | 106 | 105 | 2 | 0 |
| Worker / Debian 12 | `17154443826` | `7b7a4b7bcdc6d56023ad1e61d793bcc5e00d0138c3daf0a9bd504539fab84788` | 91 | 14 | 68 | 15 | 89 | 91 | 90 | 2 | 0 |

### What the refreshed maps prove

- API: all 107 rows in `package-notice-map.csv` are classified as `COPYRIGHT_NOTICE` (105 direct package-path matches and 2 shared-source candidates). The audit maps 0 packages to license/copying texts and 0 to patent notices. A direct copyright-file match is not proof that the required license text for that package has been delivered.
- Worker: all 92 notice-map rows are also `COPYRIGHT_NOTICE` (90 direct matches and 2 shared-source candidates). The audit maps 0 packages to license/copying texts and 0 to patent notices.
- API and Worker still contain Debian packages with `NOASSERTION` and unresolved `LicenseRef` terms. The source-to-binary scope of GCC, glibc, GnuTLS, Kerberos, libxcrypt and other mixed-license packages remains open. Preserve the original SPDX values.

The 0 direct/shared-match count for API/Worker must not be read as complete license notice coverage: the matched documents are copyright notices only. The image audit remains a technical inventory, not legal advice or release approval. No commercial distribution clearance is established.

## Exact-head artifact refresh — PR #7 HEAD 44ee641, 17 Dec 2026

Container Build run [50158862346](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50158862346) completed on PR #7 HEAD `44ee641e3640f2a03b5d986e76caacca5709534811eed5371dc83d6c4138fc91`. The fresh API and Worker final-runtime artifacts were downloaded and inspected.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct path matches | Shared-source candidates | No direct/shared match | License-text mappings | Copyright mappings | Source recipe commits |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12.15 | `17163832904` | `2fafdb6e2ade57c370e6162688e4959c107d9c9dfdadb954b31f546f63aabce8` | 106 | 19 | 79 | 21 | 103 | 106 | 104 | 2 | 0 | 0 | 106 | 0 |
| Worker / Debian 12.15 | `17164417331` | `c54500946093c3351cc1dc23dd45216b4b52e815e12a5162effeceeb616ea157` | 91 | 14 | 68 | 15 | 89 | 91 | 89 | 2 | 0 | 0 | 91 | 0 |

### Important source-mapping finding

- The fresh API and Worker `package-notice-map.csv` files contain 107 and 92 rows respectively, and every row is classified `COPYRIGHT_NOTICE`. Neither image maps any package to a license/copying text or patent notice. Their `package-source-map.csv` files are empty (0 rows). Therefore the current artifacts do not establish Debian source-package commit provenance or installed-file-to-source-stanza coverage for either image.
- API has 104 direct package-path matches plus 2 shared-source candidates; Worker has 89 direct matches plus 2 shared-source candidates. The remaining rows in each map still point to copyright notices, not license grants.

### Required next technical work

1. Extend the audit pipeline to record Debian binary package `Source` metadata (including source package name and source version when different from binary package name/version) from the exact installed package database or repository metadata.
2. Resolve each Debian source package to the exact Debian source version/archive or immutable source commit. Do not infer a source version from the binary version when Debian revision rules make it ambiguous.
3. Generate an installed-file ownership inventory for the priority packages (GCC runtime, glibc, GnuTLS, Kerberos), then map only the relevant installed files to the matching Debian copyright `Files:` stanzas and license text.
4. Distinguish `COPYRIGHT_NOTICE`, `LICENSE_TEXT`, and `PATENT_NOTICE` in all summaries. A copyright file match alone is not license-text coverage.
5. Preserve original SPDX `LicenseRef` and `NOASSERTION` values until the source/file mapping is evidenced.

The fresh audit remains a technical inventory only. No commercial distribution clearance is established.

## Exact-head artifact refresh — PR #7 HEAD cf912e2, 18 Dec 2026

Container Build run [50394177412](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50394177412) completed on exact PR #7 head `cf912e2ca8fd03c7e534cc49adf478fc0a5e3b105cb554b784cb7be844b862f8`.

Fresh API and Worker final-runtime audit artifacts:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Legal files extracted |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17270440577` | `aac9d9292132bf89017cc1f061422fed334f22fdcd7f9099769de2bf1c508c0a` | 106 | 19 | 79 | 21 | 103 | 106 |
| Worker / Debian 12 | `17268942916` | `f63f2fd96c8bb6b855a44f556c45bd3d4597c8f1eb0fb86a69b8186d68eef6ef` | 91 | 14 | 68 | 15 | 89 | 91 |

The counts are scanner/inventory findings, not counts of incompatible packages.

### Exact-head notice and source evidence

- API: 106 Debian source-map rows; notice map has 105 direct package-path matches and 2 shared-source candidates. All 107 notice-map rows are classified as copyright notices. The map contains 0 license-text and 0 patent-notice mappings.
- Worker: 91 Debian source-map rows; notice map has 90 direct package-path matches and 2 shared-source candidates. All 92 notice-map rows are classified as copyright notices. The map contains 0 license-text and 0 patent-notice mappings.

The Debian source maps establish source package names and versions, not source archive hashes, installed-file ownership, or file-level license scope. Debian notice maps still prove copyright-file presence only. Preserve all original SPDX `LicenseRef` and `NOASSERTION` values.

### Disposition

The audit artifacts refresh the evidence inventory only. GCC runtime, glibc, GnuTLS, Kerberos, libxcrypt and other mixed-license Debian source/file scopes remain open. No container image is cleared for proprietary commercial distribution. This is a technical evidence record, not legal advice or release approval.

## Exact-head artifact refresh — PR #7 HEAD bcc97b2, 19 Dec 2026

Container Build run [50410326798](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50410326798) completed on exact PR #7 head `bcc97b22f3d300a45cd6875fa5c18cbc88d8ca3a67f76e9b2f702a14aba575df`. The run included API and Worker runtime image builds, parser tests, staging Compose validation, and disposable staging readiness/smoke checks.

Fresh final-runtime audit artifacts downloaded and inspected from this run:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Extracted Debian common-license texts | Direct notice matches | Shared-source candidates | No direct/shared match |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17276173559` | `274f6904e6d17abb1a7905d92e635a5fcd870e64346d75f03827990a5d033c02` | 106 | 19 | 79 | 21 | 14 | 104 | 2 | 0 |
| Worker / Debian 12 | `17277282244` | `0c3f76c1a22bd3c9d970d086d7350c08b794036aa64537de488352fe1847551b` | 91 | 14 | 68 | 15 | 14 | 89 | 2 | 0 |

### Debian common-license extraction verification

- Both API and Worker bundles now contain 14 files from `usr/share/common-licenses/`, including GPL-1/2/3, LGPL-2/2.1/3, Apache-2.0, Artistic, BSD, CC0, GFDL and MPL texts. The audit reports 14 extracted Debian common-license texts in each image.
- The package-notice maps retain package-specific exact-path matches. The 14 common-license path entries are not copied as a blanket license attribution to every package. Reports explicitly describe them as shared reference texts, not proof that a particular package or installed file is governed by that license.
- API map: 121 rows, including 104 direct package-path matches and 2 shared-source candidates. Worker map: 106 rows, including 89 direct matches and 2 shared-source candidates. The report's shared-source candidates still require manual mapping.
- API and Worker still have 21/15 packages without usable license expressions, 79/68 unresolved LicenseRef terms, and 19/14 NOASSERTION packages. These are scanner findings, not counts of incompatible packages.

The extraction fix closes a missing-evidence class in the audit collector. It does not complete package/source-file mapping, resolve SPDX findings, prove license compatibility, or establish commercial distribution clearance. Preserve original SPDX values. Legal review remains required.

## Exact-head artifact refresh — PR #7 HEAD 991c3b0, 19 Dec 2026

Container Build run [50463947454](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50463947454) completed on exact PR #7 head `991c3b0ba1a204dea2be1e7be0627d21219734529beecaa1ae5ed10c892df7d4`.

The API and Worker final-runtime audit artifacts were downloaded and inspected directly:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17300351065` | `60df330cb08d56d3edd46815be2cf854aee3047e3c2b0394bfe2cb895bfd70ff` | 106 | 19 | 79 | 21 | 103 | 120 |
| Worker / Debian 12 | `17300011913` | `2d663e5fae345cd24f9b4085f00f66bebad0bc67684893c54b39db6d16de8049` | 91 | 14 | 68 | 15 | 89 | 105 |

These counts are scanner findings, not counts of incompatible packages. The manual-review flags are heuristics, not legal conclusions.

### Debian: source identity is recorded, file-level scope is not

- The API and Worker artifacts contain exact installed Debian source package/version rows for all 106 and 91 runtime packages respectively. No source version is blank.
- The installed-file inventories contain 3,204 API rows and 3,153 Worker rows. These identify installed paths and owning binary packages.
- API notice map: 104 direct package-path matches and 2 shared-source candidates. Worker: 89 direct matches and 2 shared-source candidates. The package notice maps still classify these matches as copyright notices; the 14 extracted `/usr/share/common-licenses/` files are shared reference texts and are not blanket-attributed to packages.
- The source-version rows and installed-file ownership rows are separate evidence sets. They do not yet correlate installed binaries to exact source-tree files or Debian copyright `Files:` stanzas.
- Priority families remain GCC 12 (`gcc-12-base`, `libgcc-s1`, `libstdc++6`), glibc (`libc6`, `libc-bin`), GnuTLS (`libgnutls30`), Kerberos (`libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`), and libxcrypt (`libcrypt1`). Mixed-license source notices must not be reduced to one package-wide expression without file-level evidence.

### Next technical work, in order

1. For Debian, resolve each recorded source package/version to the exact signed source archive and record the `.dsc` and source-file SHA-256 values. Keep this provenance separate from binary package metadata.
2. Parse each exact source package's Debian copyright file using its declared format. Preserve every `Files:` pattern and associated `License:` stanza. Add parser fixtures for wildcards, multi-line fields, and multiple license paragraphs.
3. Build a reviewed mapping from distributed runtime files/binaries to source build outputs and then to source-file stanzas. Do not match installed filesystem paths directly against source-tree glob patterns; those path namespaces differ.
4. Generate a per-artifact compliance matrix that separates source provenance, installed-file ownership, license text, copyright notice, patent notice, and unresolved scope. Keep original SPDX `LicenseRef` and `NOASSERTION` values unchanged until evidence supports a correction.

The exact-head artifacts improve source identity and installed-file inventories, but they do not complete source-file correlation or establish license compatibility. No container image is cleared for proprietary commercial distribution. External legal review remains required.

## Exact-head audit refresh — PR #7 HEAD 3f5d8c3, 19 Dec 2026

Container Build run [50466113173](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50466113173), attempt 2, completed on exact PR #7 head `3f5d8c32dbc5de56e09aa1191e418c82de1dfd27e0a70dbc6510547d6ee3e15`. The retry passed after the first staging attempt encountered Maven Central HTTP 429. All six jobs in the successful attempt passed, including API and Worker final-image builds/audits, parser tests, Compose validation and the disposable Paper staging smoke test.

Fresh final-runtime audit artifacts:

| Image | Artifact ID | Artifact SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Legal files extracted |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17300464320` | `sha256:536cf8b995672f1afc25445bf45a3774f0543ee69bd711f190976d4afc581cdd` | 106 | 19 | 79 | 21 | 103 | 120 |
| Worker / Debian 12 | `17300977407` | `sha256:ed091634e57dce78beaf3087833eeff54f2849a20b9234c0eaba8877430e5757` | 91 | 14 | 68 | 15 | 89 | 105 |

The corrected DEP-5 parser generated 2,082 Debian copyright-stanza rows for API (1,691 FILES and 391 LICENSE_REFERENCE) and 1,676 for Worker (1,385 FILES and 291 LICENSE_REFERENCE). These rows preserve source notice evidence; they do not yet correlate every installed binary to an exact source-tree file and applicable stanza.

The staging smoke test verified registration, email verification, duplicate rejection, login, permissions, server creation, Paper 1.21.4 startup, plugin pairing, authenticated WebSocket, heartbeat/status, telemetry, logs/history, command execution and deduplication, output capture, moderation, monitoring and credential revocation. The disposable stack was cleaned up.

All counts and mappings remain technical evidence, not legal conclusions. Preserve original SPDX expressions. No image is cleared for proprietary commercial distribution, and independent security/legal review remains separate work.

## Exact-head artifact refresh — PR #7 HEAD d2b1692, 19 Dec 2026

Container Build run [50468183321](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50468183321) completed on exact PR #7 head `d2b1692b2ce2ded8a08d9417cc75d02dd361321b9b235fe63ff0ec591eec1e59`. All 6/6 jobs passed, including final-runtime image builds, SPDX generation, parser tests, staging Compose validation, and the disposable staging integration job. The staging job verified API readiness, database migrations, identity and server lifecycle, then stopped the stack successfully.

Fresh final-runtime audit artifacts:

| Image | Artifact ID | Artifact ZIP SHA-256 | Runtime packages | Extracted legal files |
|---|---:|---|---:|---:|
| API / Debian 12 | `17301459996` | `20fdd49dba3e93e8bb0d33a6e2a7f683bbe294110bbfce1f9bc377297b5b18cf` | 106 | see artifact |
| Worker / Debian 12 | `17302126212` | `874adc8165d62f75a9b94990660ac32e2f651b791c3b9d3d2a0d062b7f2478be` | 91 | see artifact |

The artifacts are technical inventories and evidence bundles, not a legal opinion, independent security audit, or distribution clearance.

## Current disposition

**Status: runtime inventory complete; Debian package license review open; no commercial distribution clearance.**

- Both final runtime images have SBOMs, package inventories, extracted legal-text bundles, source package metadata and parser-generated Debian copyright-stanza records.
- The 21 and 15 packages without usable license expressions, unresolved `LicenseRef` terms, and heuristic review flags remain review work, not legal incompatibility findings.
- Complete the exact source-archive and source-to-binary mapping, then verify required notices, attribution, source-offer, and corresponding-source obligations before distribution.
- Re-run the final-image audit whenever a base image, package set, or Dockerfile changes.

This is a technical inventory, not legal advice or release approval.
