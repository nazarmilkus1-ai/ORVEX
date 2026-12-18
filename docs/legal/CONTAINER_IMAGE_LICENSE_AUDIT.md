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
