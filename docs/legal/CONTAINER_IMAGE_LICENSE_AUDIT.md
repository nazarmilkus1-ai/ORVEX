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
