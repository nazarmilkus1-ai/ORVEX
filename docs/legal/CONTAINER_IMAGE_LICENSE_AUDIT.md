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


## Exact-head artifact refresh — PR #7 HEAD 44ee641, 17 Dec 2026

Container Build run [50158862346](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50158862346) completed successfully on the current PR #7 HEAD `44ee641e3640f2a03b5d986e76caacca5709534811eed5371dc83d6c4138fc91`. The three fresh final-runtime artifacts were downloaded and inspected. This refresh supersedes the earlier 11 Dec package and notice-map counts above.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct path matches | Shared-source candidates | No direct/shared match | License-text mappings | Copyright mappings | Source recipe commits |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12.15 | `17163832904` | `2fafdb6e2ade57c370e6162688e4959c107d9c9dfdadb954b31f546f63aabce8` | 106 | 19 | 79 | 21 | 103 | 106 | 104 | 2 | 0 | 0 | 106 | 0 |
| Worker / Debian 12.15 | `17164417331` | `c54500946093c3351cc1dc23dd45216b4b52e815e12a5162effeceeb616ea157` | 91 | 14 | 68 | 15 | 89 | 91 | 89 | 2 | 0 | 0 | 91 | 0 |
| Dashboard / Alpine 3.21.3 | `17163548047` | `1ef76c6bd54f9795f87b7c53b2a2327018ab1ca20ab4e1b034c5c716e08aa71a` | 68 | 0 | 9 | 6 | 41 | 8 | 5 | 9 | 54 | 7 | 5 | 63 |

### Important source-mapping finding

- The fresh API and Worker `package-notice-map.csv` files contain 107 and 92 rows respectively, and every row is classified `COPYRIGHT_NOTICE`. Neither image maps any package to a license/copying text or patent notice. Their `package-source-map.csv` files are empty (0 rows). Therefore the current artifacts do not establish Debian source-package commit provenance or installed-file-to-source-stanza coverage for either image.
- API has 104 direct package-path matches plus 2 shared-source candidates; Worker has 89 direct matches plus 2 shared-source candidates. The remaining rows in each map still point to copyright notices, not license grants.
- Dashboard has 68 source-map rows: 63 contain exact Alpine aports recipe commits; 5 Nginx-related package rows have no source commit. Its 69-row notice map contains 54 `NONE`, 9 shared-source candidates, 5 direct copyright matches, 7 license-text mappings, and 3 patent-notice mappings. Notice kinds overlap across package rows; do not sum them as unique packages.
- Dashboard package-source commits identify recipe revisions, not source-file license scope. The five Nginx rows without commits remain unresolved.

### Required next technical work

1. Extend the audit pipeline to record Debian binary package `Source` metadata (including source package name and source version when different from binary package name/version) from the exact installed package database or repository metadata.
2. Resolve each Debian source package to the exact Debian source version/archive or immutable source commit. Do not infer a source version from the binary version when Debian revision rules make it ambiguous.
3. Generate an installed-file ownership inventory for the priority packages (GCC runtime, glibc, GnuTLS, Kerberos), then map only the relevant installed files to the matching Debian copyright `Files:` stanzas and license text.
4. Distinguish `COPYRIGHT_NOTICE`, `LICENSE_TEXT`, and `PATENT_NOTICE` in all summaries. A copyright file match alone is not license-text coverage.
5. Preserve original SPDX `LicenseRef` and `NOASSERTION` values until the source/file mapping is evidenced.

The fresh audit remains a technical inventory only. No commercial distribution clearance is established.


## Exact-head artifact refresh — PR #7 HEAD cf912e2, 18 Dec 2026

Container Build run [50394177412](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50394177412) completed successfully on exact PR #7 head `cf912e2ca8fd03c7e534cc49adf478fc0a5e3b105cb554b784cb7be844b862f8`. All five PR workflows passed on this head: Container Build `50394177412`, Paper Plugin CI `50394177254`, Dashboard CI `50394177257`, Rust CI `50394177243`, and dependency-lock verification `50394177249`.

Fresh final-runtime audit artifacts downloaded from this exact run:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Legal files extracted |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17270440577` | `aac9d9292132bf89017cc1f061422fed334f22fdcd7f9099769de2bf1c508c0a` | 106 | 19 | 79 | 21 | 103 | 106 |
| Worker / Debian 12 | `17268942916` | `f63f2fd96c8bb6b855a44f556c45bd3d4597c8f1eb0fb86a69b8186d68eef6ef` | 91 | 14 | 68 | 15 | 89 | 91 |
| Dashboard / Alpine 3.21.3 | `17268009472` | `e2d056101369e7ac04022eb8ce60db20f72906b595ab56ea426b59c60d7197b0` | 68 | 0 | 9 | 6 | 41 | 8 |

The counts are scanner/inventory findings, not counts of incompatible packages. The manual-review flags are the audit report's heuristic counts and must not be inferred from the CSV review labels.

### Exact-head notice and source evidence

- API: 106 Debian source-map rows; notice map has 105 direct package-path matches and 2 shared-source candidates. All 107 notice-map rows are classified as copyright notices. The map contains 0 license-text and 0 patent-notice mappings.
- Worker: 91 Debian source-map rows; notice map has 90 direct package-path matches and 2 shared-source candidates. All 92 notice-map rows are classified as copyright notices. The map contains 0 license-text and 0 patent-notice mappings.
- Dashboard: 68 package-source rows, 63 exact Alpine aports recipe commits, 5 Nginx-related rows without exact source commits, and 454 files indexed from exact-version `-doc` packages across 7 source origins. The notice map contains 5 direct copyright matches, 9 shared-source candidates, 1 verified Brotli source-license candidate, and 54 packages with no direct/shared notice candidate. Notice-kind rows include 7 license-text, 3 patent-notice and 5 copyright-notice mappings; categories overlap and are not unique cleared-package counts.

The Debian source maps establish source package names and versions, not source archive hashes, installed-file ownership, or file-level license scope. Debian notice maps still prove copyright-file presence only. The Alpine exact recipe commits and documentation inventory improve source-origin evidence but do not complete installed-file-to-source-stanza mapping. Preserve all original SPDX `LicenseRef` and `NOASSERTION` values.

### Disposition

All five workflows, including the disposable staging checks, passed on exact head `cf912e2`. The audit artifacts refresh the evidence inventory only. GCC runtime, glibc, GnuTLS, Kerberos, libxcrypt and other mixed-license Debian source/file scopes remain open. Alpine AOM, libjpeg-turbo, libmd, libpng, TIFF, tzdata, xz-libs, libuuid and five Nginx package expressions still need review. No container image is cleared for proprietary commercial distribution. This is a technical evidence record, not legal advice or release approval.


## Exact-head artifact refresh — PR #7 HEAD bcc97b2, 19 Dec 2026

Container Build run [50410326798](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50410326798) completed successfully on exact PR #7 head `bcc97b22f3d300a45cd6875fa5c18cbc88d8ca3a67f76e9b2f702a14aba575df`. All five workflows passed: Container Build `50410326798`, Paper Plugin CI `50410326795`, Rust CI `50410326840`, dependency-lock verification `50410326799`, and Dashboard CI `50410326814`. The Container Build jobs included all three runtime image builds, parser tests, staging Compose validation, and disposable staging readiness/smoke.

Fresh final-runtime audit artifacts downloaded and inspected from this run:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Extracted Debian common-license texts | Direct notice matches | Shared-source candidates | No direct/shared match |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17276173559` | `274f6904e6d17abb1a7905d92e635a5fcd870e64346d75f03827990a5d033c02` | 106 | 19 | 79 | 21 | 14 | 104 | 2 | 0 |
| Worker / Debian 12 | `17277282244` | `0c3f76c1a22bd3c9d970d086d7350c08b794036aa64537de488352fe1847551b` | 91 | 14 | 68 | 15 | 14 | 89 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | `17276344165` | `1e8c713e2ddaadb31ee4a092b154d1dfe1f762060ffb6831817dfae8379d7999` | 68 | 0 | 9 | 6 | 0 | 5 | 9 | 54 |

### Debian common-license extraction verification

- Both API and Worker bundles now contain 14 files from `usr/share/common-licenses/`, including GPL-1/2/3, LGPL-2/2.1/3, Apache-2.0, Artistic, BSD, CC0, GFDL and MPL texts. The audit reports 14 extracted Debian common-license texts in each image.
- The package-notice maps retain package-specific exact-path matches. The 14 common-license path entries are not copied as a blanket license attribution to every package. Reports explicitly describe them as shared reference texts, not proof that a particular package or installed file is governed by that license.
- API map: 121 rows, including 104 direct package-path matches and 2 shared-source candidates. Worker map: 106 rows, including 89 direct matches and 2 shared-source candidates. The report's shared-source candidates still require manual mapping.
- API and Worker still have 21/15 packages without usable license expressions, 79/68 unresolved LicenseRef terms, and 19/14 NOASSERTION packages. These are scanner findings, not counts of incompatible packages.
- Dashboard remains unchanged in scope: 68 packages, 63 exact Alpine aports recipe commits, 454 indexed files from exact-version -doc packages, 54 packages without a direct/shared notice candidate, 9 unresolved LicenseRef terms and 6 packages without usable expressions.

The extraction fix closes a missing-evidence class in the audit collector. It does not complete package/source-file mapping, resolve SPDX findings, prove license compatibility, or establish commercial distribution clearance. Preserve original SPDX values. Legal review remains required. PR #7 remains Draft/open/unmerged.


## Exact-head artifact refresh — PR #7 HEAD 991c3b0, 19 Dec 2026

Container Build run [50463947454](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50463947454) completed successfully on exact PR #7 head `991c3b0ba1a204dea2be1e7be0627d21219734529beecaa1ae5ed10c892df7d4`. All five PR workflows passed on this exact head: Container Build `50463947454`, Dashboard CI `50463947475`, Paper Plugin CI `50463947465`, Rust CI `50463947457`, and dependency-lock verification `50463947461`.

The three final-runtime audit artifacts were downloaded and inspected directly:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17300351065` | `60df330cb08d56d3edd46815be2cf854aee3047e3c2b0394bfe2cb895bfd70ff` | 106 | 19 | 79 | 21 | 103 | 120 |
| Worker / Debian 12 | `17300011913` | `2d663e5fae345cd24f9b4085f00f66bebad0bc67684893c54b39db6d16de8049` | 91 | 14 | 68 | 15 | 89 | 105 |
| Dashboard / Alpine 3.21.3 | `17300316167` | `7eb3777dba554409aad8a2fd514adefa55433b45590502d5164f3a2e633b4d63` | 68 | 0 | 9 | 6 | 41 | 8 |

These counts are scanner findings, not counts of incompatible packages. The manual-review flags are heuristics, not legal conclusions.

### Debian: source identity is recorded, file-level scope is not

- The API and Worker artifacts contain exact installed Debian source package/version rows for all 106 and 91 runtime packages respectively. No source version is blank.
- The installed-file inventories contain 3,204 API rows and 3,153 Worker rows. These identify installed paths and owning binary packages.
- API notice map: 104 direct package-path matches and 2 shared-source candidates. Worker: 89 direct matches and 2 shared-source candidates. The package notice maps still classify these matches as copyright notices; the 14 extracted `/usr/share/common-licenses/` files are shared reference texts and are not blanket-attributed to packages.
- The source-version rows and installed-file ownership rows are separate evidence sets. They do not yet correlate installed binaries to exact source-tree files or Debian copyright `Files:` stanzas.
- Priority families remain GCC 12 (`gcc-12-base`, `libgcc-s1`, `libstdc++6`), glibc (`libc6`, `libc-bin`), GnuTLS (`libgnutls30`), Kerberos (`libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`), and libxcrypt (`libcrypt1`). Mixed-license source notices must not be reduced to one package-wide expression without file-level evidence.

### Alpine: source commits improved, five Nginx rows remain unpinned

- Dashboard contains 68 runtime packages; 63 have exact Alpine aports recipe commits, representing 47 distinct commits.
- Five Nginx-related package rows have no exact source commit: `nginx`, `nginx-module-geoip`, `nginx-module-image-filter`, `nginx-module-njs`, and `nginx-module-xslt`.
- The exact-version `-doc` inventory contains 454 files across 7 source origins. The notice map records 7 license-text mappings, 3 patent-notice mappings, and 5 copyright-notice mappings. These are overlapping evidence categories, not unique cleared-package counts.
- 54 packages still have no direct/shared notice candidate. The SPDX inventory retains 9 unresolved `LicenseRef` terms and 6 packages without usable license expressions.
- The five Nginx copyright files are present, but their source commits and exact module-to-source-file scope remain open. AOM, libjpeg-turbo, libmd, libpng, TIFF, tzdata, xz-libs, and libuuid also require source/file-level review.

### Next technical work, in order

1. For Debian, resolve each recorded source package/version to the exact signed source archive and record the `.dsc` and source-file SHA-256 values. Keep this provenance separate from binary package metadata.
2. Parse each exact source package's Debian copyright file using its declared format. Preserve every `Files:` pattern and associated `License:` stanza. Add parser fixtures for wildcards, multi-line fields, and multiple license paragraphs.
3. Build a reviewed mapping from distributed runtime files/binaries to source build outputs and then to source-file stanzas. Do not match installed filesystem paths directly against source-tree glob patterns; those path namespaces differ.
4. For Alpine, resolve the five Nginx package rows to the exact aports revision matching the installed package build. Verify the module sources and bundled copyright scope.
5. Generate a per-artifact compliance matrix that separates source provenance, installed-file ownership, license text, copyright notice, patent notice, and unresolved scope. Keep original SPDX `LicenseRef` and `NOASSERTION` values unchanged until evidence supports a correction.

The exact-head artifacts improve source identity and installed-file inventories, but they do not complete source-file correlation or establish license compatibility. No container image is cleared for proprietary commercial distribution. External legal review remains required. PR #7 remains Draft/open/unmerged.


## Exact-head audit refresh — PR #7 HEAD 3f5d8c3, 19 Dec 2026

Container Build run [50466113173](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50466113173), attempt 2, completed successfully on exact PR #7 head `3f5d8c32dbc5de56e09aa1191e418c82de1dfd27e0a70dbc6510547d6ee3e15`. The retry passed after the first staging attempt encountered Maven Central HTTP 429. All six jobs in the successful attempt passed, including all three final-image builds/audits, parser tests, Compose validation and the full disposable Paper staging smoke test.

Fresh final-runtime audit artifacts:

| Image | Artifact ID | Artifact SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Legal files extracted |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17300464320` | `sha256:536cf8b995672f1afc25445bf45a3774f0543ee69bd711f190976d4afc581cdd` | 106 | 19 | 79 | 21 | 103 | 120 |
| Worker / Debian 12 | `17300977407` | `sha256:ed091634e57dce78beaf3087833eeff54f2849a20b9234c0eaba8877430e5757` | 91 | 14 | 68 | 15 | 89 | 105 |
| Dashboard / Alpine 3.21.3 | `17301445387` | `sha256:5407065ca4b505c29e1c5f9ba416df055b0bdd8b5ce77bd25c07827f6af14c64` | 68 | 0 | 9 | 6 | 41 | 8 |

Dashboard source evidence:
- 63/68 APK binary package rows have exact Alpine aports recipe commits (47 distinct commits); five NGINX package rows do not, because they originate from NGINX's own package repository rather than Alpine aports.
- The five runtime NGINX COPYRIGHT documents correlate with the exact `nginx/pkg-oss` tag `1.27.5-1`, commit `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`. See [NGINX_PACKAGE_SOURCE_EVIDENCE.md](NGINX_PACKAGE_SOURCE_EVIDENCE.md). This closes the repository identity gap for those packaging notices, not the complete upstream component/license review.
- The exact-version Alpine `-doc` inventory contains 454 files across 7 source origins. The notice map has 7 license-text mappings, 3 patent-notice mappings and 5 copyright-notice mappings; these categories overlap. Fifty-four packages still have no direct/shared notice candidate.
- The Dashboard still has 9 unresolved LicenseRef terms, 6 packages without usable expressions and 41 heuristic manual-review flags. These are scanner findings, not counts of incompatible packages.

The corrected DEP-5 parser generated 2,082 Debian copyright-stanza rows for API (1,691 FILES and 391 LICENSE_REFERENCE) and 1,676 for Worker (1,385 FILES and 291 LICENSE_REFERENCE). These rows preserve source notice evidence; they do not yet correlate every installed binary to an exact source-tree file and applicable stanza.

The staging smoke test verified registration, email verification, duplicate rejection, login, permissions, server creation, Paper 1.21.4 startup, plugin pairing, authenticated WebSocket, heartbeat/status, telemetry, logs/history, command execution and deduplication, output capture, moderation, monitoring and credential revocation. The disposable stack was cleaned up.

All counts and mappings remain technical evidence, not legal conclusions. Preserve original SPDX expressions. No image is cleared for proprietary commercial distribution, and independent security/legal review remains separate work. PR #7 remains Draft/open/unmerged.


## Exact-head artifact refresh — PR #7 HEAD d2b1692, 19 Dec 2026

Container Build run [50468183321](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50468183321) completed successfully on exact PR #7 head `d2b1692b2ce2ded8a08d9417cc75d02dd361321b9b235fe63ff0ec591eec1e59`. All 6/6 jobs passed, including final-runtime image builds, SPDX generation, parser tests, staging Compose validation, and the disposable staging integration job. The staging job verified API readiness through Dashboard, Dashboard/database migrations, identity and server lifecycle, then stopped the stack successfully.

Fresh final-runtime audit artifacts:

| Image | Artifact ID | Artifact ZIP SHA-256 | Runtime packages | Extracted legal files |
|---|---:|---|---:|---:|
| API / Debian 12 | `17301459996` | `20fdd49dba3e93e8bb0d33a6e2a7f683bbe294110bbfce1f9bc377297b5b18cf` | 106 | see artifact |
| Worker / Debian 12 | `17302126212` | `874adc8165d62f75a9b94990660ac32e2f651b791c3b9d3d2a0d062b7f2478be` | 91 | see artifact |
| Dashboard / Alpine 3.21.3 | `17301773202` | `b67c4c5f09bcad9d8b385a54545e4638f7aeef68e4e3c282bc178c4aaec5ccde` | 68 | 8 |

Dashboard exact-head findings:
- 68 APK source-origin rows are present in `package-source-map.csv`. The five Nginx package rows have no Alpine aports commit because they originate from the official NGINX package repository; that provenance is documented separately in `NGINX_PACKAGE_SOURCE_EVIDENCE.md`.
- Nine exact-version documentation notice records were harvested from seven Alpine source origins: AOM, GD, libjpeg-turbo, libmd, libwebp, libX11, and libXau.
- AOM now has its exact-version BSD-style LICENSE and separate AOM Patent License 1.0 evidence.
- libmd and libjpeg-turbo now have exact-version composite/source-file license documents. File-level scope remains open.
- tzdata 2025b-r0 has exact source recipe evidence at Alpine aports commit `c4a545b4457088daf2edfe933fecbaa8eeb774a4`, with package metadata declaring Public-Domain. Exact-head artifact `17302840687` records 603 installed tzdata files, all under `usr/share/zoneinfo/`; it contains neither `tzdata-utils` nor an installed `posixtz` executable. The recipe moves `usr/bin` into the `tzdata-utils` subpackage, so the separate posixtz source archive is not part of this audited runtime image. See `ALPINE_TZDATA_SOURCE_EVIDENCE.md`. Preserve the original SPDX expression; this is a candidate mapping, not legal clearance.
- The original SPDX `LicenseRef` and `NOASSERTION` values have not been rewritten.

The artifacts are technical inventories and evidence bundles, not a legal opinion, independent security audit, or distribution clearance. PR #7 remains Draft/open/unmerged.


### Alpine xz-libs runtime file mapping — 19 Dec 2026

Exact Dashboard artifact `17301773202` maps `xz-libs 5.6.3-r1` to only `usr/lib/liblzma.so.5` and `usr/lib/liblzma.so.5.6.3`. The APK source origin is `xz`, pinned to aports commit `0e019d9722d6d8e51ef4658074b2bc736f60b4dc`. Upstream XZ Utils v5.6.3 `COPYING` states that liblzma is 0BSD, while other parts of the larger source package use separate terms. The candidate mapping is scoped to these two installed library paths; the original aggregate SPDX expression is preserved. See `docs/legal/ALPINE_XZ_LIBS_SOURCE_EVIDENCE.md`.


### Exact-head libjpeg-turbo runtime scope — PR #7 HEAD 8225222, 19 Dec 2026

Dashboard artifact `17303770874` from Container Build run `50472118513` records two installed paths for `libjpeg-turbo 3.0.4-r0`: `usr/lib/libjpeg.so.8` and `usr/lib/libjpeg.so.8.3.2`. Exact Alpine aports recipe commit `30b4b4d47dba66db916d78a58ea7a4639447a04f` builds the shared `jpeg` target and moves `libturbojpeg.so.*` into a separate `libturbojpeg` subpackage; no TurboJPEG shared-library path is present in this audited main-package runtime file set.

Upstream 3.0.4 LICENSE.md assigns the libjpeg API to IJG, the TurboJPEG API/programs to Modified BSD-3-Clause, and states that zlib terms for SIMD code are subsumed by IJG in the libjpeg API context. The exact-version shared target definition assembles `jpeg` from `JPEG_SOURCES` and SIMD objects. This supports an IJG candidate for the two installed runtime paths. The complete upstream LICENSE.md, including the binary-distribution IJG attribution wording, is present in the generated Alpine notice bundle.

The original package-level SBOM expression `BSD-3-Clause AND IJG AND Zlib` remains unchanged. The evidence does not reconstruct ELF object provenance and is not legal clearance. Detailed source and package evidence: [ALPINE_LIBJPEG_TURBO_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBJPEG_TURBO_RUNTIME_SOURCE_EVIDENCE.md).


### Exact-head AOM runtime artifact correlation — PR #7 HEAD a36c28c, 19 Dec 2026

Container Build run `50474393855` completed the Dashboard image build and uploaded artifact `17303728651` (ZIP digest `sha256:0c4f866095c8efad565d5d14af4fe82a141a06f4e567c7ed445dc7f888c9c8c3`). The artifact identifies `aom-libs 3.11.0-r0` in Alpine 3.21.3 and records exactly two installed runtime paths: `usr/lib/libaom.so.3` and `usr/lib/libaom.so.3.11.0`. Its notice map has separate license-text and patent-notice entries for source package `aom`.

The inventory retains `LicenseRef-AND AND BSD-2-Clause AND LicenseRef-custom`, with `NOASSERTION` and unresolved `LicenseRef-AND` / `LicenseRef-custom`. Exact version-pinned Alpine and upstream source evidence, including the separate AOM Patent License 1.0, is recorded in [ALPINE_AOM_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_AOM_RUNTIME_SOURCE_EVIDENCE.md). This correlation does not resolve the custom identifiers or establish ELF object-to-source provenance. No SPDX expression was changed and no legal clearance is claimed.


### Exact-head Alpine libpng runtime artifact correlation — PR #7 HEAD 91b4741

Container Build run `50474784720` uploaded Dashboard audit artifact `17302840687` (ZIP SHA-256 `acebf7a69afa01727ea60efac6b9ef79cd864fad1e8861cb6cac614f71cecd33`). It records `libpng 1.6.47-r0` and exactly two installed runtime paths: `usr/lib/libpng16.so.16` and `usr/lib/libpng16.so.16.47.0`.

The exact Alpine recipe commit is `b7f398fb35c0533ad2b0d3b693c09dcb08eb5974`; it pins upstream v1.6.47 source and applies the version-matched APNG patch. The signed upstream v1.6.47 tag resolves to commit `872555f4ba910252783af1507f9e7fe1653be252`. The upstream shared-library build definition identifies the core source modules and conditional architecture-specific implementations; relevant source headers refer to PNG Reference Library License version 2.

This supports a scoped `Libpng` candidate for the two installed shared-library paths. The package inventory remains unchanged (`license_declared=Libpng`, `license_concluded=NOASSERTION`, manual review). Exact ELF object provenance and complete patch-hunk review remain outside this evidence. See [ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md). No legal clearance is claimed.


### Exact-head Alpine libbz2 runtime artifact correlation — PR #7 HEAD 9eefe83

Container Build run `50475740031` uploaded Dashboard audit artifact `17305415815` (ZIP SHA-256 `8feaacff93d34f6038c93a4a78d559ef870d53f2bf3d67ffee0a81fb39f169b0`). It records `libbz2 1.0.8-r6` with exactly two installed runtime paths: `usr/lib/libbz2.so.1` and `usr/lib/libbz2.so.1.0.8`.

The exact Alpine aports recipe commit is `33283848034c9885d984c8e8697c645c57324938`. It pins upstream bzip2 1.0.8 source archive SHA-512 `083f5e675d73f3233c7930ebe20425a533feedeaaa9d8cc86831312a6581cefbe6ed0d08d2fa89be81082f2a5abdabca8b3c080bf97218a1bd59dc118a30b9f3`, declares `bzip2-1.0.6`, and creates a separate `libbz2` subpackage containing the versioned shared objects. Upstream bzip2 1.0.8 documentation scopes its license to the associated `libbzip2` library as well as the command-line program and documentation.

The SBOM remains unchanged: `license_declared=bzip2-1.0.6`, `license_concluded=NOASSERTION`, manual review. Exact ELF object provenance and complete patch-effect review remain outstanding. See [ALPINE_LIBBZ2_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBBZ2_RUNTIME_SOURCE_EVIDENCE.md). No legal clearance is claimed.


## Consolidated review queue — 19 Dec 2026

The exact Dashboard package inventory and grouped remaining work are recorded in [CONTAINER_IMAGE_REVIEW_DISPOSITION.md](CONTAINER_IMAGE_REVIEW_DISPOSITION.md). Baseline: artifact `17305415815` from Container Build run `50475740031`, ZIP SHA-256 `8feaacff93d34f6038c93a4a78d559ef870d53f2bf3d67ffee0a81fb39f169b0`, generated on PR #7 commit `9eefe83f29ae81dff96fc80de97eaf0a1f86502bcc112dea7ce7f42bea0e4fe6`.

The register groups the 35 `MANUAL REVIEW` rows into six with existing scoped evidence and 29 grouped follow-ups; keeps all six `UNRESOLVED LICENSE` rows unchanged; and records 27 `Metadata review` rows without claiming legal clearance. This is a workflow consolidation only. Original SPDX data remains unchanged, and commercial container redistribution remains uncleared.

## Exact-head artifact refresh — PR #16 HEAD cac8a37, 18 Dec 2026

Container Build run [50360960573](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50360960573) completed successfully on exact PR #16 HEAD `cac8a37a936010a5490803af4e7ce4766a075af045413e255e622748ab2b2027`. The three final-runtime audit artifacts were downloaded and inspected directly.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct notice matches | Shared-source candidates | No direct/shared match |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12.15 | `17255821406` | `69c35b6bb6725206a076af77ebedf6a7f22c788764ac26ccc9ae30b194538849` | 106 | 19 | 79 | 21 | 103 | 106 | 104 | 2 | 0 |
| Worker / Debian 12.15 | `17255841238` | `7d204446aaf6030587ea3a27d7c76c921caaccdf3ba37701b18af147d626e945` | 91 | 14 | 68 | 15 | 89 | 90 | 89 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | `17254827618` | `6b6f4d843540569cad9efd12df06f91b9a3b3901259f9810efdc3923343cf394` | 68 | 0 | 9 | 6 | 41 | 8 | 5 | 9 | 54 |

### Priority package evidence

- **Dashboard AOM:** `aom-libs 3.11.0-r0` owns `usr/lib/libaom.so.3` and `usr/lib/libaom.so.3.11.0`. The exact-version `aom-doc 3.11.0-r0` bundle now includes `LICENSE` (SHA-256 `4764a286d8b2faeaf42f4418e7d7a28d58fc8fd4d00a3d0a7f44b0a4099de7f2`) and the separate Alliance for Open Media Patent License 1.0 `PATENTS` file (SHA-256 `661fb8e504744e95587b556b94a58343448300606a41bea8c7a9b97125696e61`). This closes the prior missing-notice evidence gap, but the patent notice is not a substitute for a copyright license and the installed shared object's exact source-file license scope remains unverified. Preserve the original `LicenseRef-AND AND BSD-2-Clause AND LicenseRef-custom` expression.
- **Dashboard libmd:** `libmd 1.1.0-r0` owns `libmd.so.0` and `libmd.so.0.1.0`. Exact-version `libmd-doc 1.1.0-r0` now contributes `COPYING` (SHA-256 `4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6`). Its copyright text separates BSD-3-Clause default/sha2, BSD-2-Clause rmd160 and md2, public-domain md4/md5/sha1, Beerware helper, and ISC manual pages. The artifact contains no ELF symbol/object-to-source mapping for the installed shared object, so the applicable subset is not established.
- **API and Worker libmd:** both contain Debian `libmd0 1.0.4-2`, with installed files `libmd.so.0` and `libmd.so.0.0.5`, plus a direct package-owned `usr/share/doc/libmd0/copyright`. The copyright file has the same multi-stanza source scope. The runtime shared object has not been mapped to the individual source stanzas. Keep its original SPDX LicenseRef values and manual-review status.
- **API and Worker tzdata:** both contain Debian `tzdata 2026f-0+deb12u1`; the direct package-owned copyright notice says `Files: *` and `License: public-domain`. This is direct package evidence for the timezone database, but the SBOM's original `LicenseRef-public-domain` / `NOASSERTION` remains unchanged pending review of the mapping.
- **Dashboard tzdata:** Alpine `tzdata 2025b-r0` maps to exact aports recipe commit `c4a545b4457088daf2edfe933fecbaa8eeb774a4`, but the runtime and exact-version -doc inventories contain no corresponding legal notice. Source recipe metadata declares Public Domain; this remains metadata-only evidence, not a delivered notice or final file-level clearance.

### Disposition

The AOM and libmd notice bundles are now present in the Dashboard audit artifact, and Debian tzdata has a direct copyright notice in API/Worker. The remaining blockers are file-level source mapping for AOM/libmd shared objects and missing Alpine tzdata notice evidence. The broader API/Worker mixed-license review also remains open. No SPDX values were rewritten. These artifacts are technical evidence only, not legal advice or commercial-distribution clearance.

## Exact-head artifact refresh — PR #16 HEAD 42855ed, 19 Dec 2026

Container Build run [50396264106](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50396264106) completed successfully on exact PR #16 HEAD 42855edb90169eaca92e0c099a3140c05a2b80de3375ddf2279894c9cd851a64. All 11 check-runs passed, including the full disposable Paper 26.3 / Java 25 staging smoke. The three final-runtime image audit artifacts were downloaded and inspected.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | 17270758157 | 6348f262ebc64b03dc8686d026dd3b90ec43b41b6ffed5505832b9429ab7d541 | 106 | 19 | 79 | 21 | 103 | 106 |
| Worker / Debian 12 | 17270957286 | cf8ee5b38c7f18595b8b8cf3cf791f2e419d075daecafa00992b3de177fc70a3 | 91 | 14 | 68 | 15 | 89 | 91 |
| Dashboard / Alpine 3.21.3 | 17270234236 | 73435eeb880ead9bbe4c33bf2319899b1a0765c3f84f9b9055cf8b6215bad130 | 68 | 0 | 9 | 6 | 41 | 8 |

### Exact-head notice interpretation

- API and Worker direct/shared notice matches remain copyright notices only: 0 packages mapped to license/copying texts and 0 to patent notices. Their 19/14 NOASSERTION entries, 79/68 unresolved LicenseRef terms, and 21/15 entries without a usable expression remain open.
- Dashboard retains 54 packages without direct/shared notice matches, 9 shared-source candidates, 5 direct copyright matches, 7 license-text mappings, and 3 patent-notice mappings. These categories overlap and do not represent cleared package counts.
- Dashboard AOM/libmd shared-object source-to-file scope and Alpine tzdata notice coverage remain unresolved. Do not infer license scope from a source recipe commit alone.
- Preserve every original SPDX LicenseRef and NOASSERTION value. Scanner flags are not incompatibility findings.

All three runtime images are technically inventoried. License review remains open and no commercial distribution clearance is established. This is technical evidence, not legal advice or release approval.


## External runtime notice carry-forward — 19 Dec 2026

PR #7 exact HEAD `19880e5e7837d2aadcd0fd93e34c4ab8b85c7ef876e18f31952ce3408145dfee` adds eight version-pinned external runtime license/notice texts and a 12-row package-to-notice manifest. The PR #16 Dashboard Dockerfile retains its non-root runtime and writable `/tmp` PID hardening while copying those texts and the manifest into the final image. The evidence and SHA-256 checks are recorded in [EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md](EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md). This is notice-delivery evidence only; no SPDX conclusion or legal clearance changes. Exact-head container artifact verification must be repeated after this integration.


## Latest exact-head audit — PR #16 HEAD 29c1a2d, 20 Dec 2026

Container Build run [50538376486](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50538376486) completed successfully. The three final-runtime audit artifacts were downloaded, inspected, and their SHA-256 digests matched GitHub's artifact digests.

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17330231837` | `3a08094a77fc67d1e66f0725eb08fe84f2874a21a9a96e8cbd826d7482c57cca` | 106 | 19 | 79 | 21 | 103 | 120 |
| Worker / Debian 12 | `17329813328` | `4cf7437b0c5e6e21035ba5d6be8d8c64d8b305e57cb349533a2f71e20e7fa869` | 91 | 14 | 68 | 15 | 89 | 105 |
| Dashboard / Alpine 3.21.3 | `17330077458` | `80ff06fe8231c456922a3afd43b024320d8e171f54de229a702231c756a77784` | 68 | 0 | 9 | 6 | 41 | 17 |

### Current interpretation

- Dashboard package counts and unresolved rows are unchanged from the previously consolidated 68-package register. The latest image includes the eight external runtime license/notice texts and 12-row provenance manifest. Five NGINX package expressions and Alpine tzdata remain unresolved.
- API and Worker retain their separate Debian inventories. Exact-version source mappings and copyright documents exist for GCC runtime packages and glibc, but source/copyright evidence does not establish the full license scope of the installed binaries. Their `LicenseRef` and `NOASSERTION` values remain unchanged.
- API has an additional `libssh2-1 1.10.0-3+deb12u1` row with direct DEP5 notice evidence and source mapping; the SBOM still records `LicenseRef-BSD3`. This requires explicit identifier validation, not an automatic conversion.
- Debian tzdata has a direct DEP5 notice declaring the database public domain, but the SBOM keeps `LicenseRef-public-domain`. Preserve this unresolved state pending a reviewed SPDX representation.

Detailed package/version findings, artifact digests, and per-family disposition are in [CONTAINER_IMAGE_LICENSE_TRIAGE.md](CONTAINER_IMAGE_LICENSE_TRIAGE.md). Dashboard-specific grouped work remains in [CONTAINER_IMAGE_REVIEW_DISPOSITION.md](CONTAINER_IMAGE_REVIEW_DISPOSITION.md).

The successful image build and artifact audit confirm inventory and notice extraction only. They do not establish legal compatibility or commercial redistribution clearance. No SBOM expression was changed and no package was marked cleared.
