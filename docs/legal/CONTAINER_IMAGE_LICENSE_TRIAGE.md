# Container image license triage

Date: 2026-12-11

## Scope and method

This is a first manual pass over the final-runtime audit bundles from Container Build run `48797636702`:

- API: Debian 12, artifact `16528526927`.
- Worker: Debian 12, artifact `16528249700`.
- Dashboard: Alpine 3.21.3, artifact `16528653066`.

The review compared each unresolved package entry in `package-inventory.csv` with the corresponding copyright or license text extracted from the same final image. It records evidence-backed candidate mappings only. It does not rewrite the SPDX SBOM, prove which license applies to every installed binary, or provide legal clearance.

## Evidence-backed candidate mappings

| Image/package | Evidence found in extracted notice | Candidate interpretation | Remaining limitation |
|---|---|---|---|
| API + Worker: `base-files` | Debian copyright notice states the package is distributed under GPL, version 2 or later. | GPL-2.0-or-later candidate. | Package-level notice; preserve the full notice and confirm file scope. |
| API + Worker: `libgcrypt20` | Notice explicitly says the library is LGPLv2.1+; manuals and tools are GPLv2+. | LGPL-2.1-or-later candidate for the shared library. | Confirm the installed package contains only the library files covered by that statement. |
| API: `librtmp1` | Debian copyright notice includes the GNU Lesser General Public License and points to LGPL-2.1 text. | LGPL-2.1-or-later candidate. | Confirm exact source-file scope for the installed shared library. |
| API: `libselinux1` | Debian copyright notice explicitly describes libselinux as public-domain software. | Public-domain declaration recorded by the upstream notice. | Keep the notice and confirm no separately licensed bundled files are in scope. |
| API + Worker: `libsemanage-common`, `libsemanage2` | Debian copyright notice states LGPL version 2.1 or later. | LGPL-2.1-or-later candidate. | Confirm package/file scope and retain the notice. |
| API: `libssh2-1` | Debian copyright file explicitly declares `License: BSD3` and includes the three-condition redistribution terms. | BSD-3-Clause candidate. | The SPDX scanner's custom identifier should remain recorded until the mapping is reviewed against the exact package source. |
| API + Worker: `libtasn1-6` | Notice says the library is LGPLv2.1+; build system, tests, and command-line tools are GPLv3+. | LGPL-2.1-or-later candidate for the runtime library package. | Do not apply the separate tools' GPL terms to the library without file-level evidence. |
| API + Worker: `tzdata` | Debian copyright notice states the timezone database is public domain. | Public-domain declaration recorded by the Debian notice. | Keep the source notice with the distribution. |
| Dashboard: `nginx`, `nginx-module-geoip`, `nginx-module-image-filter`, `nginx-module-njs`, `nginx-module-xslt` | Each extracted Alpine COPYRIGHT file contains the same two-condition BSD-style redistribution terms. | BSD-2-Clause candidate for the covered Nginx code. | Confirm the Alpine source package's file-level scope and any separately licensed bundled code. |
| Dashboard: `tzdata` | Alpine package metadata declares `Public-Domain`. No corresponding legal text was extracted in this bundle. | Public-domain metadata candidate only. | Keep unresolved until the source package's copyright evidence is attached. |

## Still unresolved

### Debian API

The following package entries remain unresolved after this first pass:

- `debian-archive-keyring`: its notice distinguishes public-domain archive keys from GPL-licensed support files. A single package-level expression would hide that split.
- `gcc-12-base`, `libgcc-s1`, `libstdc++6`: the GCC notice describes a mixture of GPL and LGPL components, including the GCC Runtime Library Exception. The exact installed files and applicable exception text need to be mapped.
- `libc-bin`, `libc6`: the glibc notice contains multiple file-level licensing terms and exceptions. Do not collapse it to one expression.
- `libcrypt1`: the notice identifies LGPL-2.1-or-later as the overall license but also lists files under other licenses.
- `libgnutls30`: the notice distinguishes the main library (LGPL-2.1-or-later) from GnuTLS Extra and other separately licensed files. The installed binary contents need file-level mapping.
- `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`: the MIT Kerberos copyright notice is available, but the exact shared-source-package mapping for every installed binary still needs confirmation.

### Debian Worker

The Worker image has the same unresolved set except for API-only packages `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`, `librtmp1`, and `libssh2-1`.

### Dashboard

- `aom-libs`, `libmd`, and `xz-libs`: custom identifiers such as `LicenseRef-AND`, `LicenseRef-custom`, and `LicenseRef-Public-Domain` remain without extracted package copyright texts in this artifact.
- `tzdata`: metadata says `Public-Domain`, but the source copyright evidence was not extracted.
- The five Nginx package entries have candidate BSD-2-Clause mappings above, but their SPDX custom identifiers remain in the original inventory pending a verified file-level mapping.

## Release handling

1. Do not replace unresolved `LicenseRef` values with guessed SPDX identifiers.
2. Keep the extracted copyright and license texts in the distribution notice bundle.
3. Confirm package source and installed-file scope for the unresolved entries.
4. Re-run the final-image audit after any base-image or package-set change.
5. Keep all three container images uncleared for proprietary commercial distribution until the remaining file-level review and required-notice checks are complete.

This document records technical evidence and candidate mappings. It is not legal advice or a release approval.


## Alpine package metadata cross-check

The official Alpine v3.21 package pages were checked against the versions in the image inventory:

- `aom-libs 3.11.0-r0`, x86_64: Alpine lists `BSD-2-Clause AND custom`. This confirms the BSD-2-Clause metadata term, but the custom term remains unidentified and unresolved. [Official package record](https://pkgs.alpinelinux.org/package/v3.21/main/x86_64/aom-libs)
- `libmd 1.1.0-r0`, x86_64: Alpine lists `BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain`. This reconciles the scanner's custom references with the package metadata, but it does not prove which terms apply to each installed file. Keep file-level review open. [Official package record](https://pkgs.alpinelinux.org/package/v3.21/main/x86_64/libmd)
- `xz-libs`: the current Alpine v3.21 x86_64 page lists `5.8.5-r0`, while the audited image contains `5.6.3-r1`. The current page cannot be used as evidence for the older installed package. [Current package record](https://pkgs.alpinelinux.org/package/v3.21/main/x86_64/xz-libs)
- `tzdata`: the current Alpine v3.21 x86_64 page lists `2026f-r0`, while the audited image contains `2025b-r0`. The Public-Domain metadata is corroborative only; obtain the exact older package record or source metadata before closing the item. [Current package record](https://pkgs.alpinelinux.org/package/v3.21/main/x86_64/tzdata)

These package pages are source-package metadata, not a substitute for matching the installed binary files to their exact source files and notices.


## Повторний тріаж за свіжими образами PR #7. 11.12.2026

Джерело: свіжі runtime audit bundles з Container Build run `48853648084` на commit `ff9071c9c5cd8cad4db2e60f85b26bc5dd9e043b1f98ecf4c5d65f511a2de1a9`:

- API artifact `16560300630`, Debian 12.15.
- Worker artifact `16557704149`, Debian 12.15.
- Dashboard artifact `16559338147`, Alpine 3.21.3.

Повторно звірено актуальні версії пакетів і copyright-файли, витягнуті саме з цих образів. Старі candidate mappings нижче не переносяться на інші версії автоматично.

### Додаткові evidence-backed findings

| Image/package and exact version | Evidence from this image | Candidate interpretation | Remaining limitation |
|---|---|---|---|
| API + Worker: `libcrypt1 1:4.4.33-2` | Debian copyright file identifies libxcrypt overall license as LGPL-2.1-or-later, while listing individual BSD-licensed and public-domain files. | LGPL-2.1-or-later candidate for the library's overall licensing statement. | Do not flatten file-level exceptions and other licenses into one package-wide expression without mapping installed binaries to source files. |
| API: `libssh2-1 1.10.0-3+deb12u1` | Exact extracted Debian copyright file declares `License: BSD3` for upstream and Debian files and includes the three-condition terms. | BSD-3-Clause candidate. | Keep original SBOM metadata unchanged until exact package source mapping is reviewed. |
| API + Worker: `tzdata 2026f-0+deb12u1` | Exact extracted Debian copyright file declares the IANA timezone database public domain. | Public-domain declaration for the timezone database. | Retain the notice; verify whether the package contains any separately licensed auxiliary files. |
| API + Worker: `gcc-12-base 12.2.0-14+deb12u1`, `libgcc-s1 12.2.0-14+deb12u1`, `libstdc++6 12.2.0-14+deb12u1` | The exact GCC copyright file contains GPLv3 terms and GCC Runtime Library Exception 3.1, and separately describes LGPL runtime libraries. | GPLv3 WITH GCC-exception candidate only for files explicitly covered by the exception; LGPL candidates for files explicitly identified as LGPL runtime libraries. | The copyright file describes many GCC components. The exact shared-library file mapping remains open. |
| API + Worker: `libc6 2.36-9+deb12u14`, `libc-bin 2.36-9+deb12u14` | Exact glibc copyright file identifies the main GNU C library as LGPL-2.1-or-later, utilities as GPL-2, and includes additional file-specific licenses. | LGPL-2.1-or-later candidate for the main C library; GPL and other terms apply to separately identified files. | Package-level blanket mapping is unsafe. Map installed binaries and utilities to the corresponding file sections. |
| API + Worker: `libgnutls30 3.7.9-2+deb12u7` | Exact copyright file says the main library is LGPL-2.1-or-later and distinguishes GnuTLS Extra, utilities, bindings, and other components under separate terms. | LGPL-2.1-or-later candidate for the main GnuTLS library. | Confirm the installed package's binary contents against the notice's component boundaries. |
| API: `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`, all `1.20.1-2+deb12u5` | The exact MIT Kerberos copyright files are present for the installed packages. They contain an MIT redistribution grant and additional source-file-specific terms, including bundled components. | MIT-style candidate for files covered by the opening grant only. | Do not assign one blanket MIT expression to all binaries. Map each installed shared object to its source-file license sections. |

### Fresh unresolved package list

- API: `base-files`, `debian-archive-keyring`, GCC runtime packages, glibc packages, `libcrypt1`, `libgcrypt20`, `libgnutls30`, MIT Kerberos packages, `libselinux1`, `libsemanage-common`, `libsemanage2`, `libtasn1-6`, and other entries listed in artifact `16560300630`.
- Worker: same Debian core families, without API-only MIT Kerberos, `librtmp1`, and `libssh2-1`; exact list is in artifact `16557704149`.
- Dashboard: `nginx 1.27.5-r1`, `nginx-module-geoip 1.27.5-r1`, `nginx-module-image-filter 1.27.5-r1`, `nginx-module-njs 1.27.5.0.8.10-r1`, `nginx-module-xslt 1.27.5-r1`, and `tzdata 2025b-r0` have no usable SPDX expression in the fresh artifact. Five Nginx copyright files still contain the same two-condition BSD-style terms; the exact installed file scope remains to be confirmed. Alpine tzdata notice was not extracted.

### Fresh audit counts

| Image | Runtime packages | No usable license expression | Unresolved LicenseRef terms | Manual-review flags |
|---|---:|---:|---:|---:|
| API | 106 | 21 | 79 | 103 |
| Worker | 91 | 15 | 68 | 89 |
| Dashboard | 68 | 6 | 9 | 41 |

These are scanner/audit counts, not counts of incompatible packages. No container image receives distribution clearance from this review. Preserve original SBOM expressions until exact source-to-binary mapping is complete.


## Повторна перевірка артефактів на точному head PR #7. 14.12.2026

Перевірено три audit ZIP artifacts із Container Build run `48875548683`, commit `d83d85776674ba03ea758a735f61e514532bc7a39a950e6fe6d201c6d1546e22`:

- API artifact `16568583431`, Debian 12.15.
- Worker artifact `16570265373`, Debian 12.15.
- Dashboard artifact `16570175342`, Alpine 3.21.3.

Артефакти завантажено та перевірено безпосередньо. Дані нижче замінюють старі audit counts для цього commit. Старі evidence mappings не переносяться на нові версії пакетів без перевірки.

### Актуальні counts

| Image | Runtime packages | Declared NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 |

Counts are scanner findings, not counts of incompatible packages. A package with a usable SPDX expression can still require manual review because the expression combines licenses for separate files or components.

### Direct package-to-notice filename correlation

The audit ZIPs were checked for copyright files whose extracted path directly names the installed package:

- Debian API: 104 of 106 package names have a matching `/usr/share/doc/<package>/copyright` artifact. `libgcc-s1` and `libstdc++6` do not have separately named files in the extracted set; both belong to the GCC source-package family and need source-to-binary mapping against the `gcc-12-base` notice.
- Debian Worker: 89 of 91 package names have a matching direct notice. The same two GCC runtime packages lack separately named files.
- Alpine Dashboard: five Nginx packages have corresponding `/usr/share/licenses/<package>/COPYRIGHT` files. The other 63 packages have no directly named legal file in the extracted set. This does not mean all 63 are missing notices: Alpine package metadata, source package records and bundled component notices need separate correlation.

A direct filename match proves only that a package-named notice was present in the image. It does not establish that every installed binary or bundled file is covered by the notice.

### Current packages without a usable SPDX expression

API:
- `base-files 12.4+deb12u15`
- `debian-archive-keyring 2023.3+deb12u2`
- `gcc-12-base 12.2.0-14+deb12u1`
- `libc-bin 2.36-9+deb12u14`, `libc6 2.36-9+deb12u14`
- `libcrypt1 1:4.4.33-2`
- `libgcc-s1 12.2.0-14+deb12u1`, `libstdc++6 12.2.0-14+deb12u1`
- `libgcrypt20 1.10.1-3+deb12u1`
- `libgnutls30 3.7.9-2+deb12u7`
- MIT Kerberos packages: `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`, all `1.20.1-2+deb12u5`
- `librtmp1 2.4+20151223.gitfa8646d.1-2+b2`
- `libselinux1 3.4-1+b6`
- `libsemanage-common 3.4-1`, `libsemanage2 3.4-1+b5`
- `libssh2-1 1.10.0-3+deb12u1`
- `libtasn1-6 4.19.0-2+deb12u1`
- `tzdata 2026f-0+deb12u1`

Worker has the same list except API-only MIT Kerberos packages, `librtmp1`, and `libssh2-1`.

Dashboard:
- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`
- `tzdata 2025b-r0`

### Next technical steps

1. Debian: correlate each installed binary and executable with its exact Debian source package and copyright stanza. Prioritize GCC runtime, glibc, libxcrypt, GnuTLS, Kerberos and archive keyring.
2. Alpine: retrieve exact v3.21 source package records for the installed versions and map package file lists to source copyright/license files. Do not use current package pages for older package versions.
3. Preserve every original SPDX expression. Add reviewed conclusions only to a separate evidence ledger with package version, source package/version, installed file list, license stanza and source URL.
4. Re-run the audit after any image or package update.

**Release status:** API, Worker and Dashboard images remain uncleared for proprietary commercial distribution. The fresh artifacts improve the evidence inventory but do not resolve the remaining file-level mapping or legal compatibility review. This is a technical audit, not legal advice or release approval.


## Container audit refresh on README commit. 14.12.2026

The Container Build for PR #7 commit `53362eb155fd3df862d5453077f57405f8db2759115723b690b0f589fafbcf50` completed successfully. Downloaded and inspected the three audit ZIP artifacts from run `49290905986`:

- API artifact `16753457326`, SHA-256 `8a675a7885e4f6db400e58f7523754b5a7b1d7d5e014e41f0dff29d63381f8a6`.
- Worker artifact `16753053707`, SHA-256 `6f9b10412f04dbeefe4c72b970a49443929d534a4091b1252069d17652ef29f7`.
- Dashboard artifact `16751727967`, SHA-256 `faf419b006fc031acd09e015d3afbcc93a2e1563ce0b8b3f9f0f187f6ba3d70f`.

### Refreshed scanner counts

| Image | Runtime packages | Declared NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 |

The counts match the previous artifact set. This is a fresh artifact-level confirmation, not a new license conclusion.

### Direct notice filename correlation rechecked

- API: 104/106 Debian package names have a directly named copyright notice. The two exceptions remain `libgcc-s1` and `libstdc++6`.
- Worker: 89/91 Debian package names have a directly named copyright notice. The same two GCC runtime exceptions remain.
- Dashboard: five Nginx packages have corresponding COPYRIGHT files. The remaining 63 Alpine packages still need exact package/source metadata and file-level notice mapping.

The inventory CSV and SPDX SBOM were inspected in each artifact. The audit output does not yet include a complete installed-file-to-source-package/license-stanza mapping. No package was reclassified and no original SPDX expression was changed.

### CI status for the README commit

All five workflows succeeded on exact commit `53362eb155fd3df862d5453077f57405f8db2759115723b690b0f589fafbcf50`:

- Rust CI `49290905966`: success.
- Container Build `49290905986`: success.
- Generate and verify dependency locks `49290906015`: success.
- Paper Plugin CI `49290906061`: success.
- Dashboard CI `49290906165`: success.

Container Build produced the three refreshed audit artifacts above. The image license review remains open. Counts and notices are evidence only, not legal compatibility conclusions or distribution clearance.


## Installed-file and notice-path inventory refresh. 14.12.2026

Verified Container Build run `49309562342` on PR #7 head `0e8638ff571cbd90d218bf6f5e2b69da22557df970b44ed5f0baf2528a19a7de`. All five workflows succeeded on this exact head: Rust CI, Container Build, dependency-lock verification, Paper Plugin CI, and Dashboard CI. Container Build jobs also succeeded for parser unit tests, staging Compose validation, all three image builds, and the full staging stack smoke test.

Downloaded and inspected the three final-runtime audit bundles:

- API artifact `16763341638`, SHA-256 `6ca8da7fc23abdd501281508ff2369dfaf1238de408cd28c7df352157baeb791`.
- Worker artifact `16763770305`, SHA-256 `57ddb83a40ecab35f635661de5835261fa0ed191a5babd62c5eee0c0d2b8e58c`.
- Dashboard artifact `16763531084`, SHA-256 `d65504f7b38f39f2d060f21a88f5bc0435b03c0b5be532862f4541cb611feffe`.

### Installed-file inventory coverage

The refreshed `package-files.csv` now maps installed paths for every SBOM package in all three runtime images:

| Image | Runtime packages | Packages represented in file inventory | Installed file paths |
|---|---:|---:|---:|
| API | 106 | 106 | 3,204 |
| Worker | 91 | 91 | 3,153 |
| Dashboard | 68 | 68 | 1,362 |

Debian multiarch package names are normalized before matching the dpkg file lists to SBOM package records. Installed paths are filtered against files and links present in the exported runtime filesystem, so directory-only entries and paths absent from the final image are excluded.

### Exact package-owned notice path correlation

The new `package-notice-map.csv` compares each package manager file list with legal-text paths extracted from the same final image:

| Image | Direct package-to-notice path match | No direct match |
|---|---:|---:|
| API | 104 / 106 | 2 |
| Worker | 89 / 91 | 2 |
| Dashboard | 5 / 68 | 63 |

- API and Worker: the only packages without a direct package-owned notice path are `libgcc-s1` and `libstdc++6`. Both are GCC runtime packages. Their source-package relationship and applicable GCC copyright/license stanzas still need explicit verification against dpkg source metadata and installed binary contents.
- Dashboard: all five Nginx packages have an exact installed-path match to their package-specific `usr/share/licenses/<package>/COPYRIGHT` file. The other 63 packages have no exact package-owned notice path. This is not proof that 63 packages lack required notices: shared source packages, Alpine package metadata, and bundled component notices remain to be correlated. In particular, `tzdata` has no direct path match in this artifact.
- A direct path match establishes package ownership of a notice file according to package-manager metadata. It does not establish that every installed binary or bundled file is covered by the notice.

### Refreshed scanner counts

| Image | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 |

These are scanner findings, not counts of incompatible packages. Original SPDX expressions remain unchanged.

### Next review steps

1. Read Debian dpkg status source-package metadata and correlate `libgcc-s1` and `libstdc++6` with the exact GCC source package and the installed GCC runtime file set.
2. For Alpine, correlate each package with its exact source package/version and the corresponding source copyright/license files. Prioritize `tzdata`, `aom-libs`, `libmd`, `xz-libs`, and packages with custom SPDX terms.
3. Keep candidate shared-source mappings separate from direct package-owned notice matches. Do not automatically convert either into SPDX conclusions.
4. Keep all images uncleared for proprietary commercial distribution until file-level scope and required notice obligations receive review.

The refreshed audit is technical evidence, not legal advice or release approval. PR #7 remains Draft/open/unmerged. No merge, production deployment, or main-branch change was performed by this audit refresh.


## Debian source-package notice correlation. 14.12.2026

The audit now reads `/var/lib/dpkg/status` and extracts the installed binary package's `Source` field. The package notice map distinguishes:

- `DIRECT_PACKAGE_PATH_MATCH`: the package's own dpkg file list includes the extracted notice path.
- `SHARED_SOURCE_PACKAGE_CANDIDATE`: another installed binary package from the same Debian source package owns the notice path.
- `NO_DIRECT_MATCH`: neither relationship was found by this metadata pass.

This is a candidate evidence link only. It does not prove that a shared notice covers every binary or bundled file.

### Verified GCC runtime mapping

On the fresh API and Worker artifacts, both `libgcc-s1` and `libstdc++6` report source package `gcc-12` in dpkg status metadata. The installed `gcc-12-base` package also reports source package `gcc-12` and directly owns `usr/share/doc/gcc-12-base/copyright`.

The map therefore records the GCC copyright file as a `SHARED_SOURCE_PACKAGE_CANDIDATE` for `libgcc-s1` and `libstdc++6`. This resolves the missing source-package relationship, but not the file-level licensing analysis: GCC runtime components have distinct GPL, LGPL and GCC Runtime Library Exception terms. The exact shared-library file set still needs comparison against the corresponding stanzas in the GCC copyright notice.

### Latest artifacts with source-package mapping

Container Build run `49312553220`, commit `28d837a05a81a77e0f73445f3f32b4cce98bf633ff24bccc180592a3214d2df6`:

- API artifact `16765081579`, SHA-256 `0dff806081ba7939f8a12f7c8d2384fe32a4d0a5ab9523c21ec5ae90226f13bf`.
- Worker artifact `16765261458`, SHA-256 `b2cd56b56a24632852e81530ada32ac1982b9201281ddf5037f4d1f21ad0074a`.
- Dashboard artifact `16765211247`, SHA-256 `e1edd5369c858412505ec09763967fe0ac89f84bf091ce4e3d557d5bfa0e15d6`.

Installed-file inventory coverage remains complete:

| Image | Runtime packages | Packages represented | Installed paths |
|---|---:|---:|---:|
| API | 106 | 106 | 3,204 |
| Worker | 91 | 91 | 3,153 |
| Dashboard | 68 | 68 | 1,362 |

Direct and shared-source notice correlation:

| Image | Direct package matches | Shared-source candidates | No direct/shared candidate |
|---|---:|---:|---:|
| API | 104 | 2 | 0 |
| Worker | 89 | 2 | 0 |
| Dashboard | 5 | 0 | 63 |

The direct counts are distinct package counts, not CSV row counts. A package can own more than one matching notice path.

Dashboard's five direct matches are the five Nginx package-specific COPYRIGHT files. The remaining 63 packages still have no direct or shared-source notice candidate in this pass. APK source-origin metadata and exact Alpine v3.21 source package copyright mapping remain outstanding, especially for `tzdata`, `aom-libs`, `libmd`, and `xz-libs`.

### Scanner counts remain unchanged

| Image | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 |

No SPDX expression was rewritten. No license compatibility or distribution clearance is implied.

### CI status for source-package mapping commit

On exact commit `28d837a05a81a77e0f73445f3f32b4cce98bf633ff24bccc180592a3214d2df6`:
- Container audit parser unit tests: success.
- Staging Compose validation: success.
- API, Worker and Dashboard image builds plus SBOM/audit generation: success.
- Rust CI: success.
- Paper Plugin CI: success.
- Dashboard CI: success.
- Full staging stack verification and dependency-lock workflow were still running when this entry was written.

The PR remains Draft/open/unmerged. Do not treat candidate source mappings as legal approval. All three images remain uncleared for proprietary commercial distribution pending file-level and legal review.


## Latest exact-head audit and CI refresh. 14 Dec 2026

Verified fresh runtime audit bundles from Container Build run `49313457955` on exact PR #7 head `7ed599de7efd3338696817c9770db884c2c625cec926a412925d3ad44f01b649`:

- API artifact `16766135629`, SHA-256 `2a74f3e75faf3cd0e91a46d70b41cc69d72b453624b56affb056762096f32e3e`.
- Worker artifact `16765421753`, SHA-256 `84922b44e909b4ad985e60805c2eec59a46fc9b7b0b85e2c3fd9d7b50024795d`.
- Dashboard artifact `16765841782`, SHA-256 `0650cfb4db99daae3e05845df041ec4d8e5e9af90373f863f8e20106b2229378`.

All three ZIP bundles were downloaded and inspected. The scanner findings match the prior refreshed set:

| Image | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 |

Installed-file inventory remains complete: API 106/106 packages and 3,204 paths; Worker 91/91 and 3,153 paths; Dashboard 68/68 and 1,362 paths.

### Notice-path correlation and Alpine source origins

Distinct-package notice mapping remains:

| Image | Direct package-path matches | Shared-source candidates | No direct/shared candidate |
|---|---:|---:|---:|
| API | 104 | 2 | 0 |
| Worker | 89 | 2 | 0 |
| Dashboard | 5 | 0 | 63 |

For Debian API and Worker, the two shared-source candidates are still `libgcc-s1` and `libstdc++6`, both mapped to source package `gcc-12` and candidate notice `usr/share/doc/gcc-12-base/copyright`. File-level GCC stanza coverage is still open.

The Dashboard `package-notice-map.csv` now records an APK source-origin value for all 68 runtime packages. Examples include `libssl3` and `libcrypto3` → `openssl`; `libuuid` → `util-linux`; `libncursesw` and `ncurses-terminfo-base` → `ncurses`; `busybox-binsh` and `ssl_client` → `busybox`; `gettext-envsubst` and `libintl` → `gettext`. This completes origin metadata extraction, but it does not create a notice mapping where the matching source-package copyright file is absent from the extracted final-image legal-text set. The same 63 Dashboard packages remain without direct/shared-source notice candidates. They are not thereby proven to lack notices or license coverage.

No SBOM expression was rewritten and no package was reclassified. The new source-origin values are evidence links only. Exact source-version/file mapping and license-stanza review remain required.

### Exact-head CI

All five workflows succeeded on `7ed599de7efd3338696817c9770db884c2c625cec926a412925d3ad44f01b649`:

- Container Build `49313457955`: success, including parser tests, Compose validation, API/Worker/Dashboard image builds and audit bundles, and full disposable staging-stack smoke verification.
- Dashboard CI `49313457911`: success.
- Dependency-lock verification `49313457906`: success.
- Paper Plugin CI `49313457904`: success.
- Rust CI `49313458064`: success.

**Release status remains unchanged:** all three runtime images are uncleared for proprietary commercial distribution pending exact source-to-binary/file-level review and legal compatibility checks. This document is a technical evidence record, not legal advice or release approval. PR #7 remains Draft/open/unmerged.


## Alpine source recipe cross-check for unresolved Dashboard packages. 14 Dec 2026

The APK source-origin records were cross-checked against exact Alpine aports commits for four important runtime packages. These links point to the source recipe commit, not to a legal opinion:

| Runtime package and version | Source package | Exact aports recipe commit | Declared source-package license |
|---|---|---|---|
| `aom-libs 3.11.0-r0` | `aom` | [566a03ff](https://github.com/alpinelinux/aports/blob/566a03ffbe0922833d0cc76ee4f93a44df5dfb93/main/aom/APKBUILD) | `BSD-2-Clause AND custom` |
| `libmd 1.1.0-r0` | `libmd` | [73e71606](https://github.com/alpinelinux/aports/blob/73e716067b9edc32c4cc7818cb7d206e57fdde15/main/libmd/APKBUILD) | `BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain` |
| `tzdata 2025b-r0` | `tzdata` | [c4a545b4](https://github.com/alpinelinux/aports/blob/c4a545b4457088daf2edfe933fecbaa8eeb774a4/main/tzdata/APKBUILD) | `Public-Domain` |
| `xz-libs 5.6.3-r1` | `xz` | [0e019d97](https://github.com/alpinelinux/aports/blob/0e019d9722d6d8e51ef4658074b2bc736f60b4dc/main/xz/APKBUILD) | `GPL-2.0-or-later AND 0BSD AND Public-Domain AND LGPL-2.1-or-later` |

### Source recipe versus installed runtime files

- **AOM:** the exact 3.11.0-r0 recipe copies `README.md`, `LICENSE`, and `PATENTS` into `/usr/share/doc/aom` during package staging. The final runtime inventory for `aom-libs` contains only `usr/lib/libaom.so.3` and `usr/lib/libaom.so.3.11.0`. The `custom` term and the license/patent scope for the shipped library remain open.
- **libmd:** the exact 1.1.0-r0 recipe declares the combined license expression above and stages `COPYING` at `/usr/share/licenses/libmd`. The final runtime inventory for `libmd` contains only `usr/lib/libmd.so.0` and `usr/lib/libmd.so.0.1.0`. Reconcile why the source recipe's COPYING path is absent from the installed runtime file list, and map each license term to the shipped library before drawing a package-level conclusion.
- **tzdata:** the exact 2025b-r0 recipe declares `Public-Domain`. Its package function installs zoneinfo files and `leap-seconds.list`, without staging a separate copyright file. The final runtime file list contains timezone data, not an extracted legal-text file. The source metadata supports the declared term; it does not supply a notice text or independently settle provenance of every data component.
- **XZ:** the exact 5.6.3-r1 recipe declares the mixed source-package expression above and creates an `xz-libs` subpackage. The final runtime inventory contains only `usr/lib/liblzma.so.5` and `usr/lib/liblzma.so.5.6.3` for `xz-libs`. Do not apply the source-wide conjunction to the shared library as a single file-level license; identify the exact liblzma files and corresponding upstream license sections.

These source recipes provide exact versioned metadata evidence for the source-package relationship and declared expression. They do not prove that every term applies to every installed binary, and they do not replace source-to-file mapping. Original SPDX expressions and SBOM data remain unchanged.

### Nginx notice-file content

The five direct package-owned Nginx `COPYRIGHT` files were inspected. All contain the two-condition redistribution grant and disclaimer associated with a BSD-2-Clause-style notice. Four files (`nginx`, `nginx-module-geoip`, `nginx-module-image-filter`, `nginx-module-xslt`) have SHA-256 `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a`. The njs notice has distinct copyright-holder text and SHA-256 `bf0746e75035cc2b9c3346feb08fd7aa414c088719c00e76734c6d7fe9c0647d`, while retaining the same two-condition grant. Record BSD-2-Clause as a candidate for code covered by these notices only. The broader package expressions still contain unresolved LicenseRef terms; the notice match is not a whole-package clearance.

### APK source-origin groups

The Dashboard inventory contains 68 binary packages across 58 distinct APK source origins. Nine source origins have multiple installed binary packages:

- `alpine-baselayout`: `alpine-baselayout`, `alpine-baselayout-data`.
- `busybox`: `busybox`, `busybox-binsh`, `ssl_client`.
- `ca-certificates`: `ca-certificates`, `ca-certificates-bundle`.
- `curl`: `curl`, `libcurl`.
- `gettext`: `gettext-envsubst`, `libintl`.
- `libwebp`: `libsharpyuv`, `libwebp`.
- `musl`: `musl`, `musl-utils`.
- `ncurses`: `libncursesw`, `ncurses-terminfo-base`.
- `openssl`: `libcrypto3`, `libssl3`.

The current final-image legal-text set contains no additional source-owned notice path for these groups. Source origin is therefore retained as evidence metadata, not converted automatically into a shared notice candidate. All 63 Dashboard packages without a direct/shared notice mapping remain open for source archive, file-level license and required-notice review.


## Exact Alpine source recipe commit inventory. 14 Dec 2026

The container audit now reads both source-origin and repository-commit metadata from the APK installed database and emits `package-source-map.csv`. The table preserves the binary package name and version, source origin, full 40-character aports commit, and direct commit URL. A commit is recorded only when the value is a valid full Git hash; missing or malformed values remain blank. This is source-revision evidence, not a license conclusion.

### Fresh Dashboard source-revision results

Container Build run `49369799984`, commit `60ebcb12ef3eb6c59391b041dd9a936fbfe15b39bfa37913901c53b3b7547821`:

- Dashboard artifact `16798633073`, ZIP SHA-256 `6ffcb4acc09f676fd1f5f72cc38b53d411099867b9703e867d3ec3736d6c74d9`.
- `package-source-map.csv` SHA-256 `6df8e9ffdc4c8df6c01cc7ac4f5f7d82952d18c6a5757654feddf158fb3fceb1`.
- 68 binary package rows, 58 source origins, 63 rows with exact aports commits, and 47 distinct commit IDs.
- Five packages have no valid `c:` commit value in the installed APK database: `nginx 1.27.5-r1`, `nginx-module-geoip 1.27.5-r1`, `nginx-module-image-filter 1.27.5-r1`, `nginx-module-njs 1.27.5.0.8.10-r1`, and `nginx-module-xslt 1.27.5-r1`. No commit was guessed from a version-only lookup.
- The five Nginx packages still have package-owned COPYRIGHT paths in the final image. The absence of a source commit is separate from that notice-path evidence.

The API artifact `16799326069` (SHA-256 `dfb5b758e9cff81702fee3e2cfcdf4d22392bdc93de281eb8a2ccd72df6fe562`) and Worker artifact `16796949816` (SHA-256 `a881316f28e9776a448dbc76770db3b079ad83b8b5412e32d8de2241055361a2`) each contain only the CSV header because those runtime images use Debian packages, not APK packages.

### Exact-version source recipe cross-check

The full commit links are in `package-source-map.csv`. Twelve important source origins were opened at the exact commit recorded by the installed APK metadata. The version and revision below match the image inventory and the exact APKBUILD at that commit:

| Runtime package/version | Source package | Exact source commit | APKBUILD license metadata |
|---|---|---|---|
| `busybox 1.37.0-r12` | `busybox` | [9c496089](https://github.com/alpinelinux/aports/blob/9c49608930ef6a9936750e9e39edec56b3db9cd5/main/busybox/APKBUILD) | `GPL-2.0-only` |
| `curl 8.12.1-r1` / `libcurl` | `curl` | [f7044762](https://github.com/alpinelinux/aports/blob/f7044762c3757181b5b0f7689cbf305a07215887/main/curl/APKBUILD) | `curl` custom identifier. Keep unresolved; do not translate automatically. |
| `openssl 3.3.3-r0` / `libssl3` / `libcrypto3` | `openssl` | [ddbf4a43](https://github.com/alpinelinux/aports/blob/ddbf4a43b534e1e2da4ccb72bdc4ffcd9b85ce03/main/openssl/APKBUILD) | `Apache-2.0` |
| `gettext 0.22.5-r0` | `gettext` | [c49ded5d](https://github.com/alpinelinux/aports/blob/c49ded5d54b708768165f7a99589464cd5c5eeee/main/gettext/APKBUILD) | Source: `GPL-3.0-or-later AND LGPL-2.1-or-later AND MIT`; the recipe separately marks libintl as `LGPL-2.1-or-later`. |
| `musl 1.2.5-r9` | `musl` | [efd4d5df](https://github.com/alpinelinux/aports/blob/efd4d5df7be0ea48d98512671f676fc5ceb14899/main/musl/APKBUILD) | musl: `MIT`; musl-utils has a distinct `MIT AND BSD-2-Clause AND GPL-2.0-or-later` expression. |
| `ncurses 6.5_p20241006-r3` | `ncurses` | [2cf24c79](https://github.com/alpinelinux/aports/blob/2cf24c798675a7f7deb2603c350d4adc7b59c8bb/main/ncurses/APKBUILD) | `X11` |
| `ca-certificates 20241121-r1` | `ca-certificates` | [707ff77a](https://github.com/alpinelinux/aports/blob/707ff77afebd8ef5bd60f3a5dd1b08f8c480f531/main/ca-certificates/APKBUILD) | `MPL-2.0 AND MIT` |
| `libwebp 1.4.0-r0` | `libwebp` | [9e9632ef](https://github.com/alpinelinux/aports/blob/9e9632efda29b66bba6f82b0010a94660831760e/main/libwebp/APKBUILD) | `BSD-3-Clause` |
| `libuuid 2.40.4-r1` | `util-linux` | [67123673](https://github.com/alpinelinux/aports/blob/67123673d9594a0de26838c585ce77ac2e75e7de/main/util-linux/APKBUILD) | The `_mv_lib()` recipe has an explicit `libuuid)` override to `BSD-3-Clause` and moves `usr/lib/libuuid.so.*`. This matches the installed SBOM expression. |
| `zstd-libs 1.5.6-r2` | `zstd` | [5c2ddf18](https://github.com/alpinelinux/aports/blob/5c2ddf18f193dafdd25ae7391d96c7e30766eecd/main/zstd/APKBUILD) | `BSD-3-Clause OR GPL-2.0-or-later` |
| `freetype 2.13.3-r0` | `freetype` | [9404f860](https://github.com/alpinelinux/aports/blob/9404f86086f8e5c970b156336e71c56828a1e587/main/freetype/APKBUILD) | `FTL OR GPL-2.0-or-later` |
| `libgcrypt 1.10.3-r1` | `libgcrypt` | [40176cc1](https://github.com/alpinelinux/aports/blob/40176cc16c5dfa243d502fa9e1f7b9e68ebcad0b/main/libgcrypt/APKBUILD) | `LGPL-2.1-or-later AND GPL-2.0-or-later` |

These are exact source recipe declarations for the installed source revisions. They do not establish that every term applies to each binary package or every file in a subpackage. The `curl` identifier remains non-standard. The util-linux source recipe has per-file license assignments, so the `libuuid` section needs dedicated file-level mapping. Preserve the scanner's original SBOM expressions until that mapping is complete.

### Refreshed license and notice counts

| Image | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct notice paths | Shared-source candidates | No direct/shared notice candidate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 | 104 | 2 | 0 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 | 89 | 2 | 0 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 5 | 5 | 0 | 63 |

No SBOM expressions were rewritten. The 63 Dashboard packages without a direct or shared-source notice candidate remain open for review. Source commits reduce uncertainty about the exact recipe snapshot but do not provide automatic notice coverage or legal clearance.

### CI state for this code commit

On exact commit `60ebcb12ef3eb6c59391b041dd9a936fbfe15b39bfa37913901c53b3b7547821`:

- Container audit parser tests: 17 passed.
- Rust CI `49369799949`: success.
- Paper Plugin CI `49369800255`: success.
- Dependency-lock verification `49369799929`: success.
- Container Build `49369799984`: Compose validation, parser tests, and all three runtime image builds succeeded; the full staging stack verification was still running when this entry was recorded.

PR #7 remains Draft/open/unmerged. All three images remain uncleared for proprietary commercial distribution pending file-level source mapping, notice review, and legal compatibility assessment. This is a technical evidence record, not legal advice or release approval.


## Alpine -doc notice harvest and refreshed exact-head audit. 14 Dec 2026

The Dashboard image now collects license and notice texts from Alpine's exact-version documentation subpackages without including those documentation packages or manuals in the final runtime image.

### Collection implementation

- The new `alpine-legal` build stage uses the same pinned `nginx:1.27-alpine` image digest as the final Dashboard runtime.
- It installs Alpine's `docs` meta package as a baseline, then `scripts/install_apk_doc_packages.sh` reads runtime APK source origins and installs additional `<source>-doc` packages only when the repository index contains the exact same source version. This avoids mixing documentation from a different release.
- `scripts/install_apk_doc_packages.sh` discovers exact-version documentation packages for source origins present in the runtime image. `scripts/collect_apk_doc_notices.sh` reads the APK installed database, selects legal-named files from installed `-doc` packages, and records each source origin, documentation package, version, original path, bundled path and SHA-256.
- The build copies only the combined notice text and its TSV source map to the final image. The doc packages, man pages and unrelated manuals remain in the intermediate stage.
- The notice bundle is available at `/usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt` and through the Dashboard static path `/ALPINE-THIRD-PARTY-NOTICES.txt`. The mapping manifest is at `/usr/share/doc/ORVEX/apk-doc-notice-map.tsv`.
- The audit parser consumes the manifest and maps a runtime binary package to the notice bundle through its APK source origin. The original SBOM license expressions are unchanged. The new test suite checks exact source/doc version matching and rejects manifest records that do not correspond to the selected package versions.

### Exact-head Dashboard results

Container Build run `49389170459` on commit `4b9b16a4585efe817f0bb4f19ec039d705b4d286dd33e50e9353519360b8a688`, artifact `16807222715`:

- 68 runtime APK package records.
- 6 legal-text entries extracted from the final image: 5 original Nginx package-owned COPYRIGHT files plus the Alpine notice bundle.
- 5 direct package-path matches.
- 8 shared-source notice candidates across 7 Alpine source origins: `aom`, `gd`, `libjpeg-turbo`, `libmd`, `libwebp`, `libx11` and `libxau`. The `libjpeg-turbo` license text is present at two original documentation paths with the same SHA-256; the source map preserves both records.
- 55 packages have no direct/shared notice candidate and remain open for further review.
- 9 unresolved `LicenseRef` terms, 6 packages without a usable license expression and 41 packages flagged for manual license review.
- 63 of 68 binary package rows have exact source-recipe commit IDs, covering 47 distinct commits. Five Nginx packages still have no valid commit field in the installed APK database. No commit was inferred from a version number.

The refreshed Alpine notice bundle is 80,734 bytes, SHA-256 `af5804e6e91a0f9d7b5d3800f8f5e5c369f91c9a116ba42b289affb09a8e19e1`. Its manifest records 9 legal-text source entries from 7 origins. The final image still contains 6 extracted legal-text files: the combined Alpine bundle plus 5 original Nginx COPYRIGHT files. The package notice map has 68 rows: 5 direct, 8 shared-source candidates and 55 unmatched. No SBOM expressions were rewritten.

### API and Worker results from the same exact-head run

| Image | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Legal texts | Direct matches | Shared candidates | Unmatched |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 105 | 104 | 2 | 0 |
| Worker | 91 | 14 | 68 | 15 | 89 | 90 | 89 | 2 | 0 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 6 | 5 | 6 | 57 |

API artifact `16808271316`, Worker artifact `16808636194`, and Dashboard artifact `16807222715` were generated by the same Container Build run. Debian source-package notice mappings remain covered by direct paths and two existing shared-source candidates per image. The APK source-map CSV is header-only for API and Worker because those images use Debian packages.

### Exact-head CI and staging

All five workflows passed on exact commit `4b9b16a4585efe817f0bb4f19ec039d705b4d286dd33e50e9353519360b8a688`:

- Container Build `49389170459`: success. Parser tests, API image, Worker image, Dashboard image, Compose validation and staging smoke test all passed.
- Rust CI `49389170451`: success.
- Paper Plugin CI `49389170581`: success.
- Dependency-lock verification `49389170417`: success.
- Dashboard CI `49389170593`: success.

The staging smoke test also passed registration, email verification, duplicate-registration rejection, login, authenticated identity and permission checks, server creation, single-use pairing, a real Paper 1.21.4 plugin handshake, heartbeat/status and TPS/MSPT persistence, log ingestion and `logs.read`, command queue/execution/result capture, command redelivery with exactly-once plugin journal behavior, and credential revocation. The disposable staging stack and database volume were removed by the workflow cleanup.

PR #7 remains Draft/open/unmerged, based on `main`. No merge, main-branch update or production deployment was performed. These results improve technical notice coverage but do not constitute legal clearance. The 55 unmatched Dashboard packages, unresolved license expressions and all flagged package terms remain under review. Independent legal compatibility assessment is still required before proprietary commercial distribution.


### Exact-version source-origin documentation collection. 15 Dec 2026

The initial notice harvest only included `-doc` packages selected by Alpine's `docs` meta package. This missed legal texts available from documentation subpackages that were not selected automatically.

- Added `scripts/install_apk_doc_packages.sh`. It reads installed runtime source origins and exact versions from `/lib/apk/db/installed`, checks the Alpine repository index, and installs only matching `<source>-doc=<same-version>` packages in the intermediate audit stage.
- The script verifies that each requested documentation package is present in the installed APK database at the exact version. It does not copy those packages into the final Nginx runtime image.
- Dashboard's pinned Alpine 3.21.3 build verified 29 exact-version `-doc` packages and installed 7 additional documentation packages: `aom-doc 3.11.0-r0`, `bzip2-doc 1.0.8-r6`, `gd-doc 2.3.3-r9`, `gettext-doc 0.22.5-r0`, `ncurses-doc 6.5_p20241006-r3`, `pax-utils-doc 1.3.8-r1`, and `util-linux-doc 2.40.4-r1`.
- The legal-text collector found 9 source entries across 7 origins. The two newly covered origins were `aom` and `gd`; their packages `aom-libs` and `libgd` now have shared-source notice candidates. The candidate status is intentionally not described as legal clearance.
- Dashboard results on the image artifact for this code head: 68 runtime packages, 5 direct matches, 8 shared-source candidates and 55 packages without a direct/shared notice candidate. Existing SPDX license expressions remain untouched. Six legal-text files are present in the final runtime image, including the combined Alpine notice bundle.
- Added installer tests for exact source-version selection and missing APK database behavior. Container audit parser and workflow validation passed; parser suite reported 22 tests.

### CI verification for exact code head

Code head `274554a007c29335eeab4c57426b34c7461110a6503d84b44e9bf09ef00e2845` passed all five PR workflows:

- Container Build `49400479367`: success. Parser tests, all three image builds, Compose validation and staging smoke test completed successfully.
- Rust CI `49400479284`: success.
- Paper Plugin CI `49400479350`: success.
- Dependency-lock verification `49400479615`: success.
- Dashboard CI `49400480256`: success.

The staging stack was disposable and cleaned up by the workflow. This confirms the implementation builds and passes the configured tests; it does not establish complete license coverage or commercial distribution clearance. The 55 remaining packages and all unresolved/manual-review license findings stay open.


## Notice-kind audit and exact recipe follow-up. 15 Dec 2026

The notice map now separates filename-derived evidence classes. The CSV has a `notice_kind` column with `LICENSE_TEXT`, `PATENT_NOTICE`, `COPYRIGHT_NOTICE`, and `NONE`. This is an initial classification from the original filename, not a legal conclusion about the text, a specific binary file, or the package as a whole. A file named `COPYRIGHT` can contain an operative license grant; its contents still need separate inspection.

### Exact Dashboard result

On code head `02bfa852270ae3ad32bbe8402ceccd0af8ae24688ec614aaa56c02b1226538f4`, Container Build run `49411422969`, Dashboard artifact `16818675992`:

- 68 runtime APK package records.
- 5 direct package-owned `COPYRIGHT` paths for the Nginx packages.
- 8 distinct shared-source candidate packages: 6 have `LICENSE`/`COPYING`-named files, and 3 have `PATENTS` files. `aom-libs` appears in both groups.
- 2 packages have patent-only candidates: `libsharpyuv` and `libwebp`. A patent notice does not count as a license-text candidate.
- 55 packages have no direct or shared-source candidate.
- 9 legal-text records from 7 source origins were harvested into the Alpine notice bundle. Seven records are `LICENSE`/`COPYING`-named source paths, including two paths for the same libjpeg-turbo file with identical SHA-256. Two records are `PATENTS` files.
- The final runtime image contains 6 legal-text files: one combined Alpine bundle and five Nginx `COPYRIGHT` files.
- The Alpine bundle is 80,734 bytes with SHA-256 `af5804e6e91a0f9d7b5d3800f8f5e5c369f91c9a116ba42b289affb09a8e19e1`.
- SBOM metadata remains unchanged: 9 unresolved `LicenseRef` terms, 6 packages without a usable license expression, and 41 manual-review flags.

### Exact source-recipe and file-level findings

| Runtime package | Exact source recipe | Verified packaging / notice evidence | Remaining limitation |
|---|---|---|---|
| `aom-libs 3.11.0-r0` | [aom/APKBUILD at 566a03ff](https://github.com/alpinelinux/aports/blob/566a03ffbe0922833d0cc76ee4f93a44df5dfb93/main/aom/APKBUILD) | Recipe stages `README.md`, `LICENSE`, and `PATENTS`. The harvested `LICENSE` is a two-condition BSD-style grant; `PATENTS` is kept as a separate patent notice. | Source metadata is `BSD-2-Clause AND custom`. The `custom` term and its relation to shipped library files remain open. |
| `libgd 2.3.3-r9` | [gd/APKBUILD at 21d29cab](https://github.com/alpinelinux/aports/blob/21d29cabd99e7ff6534d2e99601cbd77abf30f8a/main/gd/APKBUILD) | The package recipe explicitly installs `COPYING` at `/usr/share/licenses/gd/COPYING`; the exact-version `gd-doc` package supplied it to the Alpine bundle. | The source identifier `GD` remains custom. The text contains credits and terms for many portions; map those portions to shipped library code before normalizing the identifier. |
| `libjpeg-turbo 3.0.4-r0` | [libjpeg-turbo/APKBUILD at 30b4b4d4](https://github.com/alpinelinux/aports/blob/30b4b4d47dba66db916d78a58ea7a4639447a04f/main/libjpeg-turbo/APKBUILD) | Recipe creates `/usr/share/licenses/libjpeg-turbo/LICENSE.md` as a symlink to the documentation copy. The harvested text states that the IJG license applies to the libjpeg API and a modified three-clause BSD license applies to the TurboJPEG API; it also explains the zlib-license treatment of inherited SIMD code. | The SBOM expression remains `BSD-3-Clause AND IJG AND Zlib`. Keep the API/source-file scope mapping explicit rather than replacing it with one broad identifier. |
| `libmd 1.1.0-r0` | [libmd/APKBUILD at 73e71606](https://github.com/alpinelinux/aports/blob/73e716067b9edc32c4cc7818cb7d206e57fdde15/main/libmd/APKBUILD) | Recipe installs `COPYING` under `/usr/share/licenses/libmd`; the matching exact-version document is in the bundle. | APKBUILD declares `BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain`. The shared-library file-to-license mapping for all terms remains open. |
| `libwebp 1.4.0-r0` / `libsharpyuv 1.4.0-r0` | [libwebp/APKBUILD at 9e9632ef](https://github.com/alpinelinux/aports/blob/9e9632efda29b66bba6f82b0010a94660831760e/main/libwebp/APKBUILD) | Recipe installs `PATENTS` and `README.md` in documentation. The legal collector found the patent grant and maps it to both installed library packages by source origin. | Recipe declares `BSD-3-Clause`, but the collected documentation exposes only a patent notice, not a license/copying text. Preserve BSD-3-Clause metadata and keep the missing license-text coverage open. |
| `libx11 1.8.10-r0` | [libx11/APKBUILD at 35f49f7d](https://github.com/alpinelinux/aports/blob/35f49f7d1dd8609d25302034acf39e5a0fd68391/main/libx11/APKBUILD) | Exact-version `libx11-doc` supplied `COPYING`; its text describes the X.Org standard copyright form and grant. | The document itself says individual source files/directories can carry other licenses. File-level review remains necessary. |
| `libxau 1.0.11-r4` | [libxau/APKBUILD at 614e9166](https://github.com/alpinelinux/aports/blob/614e9166706cec427fc3d907b8d981390a42e088/main/libxau/APKBUILD) | Exact-version `libxau-doc` supplied `COPYING`; it contains a broad permission grant and disclaimer consistent with the recipe's `MIT` declaration. | Keep the notice mapped to the source origin; verify its applicability to the shipped package before release. |
| `libuuid 2.40.4-r1` | [util-linux/APKBUILD at 67123673](https://github.com/alpinelinux/aports/blob/67123673d9594a0de26838c585ce77ac2e75e7de/main/util-linux/APKBUILD) | `_mv_lib()` explicitly sets `license="BSD-3-Clause"` in the `libuuid)` branch and moves `usr/lib/libuuid.so.*`. The installed inventory contains `libuuid.so.1` and `libuuid.so.1.3.0`; the SBOM's `BSD-3-Clause` expression matches this subpackage override. | No direct or shared notice file was found for this package in the final image. The exact source recipe fixes the license-expression ambiguity, not notice delivery. |
| `libpng 1.6.47-r0` | [libpng/APKBUILD at b7f398fb](https://github.com/alpinelinux/aports/blob/b7f398fb35c0533ad2b0d3b693c09dcb08eb5974/main/libpng/APKBUILD) | Exact recipe declares `license="Libpng"` and includes a `libpng-doc` subpackage. The installed runtime package contains `libpng16.so.16` and `libpng16.so.16.47.0`. | No matching exact-version `libpng-doc` package/legal text was available in the audited repository index. Keep the `Libpng` identifier unresolved and the notice candidate open. |
| `tiff 4.7.0-r0` | [tiff/APKBUILD at cb62264d](https://github.com/alpinelinux/aports/blob/cb62264d3973d8a6ffb6b9b97ddf44705183bd54/main/tiff/APKBUILD) | Exact recipe declares `license="libtiff"` and lists a `tiff-doc` subpackage. The installed runtime package contains `libtiff.so.6` and `libtiff.so.6.1.0`. | No matching exact-version `tiff-doc` package/legal text was available in the audited repository index. Keep the `libtiff` identifier unresolved and the notice candidate open. |

The Nginx package-owned `COPYRIGHT` documents are classified as `COPYRIGHT_NOTICE` by filename. Their contents were inspected separately: the five files contain a two-condition redistribution grant and disclaimer associated with a BSD-2-Clause-style notice. Four files share SHA-256 `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a`; njs has SHA-256 `bf0746e75035cc2b9c3346feb08fd7aa414c088719c00e76734c6d7fe9c0647d`. This evidence applies to the covered code, not automatically to every module dependency or the entire Nginx source package. Five Nginx packages still lack a valid exact `c:` source commit in the installed APK database; no source revision was guessed.

### CI verification for exact code head

Current code head: `02bfa852270ae3ad32bbe8402ceccd0af8ae24688ec614aaa56c02b1226538f4`.

- Container Build `49411422969`, attempt 2: success. All three images, Compose validation and 24 parser tests passed. The staging job passed after retrying a transient Maven Central HTTP 429 in the Paper plugin build; Paper build, Paper 1.21.4 download, staging startup, API readiness, database migrations, identity/server lifecycle smoke tests and cleanup all passed.
- Rust CI `49411422918`: success.
- Paper Plugin CI `49411423004`: success.
- Dependency-lock verification `49411423078`: success.
- Dashboard CI `49411422986`: success.

The disposable staging stack and its database volume were removed by workflow cleanup. This confirms the configured technical checks; it does not establish complete license coverage, legal compatibility, or commercial distribution clearance. Fifty-five Dashboard packages remain without a direct/shared-source notice candidate. All unresolved identifiers and manual-review findings remain open.

## Brotli source-license evidence. 15 Dec 2026

Reviewed the Dashboard runtime package `brotli-libs 1.1.0-r2`, which still has no direct or shared-source notice mapping in the image audit.

- The exact Alpine v3.21 source recipe is commit [`bdeb5ac39445d803f7d97bb9b3cf9171d9a35f52`](https://github.com/alpinelinux/aports/commit/bdeb5ac39445d803f7d97bb9b3cf9171d9a35f52). Its `APKBUILD` declares `license="MIT"`, pins upstream source tag `v1.1.0`, and records SHA-512 `6eb280d10d8e1b43d22d00fa535435923c22ce8448709419d676ff47d4a644102ea04f488fc65a179c6c09fee12380992e9335bad8dfebd5d1f20908d10849d9` for `brotli-1.1.0.tar.gz`.
- The exact upstream tag contains a `LICENSE` file with the MIT permission grant, copyright notice and warranty disclaimer: [Brotli v1.1.0 LICENSE](https://github.com/google/brotli/blob/v1.1.0/LICENSE).
- The Alpine recipe declares a `brotli-doc` subpackage, but its `package()` function explicitly installs compiled outputs and man pages; it does not explicitly install the upstream `LICENSE` file. The existing runtime notice collector therefore has no package-owned notice path to map.
- This is strong source-origin evidence for the MIT declaration, but it is not yet a delivered runtime notice. Keep `brotli-libs` in `NO_DIRECT_MATCH` until the audit build deliberately includes the verified license text in the final Dashboard notice bundle and the generated package-notice map records the source-origin mapping. Do not mark it legally cleared solely from this source review.

No SPDX expression was changed. No package mapping or runtime image contents were changed in this documentation-only update.


## Exact-head container audit refresh — 17 Dec 2026

The latest Container Build run for PR #7 head `fc30efc13c62323a63dfc330c0dc88ea7e3c158e05b011eca100ebdd5201b6ed` completed successfully (run `49999968591`). The three audit bundles were downloaded and inspected directly:

| Image | Artifact ID | Artifact SHA-256 | Runtime packages | NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Direct notice matches | Shared-source candidates | No direct/shared candidate |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17090917639` | `a3d3617c5e148b2087d6882cf779f4e47fa2705f6738241a2951677b1463c7f6` | 106 | 19 | 79 | 21 | 103 | 104 | 2 | 0 |
| Worker / Debian 12 | `17091805064` | `c7f1d79ea2d05ea21b47f4174377b489c2c7ed23ec1f5840c820e356179e290b` | 91 | 14 | 68 | 15 | 89 | 89 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | `17090073234` | `c8b2646f4cf73858e31c58aad77cb3f4601c141c8e924c1c84a39d3904b842c2` | 68 | 0 | 9 | 6 | 41 | 5 | 9 | 54 |

Artifact IDs and digests are from the GitHub Actions artifact metadata. The audit summaries and CSV inventories are inside the corresponding ZIP files. The counts are inventory results, not legal compatibility conclusions.

### Debian GCC runtime package findings

The current API and Worker `package-notice-map.csv` files now explicitly map both `libgcc-s1` and `libstdc++6` to the same GCC source package notice:

- `gcc-12-base` has a direct package-owned notice at `usr/share/doc/gcc-12-base/copyright`.
- `libgcc-s1` maps to that notice as `SHARED_SOURCE_PACKAGE_CANDIDATE`.
- `libstdc++6` maps to that notice as `SHARED_SOURCE_PACKAGE_CANDIDATE`.
- Both runtime packages are version `12.2.0-14+deb12u1`, and the package metadata identifies source origin `gcc-12`.
- The GCC copyright file identifies the `libgcc` runtime library and `libstdc++-v3` among the runtime libraries covered by GPL-3.0-or-later with GCC Runtime Library Exception 3.1. The exception text expressly permits covered runtime-library portions to be combined with non-GPL, including proprietary, programs under its stated conditions.

Important scope limitation: the exception applies only to files bearing the relevant license notice. The package file inventory also lists auxiliary files such as libstdc++ pretty-printer scripts; do not automatically apply the runtime-library exception to every file in the binary package. The `libgcc-s1` package file list in this artifact records only the `lib` directory and its documentation directory, not a concrete shared-library path. Resolve the installed image's actual file/symlink inventory before recording a final file-level mapping. Keep both package mappings as candidates and retain their original SPDX `NOASSERTION` / `LicenseRef` scanner output.

### Alpine Dashboard delta and remaining work

Compared with the previous audit, the current Dashboard artifact includes the verified upstream Brotli v1.1.0 MIT license text at `usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE` (SHA-256 `3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94`). The package notice map now records `brotli-libs` as `VERIFIED_SOURCE_NOTICE_CANDIDATE`, with source origin `brotli`. This is an improvement in delivered notice evidence, not a legal clearance statement.

The latest Dashboard audit has 54 packages without a direct/shared-source notice candidate, down from the previous 55. It reports 9 unresolved `LicenseRef` terms, 6 packages without a usable expression, and 41 manual-review flags. Five Nginx packages and `tzdata` still lack usable license expressions. `libpng` and `tiff` still have no direct/shared notice mapping. Several source-origin mappings are candidates only: for example, the AOM bundle includes a separate patent notice, and patent evidence does not replace a license text. The exact source/file scope for mixed-license packages such as AOM, libjpeg-turbo, libmd, libpng, and TIFF remains open.

### Exact-head workflow result

All five workflows on exact PR #7 head `fc30efc13c62323a63dfc330c0dc88ea7e3c158e05b011eca100ebdd5201b6ed` completed successfully:

- Container Build `49999968591`
- Rust CI `49999968653`
- Paper Plugin CI `49999968530`
- Generate and verify dependency locks `49999968550`
- Dashboard CI `49999968555`

This closes the current CI run, not the license review. The container images remain uncleared for proprietary commercial distribution until package/file scope, required notice delivery, and license compatibility are reviewed. This document is a technical evidence record, not legal advice or release approval. PR #7 remains Draft/open/unmerged.


## Exact-head audit refresh after PR stack rebase. 17 Dec 2026

Container Build run `50127890471` completed successfully on the current PR #7 head `97de672d18b4d98fcf1b45ed2888a8d11652a4b450e74ce45f71cb374982544c`. The three audit bundles were downloaded and inspected.

| Image | Artifact ID | Runtime packages | Declared NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Direct notice matches | Shared-source candidates | No direct/shared candidate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17151380377` | 106 | 19 | 79 | 21 | 103 | 104 | 2 | 0 |
| Worker / Debian 12 | `17151625986` | 91 | 14 | 68 | 15 | 89 | 89 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | `17151660708` | 68 | 0 | 9 | 6 | 41 | 5 | 9 | 54 |

The API and Worker artifacts still report 0 packages without a direct/shared-source notice candidate, but this is not equivalent to complete license mapping. Both images retain substantial unresolved SPDX expressions and manual-review flags. In particular, GCC runtime, glibc, libxcrypt, GnuTLS, Kerberos and other mixed-license package families still require source-file-to-installed-file scope confirmation.

The Dashboard artifact retains 54 packages without direct/shared-source notice candidates. Its five Nginx packages and `tzdata` still have no usable license expression. The notice bundle contains eight legal-text files, including the Alpine OS notice bundle, Brotli MIT license and five Nginx COPYRIGHT files. The audit still records 9 unresolved LicenseRef terms, 6 packages without a usable expression and 41 manual-review flags. Existing AOM, libjpeg-turbo, libmd, libpng and TIFF source/file-scope limitations remain open.

The latest artifact confirms the current audit implementation and notice inventory on the rebased PR #7 head. It does not resolve the package-level legal questions or establish distribution clearance. Preserve original SPDX expressions. Do not convert candidate mappings into final license conclusions without file-level evidence and legal review.

All five PR #7 workflows passed on this exact head: Container Build `50127890471`, Dashboard CI `50127889998`, Paper Plugin CI `50127890069`, Rust CI `50127890063`, and dependency-lock verification `50127889974`.


## Повторний аудит runtime-образів на PR #15. 18.12.2026

Перевірено audit bundles із Container Build run `50168561544` на head `2a9e47d6919138a277543a8051f0ff7f4476f02846f87c2125579c24c1b6b085`:

- API Debian 12: artifact `17168083887`.
- Worker Debian 12: artifact `17169243192`.
- Dashboard Alpine 3.21.3: artifact `17167334255`.

ZIP bundles завантажено та розпаковано. Підрахунки нижче взято з кожного `CONTAINER_IMAGE_LICENSE_AUDIT.md`, а не перенесено зі старих запусків.

### Актуальні audit counts

| Image | Runtime packages | Declared NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags | Extracted legal texts | Direct notice matches | Shared-source candidates | No direct/shared match |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API | 106 | 19 | 79 | 21 | 103 | 106 | 104 | 2 | 0 |
| Worker | 91 | 14 | 68 | 15 | 89 | 91 | 89 | 2 | 0 |
| Dashboard | 68 | 0 | 9 | 6 | 41 | 8 | 5 | 9 | 54 |

Додатково:
- API та Worker: 0 package mappings до license/copying texts, 0 до patent notices, усі runtime packages мають copyright notice mapping.
- Dashboard: 7 mappings до license/copying texts, 3 до patent notices, 5 до copyright notices.
- Відсутність прямого filename match не доводить відсутність потрібного notice. Для Alpine 54 пакети потребують кореляції з точними source package/file lists та їхніми notice-файлами.
- Наявність notice-файлу не доводить, що він покриває кожен встановлений binary або bundled component.

### Свіжі unresolved entries

API та Worker зберігають unresolved сімейства з Debian core, GCC runtime, glibc, libcrypt, libgcrypt, GnuTLS, SELinux/libsemanage, libtasn1 і tzdata. API додатково має unresolved MIT Kerberos packages, librtmp та libssh2. Точні версії та повний перелік залишаються в `package-inventory.csv` кожного artifact.

Dashboard:
- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`
- `tzdata 2025b-r0`

П'ять Nginx COPYRIGHT файлів присутні. Їхні BSD-style умови залишаються candidate evidence, а не підтвердженим file-level mapping. Для Alpine tzdata потрібне точне source notice. Не переносити висновки між версіями пакетів без звірки.

### Висновок та release gate

Цей запуск покращив інвентаризацію, але не закрив ліцензійний review. Debian bundles містять пакетні copyright notices, проте SBOM все ще має численні unresolved LicenseRef terms і manual-review flags. Dashboard має значний обсяг пакетів без прямого або shared-source notice match. Зберігати оригінальний SPDX без guessed replacements.

Усі три container images залишаються **не cleared для комерційного розповсюдження** до завершення source-to-binary/file-level mapping, перевірки обов'язкових notices та окремого review Paper API/server distribution. Цей аудит не є юридичним висновком чи дозволом на реліз.


## Exact Alpine recipe review: libpng, TIFF and tzdata. 18 Dec 2026

Reviewed the exact Alpine aports recipes pinned by the latest Dashboard artifact from Container Build run `50170152882` (artifact `17170875061`, Dashboard Alpine 3.21.3). This is source-recipe evidence only; no SPDX expressions or notice mappings were changed.

| Runtime package | Exact recipe commit | Recipe declaration and packaging behavior | Evidence conclusion |
|---|---|---|---|
| `libpng 1.6.47-r0` | [b7f398fb](https://github.com/alpinelinux/aports/commit/b7f398fb35c0533ad2b0d3b693c09dcb08eb5974) | Declares `license="Libpng"`; defines `libpng-doc`; runtime `package()` runs upstream `make install`. | The exact-version doc inventory contains no `libpng-doc` files. The runtime image has no mapped libpng license text. Preserve the non-SPDX `Libpng` identifier and unresolved notice coverage. The recipe alone does not establish which upstream license file applies to the installed shared library. |
| `tiff 4.7.0-r0` | [cb62264d](https://github.com/alpinelinux/aports/commit/cb62264d3973d8a6ffb6b9b97ddf44705183bd54) | Declares `license="libtiff"`; defines `tiff-doc`; runtime `package()` runs CMake install. | The exact-version doc inventory contains no `tiff-doc` files. No TIFF license text is mapped into the final image. Preserve `libtiff` as a custom identifier; source-file scope and notice delivery remain open. |
| `tzdata 2025b-r0` | [c4a545b4](https://github.com/alpinelinux/aports/commit/c4a545b4457088daf2edfe933fecbaa8eeb774a4) | Declares `license="Public-Domain"`; builds from three source archives: IANA tzcode, IANA tzdata and POSIXTZ. Runtime packaging installs zoneinfo data, `zic`, `zdump` and the POSIXTZ utility. The `tzdata-doc` subpackage is conditional on the docs meta-package plus `tzdata-utils`, and its recipe comment says those docs are for the utils, not the main package. | The scanner records `LicenseRef-Public-Domain`, and the exact-version doc inventory has no tzdata notice. Do not normalize this to an SPDX expression from the package declaration alone. Review all three source origins and the files shipped in the runtime package before making a conclusion. |

### Audit impact

- The latest Dashboard artifact still reports 68 runtime packages, 9 unresolved `LicenseRef` terms, 6 packages without a usable expression, 41 manual-review flags and 54 packages without a direct/shared-source notice candidate.
- The three recipes above provide exact version-pinned source metadata and explain why a documentation subpackage notice was not present in the final image. They do not prove that the relevant upstream legal text was delivered.
- No new notice was copied into the image. No `license_declared` or SPDX field was rewritten. No candidate was promoted to verified or cleared.
- Next evidence needed: inspect the exact upstream legal files for the pinned source archives, determine which files/components are installed by each package, then deliberately bundle applicable notices and rerun the final-image audit. The five Nginx packages remain a separate unresolved source-revision and license-expression task.
- The container-image commercial distribution gate remains open. This is a technical evidence record, not legal advice or release approval.


## Exact NGINX package-origin review. 18 Dec 2026

The five Dashboard packages previously lacking a usable Alpine `c:` source commit were traced to the upstream NGINX packaging repository rather than guessed to be Alpine-native source packages. The exact package family is:

- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-xslt 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`

### Packaging provenance

- Upstream `nginx/pkg-oss` tag `1.27.5-1` resolves to commit `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`.
- Its `contrib/src/nginx/version` pins NGINX `1.27.5`; `contrib/src/njs/version` pins njs `0.8.10`; `contrib/src/quickjs/version` pins QuickJS version `2024.07.24` at git hash `6e2e68fd0896957f92eb6c242a2e048c1ef3cae0`.
- The exact tag's Alpine packaging Makefile copies `docs/nginx.copyright` into the base package's `COPYRIGHT`, and copies `docs/nginx-module-<name>.copyright` into each dynamic module package's `COPYRIGHT`.
- The exact tag's geoip, image-filter and xslt module makefiles configure built-in NGINX modules. They do not introduce separate module source archives.
- The exact tag's njs makefile builds from the pinned njs and QuickJS source archives. It also installs the njs CLI binary. The package-level `COPYRIGHT` is copied from `docs/nginx-module-njs.copyright`.

### Notice and source evidence

| Package | Exact upstream source/packaging evidence | Current conclusion |
|---|---|---|
| `nginx` | NGINX source release `release-1.27.5`; upstream `LICENSE` contains the two-condition redistribution grant and disclaimer. The pkg-oss base package installs `docs/nginx.copyright` as `COPYRIGHT`. | The package COPYRIGHT is source-origin evidence for the NGINX core. The source and binary notice conditions are represented in the extracted file. Keep file-level scope review open for bundled or separately licensed code. |
| `nginx-module-geoip` | pkg-oss tag `1.27.5-1`, `alpine/Makefile.module-geoip`; module is configured from the NGINX source tree. Its package COPYRIGHT is copied from `docs/nginx-module-geoip.copyright`, byte-identical to the base NGINX copyright file in this tag. | Evidence supports the same NGINX two-condition notice for the built-in module source. It does not cover the separate GeoIP runtime dependency. |
| `nginx-module-image-filter` | pkg-oss tag `1.27.5-1`, `alpine/Makefile.module-image-filter`; module is configured from the NGINX source tree. Its package COPYRIGHT is copied from `docs/nginx-module-image-filter.copyright`, byte-identical to the base NGINX copyright file. | Evidence supports the same NGINX two-condition notice for the built-in module source. It does not cover GD or other runtime dependencies. |
| `nginx-module-xslt` | pkg-oss tag `1.27.5-1`, `alpine/Makefile.module-xslt`; module is configured from the NGINX source tree. Its package COPYRIGHT is copied from `docs/nginx-module-xslt.copyright`, byte-identical to the base NGINX copyright file. | Evidence supports the same NGINX two-condition notice for the built-in module source. It does not cover libxml2/libxslt runtime dependencies. |
| `nginx-module-njs` | pkg-oss tag `1.27.5-1`, `alpine/Makefile.module-njs`; njs `0.8.10` source plus QuickJS `2024.07.24` at the exact pinned git hash. The njs source `LICENSE` has a two-condition redistribution grant. QuickJS's pinned `LICENSE` has an MIT grant. | The package COPYRIGHT covers the NGINX/njs notice family but does not include the separate QuickJS MIT notice. The module also embeds/links QuickJS-derived code, so the QuickJS notice must be evaluated for inclusion in the runtime notice bundle. Do not treat the single NJS COPYRIGHT as complete third-party notice coverage. |

### Audit impact and remaining checks

- The previously missing Alpine source-package commit values are now explained by a traceable external package origin: exact pkg-oss tag and commit. This does not change the Alpine APK database's empty `c:` fields and must not be represented as an Alpine aports commit.
- The four non-njs package COPYRIGHT files share the same content hash in the audited image. The njs COPYRIGHT is distinct.
- QuickJS is an additional source origin for the njs module. Its MIT license text is not present among the eight legal-text files extracted from the audited Dashboard image. This is a concrete notice-delivery gap to address in the audit build.
- The NJS packaging COPYRIGHT source predates some copyright holders/years in the pinned njs 0.8.10 upstream LICENSE. Preserve the exact packaged file as evidence and review whether the upstream current notice needs to accompany it.
- The NGINX package-level notice does not automatically cover separately packaged runtime dependencies such as GeoIP, GD, libxml2 or libxslt. Keep those dependencies in their own package/file review.
- No SPDX expression, package metadata, image contents, or notice mapping was changed by this source review. No package was marked cleared. Next step is to add verified QuickJS and any required current njs notice to the generated Dashboard legal bundle, rerun the exact final-image audit, and confirm the package-to-source file scope.
- Commercial distribution clearance remains open. This is a technical evidence record, not legal advice or release approval.


## NJS and QuickJS runtime notice delivery implementation. 18 Dec 2026

The exact upstream license files for the pinned NGINX njs module dependencies have now been added to the Dashboard runtime image build inputs.

| Component | Exact source pin | Notice file | SHA-256 |
|---|---|---|---|
| njs | `nginx/njs`, tag `0.8.10`, commit `9d3e71ca656b920e3e63b0e647aca8e91669d29a` | `docs/legal/licenses/NJS-0.8.10-LICENSE` | `e6d076f2ea19d2621ebdef31c1d0940a0d0327b77f7fb41210f71639c54a21a5` |
| QuickJS | `bellard/quickjs`, version `2024.07.24`, commit `6e2e68fd0896957f92eb6c242a2e048c1ef3cae0` | `docs/legal/licenses/QUICKJS-2024.07.24-LICENSE` | `598fd7fc928e4350abce36e337ba5a1346923c5c692f5be92c3d8e29ddd7c18d` |

Both files are copied into `/usr/share/licenses/ORVEX/` in the final Dashboard image. The image also carries `external-runtime-notice-map.tsv`, which binds each notice to the exact APK package name/version, upstream repository/ref/commit, the exact `nginx/pkg-oss` packaging tag/commit, source path, runtime destination path and SHA-256.

The audit parser now accepts this narrow external-source mapping only for `nginx-module-njs 1.27.5.0.8.10-r1`, the pinned pkg-oss recipe commit, and the two allowlisted upstream source commits. It checks the bytes present in the final image against the manifest hashes. Multiple verified source notices can now map to one runtime package. Unit tests cover valid dual-source mapping, wrong recipe commit, altered notice bytes and package-version mismatch.

### Validation status

- Source license files and their pinned repository commits were inspected.
- Dashboard Dockerfile copies both texts and the external mapping manifest into the final runtime stage.
- SPDX declarations and package metadata were not rewritten.
- No package is marked commercially cleared.
- The exact-head Container Build must complete, and the resulting Dashboard artifact must show both notice files extracted and both source mappings as verified before this delivery gap is considered closed.
- Other NGINX dependencies and the wider container-image legal review remain open. Commercial distribution clearance remains blocked pending the complete source-to-binary and notice review.


## Dashboard audit artifact review and digest correction. 18 Dec 2026

The Dashboard image build on commit `9b003a06df9279678f644215a6d2fc57572646bd15aa60aa2c7bc696154912a7` succeeded and produced artifact `17171972411`.

- Both njs and QuickJS license files were present in the final image and extracted by the audit.
- QuickJS mapped to `nginx-module-njs` as `VERIFIED_SOURCE_NOTICE_CANDIDATE`.
- The first njs mapping did not pass the SHA-256 check. The manifest digest had been calculated from a manually transcribed text rather than the exact committed file bytes. The artifact's extracted njs license bytes establish the correct digest: `26192c1e96c52677ae18b31c6c4b8a86c88ae9f1845da31684f769585f71822b`.
- Corrected the external notice manifest and parser test fixture to this exact digest. This is a content-integrity correction, not a license-expression change.
- The audit also treated the curated and external TSV mapping manifests as legal documents because their filenames contain the token `notice`. Updated the scanner to exclude those metadata manifests from the legal-text inventory.
- The first artifact therefore showed one verified QuickJS mapping, not two. The corrected parser and manifest require a new exact-head Dashboard image audit before njs mapping can be considered verified.
- No package metadata or SPDX expression was changed. No commercial clearance is claimed.


## Exact NGINX core and built-in module notice mapping. 18 Dec 2026

The exact upstream NGINX release source was pinned for the four packages built from the NGINX source tree:

- Upstream source: [nginx/nginx release-1.27.5](https://github.com/nginx/nginx/tree/release-1.27.5), commit `6ac8b69f06bc10d5503f636da888fa70095b151c`.
- Packaging recipe: [nginx/pkg-oss tag 1.27.5-1](https://nginx.googlesource.com/nginx-pkgoss/+/45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa/alpine/), commit `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`.
- Source notice: upstream `LICENSE`, SHA-256 `77c01620abf36ed747b7eca4bd271e49023fe3a8e2b3525bcf4b09c8e3aa28e4`.
- The pinned source license contains the two-condition BSD-style redistribution terms. The official NGINX project describes NGINX Open Source as distributed under a simplified 2-clause BSD-like license.

The following exact package versions are now mapped to that source notice through the allowlisted external runtime notice manifest:

| Runtime package | Version | Source | Packaging recipe |
|---|---|---|---|
| `nginx` | `1.27.5-r1` | `nginx/nginx@release-1.27.5` | `nginx/pkg-oss@1.27.5-1` |
| `nginx-module-geoip` | `1.27.5-r1` | `nginx/nginx@release-1.27.5` | `nginx/pkg-oss@1.27.5-1` |
| `nginx-module-image-filter` | `1.27.5-r1` | `nginx/nginx@release-1.27.5` | `nginx/pkg-oss@1.27.5-1` |
| `nginx-module-xslt` | `1.27.5-r1` | `nginx/nginx@release-1.27.5` | `nginx/pkg-oss@1.27.5-1` |

The full upstream text is copied into the final Dashboard image at `/usr/share/licenses/ORVEX/nginx-1.27.5/LICENSE`. The audit parser accepts these records only when package name, exact package version, upstream commit, packaging recipe commit, source path, notice kind and final-image SHA-256 all match. Unit coverage also rejects an altered upstream source commit.

### Scope and remaining limitations

- `nginx-module-njs` remains mapped separately to njs 0.8.10 and QuickJS 2024.07.24 notices. Its separate source origins are not replaced by the NGINX core notice.
- The NGINX package COPYRIGHT files remain in the image as well. The added LICENSE text is additional exact-source evidence, not a replacement for those package notices.
- This mapping records delivery of the pinned NGINX source notice. It does not resolve or rewrite the scanner's original `LicenseRef` expressions, prove every binary file's license scope, or cover external runtime dependencies such as GeoIP, GD, libxml2 and libxslt.
- The next exact-head Dashboard artifact must show the new LICENSE file extracted and four `VERIFIED_SOURCE_NOTICE_CANDIDATE` mappings. Until then, this implementation is pending CI verification.
- Container-image commercial distribution clearance remains open. This is a technical evidence record, not legal advice or release approval.


## XZ runtime library notice mapping. 18 Dec 2026

The fresh Dashboard artifact from Container Build run `50334199153` identifies `xz-libs 5.6.3-r1` as the package providing `/usr/lib/liblzma.so.5` and `/usr/lib/liblzma.so.5.6.3`. Its original scanner metadata contains broad source-package license references, including `LicenseRef-AND` and `LicenseRef-Public-Domain`.

The exact Alpine packaging recipe was reviewed at `alpinelinux/aports` tag `v3.21.4`, commit `65d7de3fa8abb17af34345199476cd7f91d05715`. It declares source package `xz`, version `5.6.3-r1`, and the `xz-libs` subpackage. The pinned upstream release is `tukaani-project/xz` tag `v5.6.3`, commit `9331ce4009ddc839f5191d234cc41b2d4797376d`.

Upstream `COPYING` explicitly states that `liblzma` is under the BSD Zero Clause License (0BSD). The corresponding complete license text is in `COPYING.0BSD`. Both exact upstream files are now included in the final Dashboard image:

- `/usr/share/licenses/ORVEX/xz-5.6.3/COPYING`, SHA-256 `ee3b35b82f7bb0ba5fd9f13ca34ebbe757a59c05bfde5ab9d50ff4188ed33396`.
- `/usr/share/licenses/ORVEX/xz-5.6.3/COPYING.0BSD`, SHA-256 `0b01625d853911cd0e2e088dcfb743261034a091bb379246cb25a14cc4c74bf1`.

The notice files are also copied to the Dashboard's public `/licenses/` path. The external runtime notice manifest records the exact package version, upstream commit, Alpine recipe tag and commit, source paths, final-image paths, notice kind and SHA-256. The audit parser now has an exact allowlist for both records and a unit test that rejects a changed recipe commit.

### Scope and limits

- The runtime package file inventory shows only the `liblzma` shared library files for `xz-libs`; the upstream license summary identifies `liblzma` as 0BSD.
- This maps the relevant source notice for the runtime library. It does not rewrite the original SBOM license expression or mark the whole `xz` source package as 0BSD.
- The full XZ source package includes command-line tools, scripts, documentation and build files under other licenses. Those are not equivalent to the `xz-libs` runtime package.
- Exact-head Dashboard artifact `17244836746` from Container Build run `50337650023` confirms both final-image files and their SHA-256 values. `package-notice-map.csv` now reports two `VERIFIED_SOURCE_NOTICE_CANDIDATE` rows for `xz-libs 5.6.3-r1`.
- Commercial distribution clearance remains open. This record is technical evidence, not legal advice or release approval.


## Повторний тріаж AOM та libmd за runtime audit artifact. 18.12.2026

Джерело: Dashboard audit artifact `17245521029` з Container Build run `50338155376`, commit `6331ece5022ac229d219269617845760086963aae2e5bd08ea6b5e32995b9bb2`.

### aom-libs 3.11.0-r0

- Runtime inventory підтверджує файли `usr/lib/libaom.so.3` та `usr/lib/libaom.so.3.11.0`.
- APK source origin: `aom`. Точний recipe/source commit із встановленої APK metadata: `566a03ffbe0922833d0cc76ee4f93a44df5dfb93`, commit message `main/aom: upgrade to 3.11.0`.
- Alpine v3.21.3 recipe `main/aom/APKBUILD` декларує `BSD-2-Clause AND custom`, збирає shared libraries та додає `LICENSE` і `PATENTS` до `aom-doc 3.11.0-r0`.
- Точний notice bundle містить обидва файли з doc package:
  - `/usr/share/doc/aom/LICENSE`, SHA-256 `4764a286d8b2faeaf42f4418e7d7a28d58fc8fd4d00a3d0a7f44b0a4099de7f2`. Текст містить BSD 2-Clause умови.
  - `/usr/share/doc/aom/PATENTS`, SHA-256 `661fb8e504744e95587b556b94a58343448300606a41bea8c7a9b97125696e61`. Текст є Alliance for Open Media Patent License 1.0.
- Висновок: точний source package, версія doc package, recipe revision і обидва notice contents підтверджені. Patent notice збережений у загальному Alpine notice bundle. Це підтверджує наявність notices, але не доводить, що кожен об'єкт у `libaom.so` має однакову ліцензію. `LicenseRef-custom` не замінювати на SPDX без file-level mapping.

### libmd 1.1.0-r0

- Runtime inventory підтверджує `usr/lib/libmd.so.0` та `usr/lib/libmd.so.0.1.0`.
- APK source origin: `libmd`. Точний recipe/source commit із встановленої APK metadata: `73e716067b9edc32c4cc7818cb7d206e57fdde15`, commit message `main/libmd: upgrade to 1.1.0`.
- Alpine v3.21.3 recipe `main/libmd/APKBUILD` декларує `BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain` та встановлює `COPYING` у `/usr/share/licenses/libmd`.
- Точний doc notice: `libmd-doc 1.1.0-r0`, `/usr/share/licenses/libmd/COPYING`, SHA-256 `4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6`. Файл має Debian copyright-format і розподіляє умови за групами файлів. Наприклад, `sha2.c` та `sha2.h` окремо позначені BSD-3-Clause, а `rmd160.c` та `rmd160.h` BSD-2-Clause.
- Висновок: exact source package/doc notice association підтверджено. Проте пакетна декларація охоплює кілька ліцензій, а повна відповідність усіх об'єктів у `libmd.so.0.1.0` ще не доведена. Залишити всі SPDX вирази без змін.

### Статус аудиту після перевірки

- `aom-libs` і `libmd` залишаються у категорії candidate mapping, а не legal clearance.
- Загальний файл `NOTICE-ALPINE-OS-PACKAGES.txt` вже включає обидва notices, тому додаткове копіювання файлів у runtime image для цього підтвердження не потрібне.
- Наступний крок для обох пакетів: зіставити об'єкти/символи runtime shared library з upstream source files та їхніми file-level license declarations. До цього не змінювати SBOM/SPDX.
- Джерело recipe tag: Alpine aports `v3.21.3`, tag commit `899c70c801638ce9aea29a822aaa07a1488efa15`. Пакетні upgrade commits наведені вище.


### Додаткова upstream provenance перевірка

- AOM upstream tag `v3.11.0` points to commit `d6f30ae474dd6c358f26de0a0fc26a0d7340a84c` in `aomedia.googlesource.com/aom`. Tag release notes identify it as libaom v3.11.0. The Alpine recipe downloads `libaom-3.11.0.tar.gz` and pins SHA-512 `1e0554f4e540ba4e2370377875a80e54073e0f54b78ea4586a66cbbe825331f8319eb36886a404514add80ba812feddebde36481d190a6139a46db0969180cdf`. The upstream release contains both `LICENSE` and `PATENTS`; the exact doc-package notice hashes recorded above match the extracted files.
- libmd upstream source archive is `https://archive.hadrons.org/software/libmd/libmd-1.1.0.tar.xz`; Alpine recipe pins SHA-512 `5d0da3337038e474fae7377bbc646d17214e72dc848a7aadc157f49333ce7b5ac1456e45d13674bd410ea08477c6115fc4282fed6c8e6a0bf63537a418c0df96`. The `COPYING` manifest has a BSD-3-Clause default for `*`, with explicit file overrides: BSD-3-Clause for `src/sha2.c` and `include/sha2.h`; BSD-2-Clause for `src/rmd160.c` and `include/rmd160.h`; BSD-2-Clause-derived terms for `src/md2.c`; public-domain declarations for `src/md4.c`, `src/md5.c`, and `src/sha1.c`; Beerware for `src/helper.c`. ISC entries in this manifest cover manual pages, not runtime shared-library paths.
- The source manifest narrows the candidate license set, but the built library's exact object composition still needs confirmation from the 1.1.0 build files or binary/source correspondence. Do not infer that every package-level license applies to the shared object, and do not rewrite SPDX metadata yet.

References:
- AOM v3.11.0 tag: https://aomedia.googlesource.com/aom/+/refs/tags/v3.11.0
- libmd 1.1.0 source archive: https://archive.hadrons.org/software/libmd/libmd-1.1.0.tar.xz
- libmd 1.1.0 package source record: https://packages.debian.org/source/trixie/misc/libmd
