# Debian and Alpine runtime license disposition

**Evidence baseline:** PR #16 HEAD `4b41d9a42b76309082b76b643c5a939993e7a97d8945fbef8634ebf8dfc685ee`  
**Container Build:** [run 50545763732](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50545763732)  
**Review date:** 2026-12-20

This document records a technical review of the exact final-runtime audit bundles. It does not provide legal advice or distribution clearance. The original SPDX expressions and `license_concluded` values were not changed.

## Artifact integrity

All three GitHub Actions artifacts were downloaded and their local SHA-256 values matched the artifact digests:

| Image | Artifact ID | ZIP SHA-256 | Runtime packages | Manual review | Unresolved license |
|---|---:|---|---:|---:|---:|
| API / Debian 12.15 | 17333345761 | `29ab8794528b9863ea2de81063efd5c2fd1a9057598e1c0a0ad3f5ad54a18ee4` | 106 | 82 | 21 |
| Worker / Debian 12.15 | 17333365665 | `ec597702f2c6038ca1530ab8e3fab2e4d1fcb12d9c4efb557a2fe8f4845e383a` | 91 | 74 | 15 |
| Dashboard / Alpine 3.21.3 | 17333440178 | `a931db97f8b055114e24a341df2176f663ee045ebb445d2c0373e359547ee695` | 68 | 35 | 6 |

The unresolved count is a scanner disposition, not a count of incompatible packages. All three SBOMs retain `license_concluded=NOASSERTION` for these packages.

## Audit collector correction: Debian merged-/usr paths

A review of the downloaded API and Worker audit bundles found an inventory defect that affects the earlier GCC/glibc file-scope conclusions:

- Debian package lists record runtime paths under `/lib/...`.
- The final image stores those files under `/usr/lib/...` and exposes `/lib` as a symlink.
- The previous `filter_installed_paths()` compared package-list paths with image tar paths literally. It retained the `lib` symlink entry but discarded files reachable through it.
- In the prior Worker bundle, `libgcc-s1` therefore showed only `lib` and its documentation directory, not the expected `libgcc_s.so.1`. The `libc6` list contained 260 paths but omitted core shared-library paths under the merged-/usr alias. The prior package file inventory is not sufficient evidence for a complete GCC/glibc runtime file set.

### Corrected exact-head artifact evidence — 53ad73e

Container Build run [50549527877](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50549527877) generated all three runtime audit bundles for code HEAD 53ad73e819c7bac654631719f62521cf7a00d7d6c04ba8daf6b2a17e08ddf6cb. Each ZIP was downloaded and its local SHA-256 matched the GitHub artifact digest.

| Image | Artifact ID | Runtime package records | ZIP SHA-256 |
|---|---:|---:|---|
| API / Debian 12 | 17335045366 | 106 | e609a50ea3310f20b0c1467bc09806ab6d61fd89fd55ef0093866e6fc8dfa694 |
| Worker / Debian 12 | 17334935506 | 91 | 96eacac447a81cb8389ebe02ba7c88e4af19e94e382d5898b5e589025d7e9c1a |
| Dashboard / Alpine 3 | 17334009973 | 68 | 1a27eceb4c4618008866599201baaa30def5971f56954b1845e5055bdf166ce9 |

The corrected Debian package file inventory is now materially more complete:

| Binary package | API file records | Worker file records | Relevant installed paths |
|---|---:|---:|---|
| libgcc-s1 | 3 | 3 | lib/x86_64-linux-gnu/libgcc_s.so.1 plus the merged-/usr symlink and package docs |
| libstdc++6 | 8 | 8 | libstdc++.so.6.0.30, SONAME link, Python pretty-printers/xmethods and GDB auto-load helper |
| gcc-12-base | 1 | 1 | Package copyright document only; no runtime code path in the captured file list |
| libc-bin | 33 | 33 | 13 executable paths including ldconfig, getconf, getent, iconv, ld.so, ldd, locale, localedef, pldd, zdump, zic and iconvconfig |
| libc6 | 281 | 281 | 20 core shared-library paths under lib/x86_64-linux-gnu, 2 lib64 paths, 256 gconv modules, configuration and copyright files |

This corrects the earlier incomplete inventory: API and Worker bundles now include the libgcc_s.so.1 file and the glibc core shared-library paths that were absent from the previous package-files.csv. The file counts above are inventory counts, not license conclusions.

### GCC helper-file license finding

The libstdc++6 package file inventory includes these Python helper paths:

- usr/share/gcc/python/libstdcxx/__init__.py
- usr/share/gcc/python/libstdcxx/v6/__init__.py
- usr/share/gcc/python/libstdcxx/v6/printers.py
- usr/share/gcc/python/libstdcxx/v6/xmethods.py
- usr/share/gdb/auto-load/usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30-gdb.py

Inspected the GCC 12.2.0 upstream source headers for the v6 Python files. The v6/__init__.py, printers.py and xmethods.py files explicitly state GPL version 3 or later and do not include the GCC Runtime Library Exception in their file headers. The top-level __init__.py is empty. The source files are in the libstdc++-v3 Python helper tree, but the runtime exception is an additional permission for covered runtime-library files; it must not be mechanically applied to these standalone Python helpers.

Source evidence:
- [printers.py, GCC 12.2.0](https://github.com/gcc-mirror/gcc/blob/releases/gcc-12.2.0/libstdc%2B%2B-v3/python/libstdcxx/v6/printers.py)
- [xmethods.py, GCC 12.2.0](https://github.com/gcc-mirror/gcc/blob/releases/gcc-12.2.0/libstdc%2B%2B-v3/python/libstdcxx/v6/xmethods.py)
- [v6/__init__.py, GCC 12.2.0](https://github.com/gcc-mirror/gcc/blob/releases/gcc-12.2.0/libstdc%2B%2B-v3/python/libstdcxx/v6/__init__.py)
- [Debian GCC 12 copyright file](https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1/debian/copyright)

This establishes a mixed license scope inside the libstdc++6 binary package: the libstdc++ shared library is listed under the GCC Runtime Library Exception, while at least three shipped Python helper files carry GPL-3.0-or-later headers without that exception. The GDB auto-load helper still needs its exact generated-file/source mapping. Do not assign a single package-wide exception expression based only on the shared library.

### Updated GCC / glibc disposition

- libgcc_s.so.1 now has a direct installed-path record. The exact Debian GCC 12 copyright notice names libgcc as a runtime library covered by GPLv3-or-later with GCC Runtime Library Exception 3.1. This is strong source-family evidence for the shared object. The package row remains unresolved until the exact package contents and all applicable notices are reconciled.
- libstdc++.so.6.0.30 is the libstdc++-v3 runtime library. Debian's exact source copyright explicitly lists libstdc++-v3 under the same runtime exception. The package also ships Python pretty-printer and GDB helper files; they remain in the review set until the applicable source-tree/file notices are confirmed.
- gcc-12-base has only its copyright document in the final image package file inventory. It is a metadata/notice-only package in this image, not an observed runtime library.
- libc6 now has a complete visible list of core shared objects and 256 gconv modules. The Debian copyright document states most GNU C Library code is LGPL-2.1-or-later, but also identifies file-specific BSD, ISC, DEC, Oracle/Sun RPC, CMU, Intel, Inner Net and other terms. The binary-to-source mapping for each shipped object/module is still not complete.
- libc-bin now has 33 captured package paths, including 13 executables. Its copyright notice distinguishes glibc utilities under GPL-2 from other source components. The exact source-file mapping for each shipped executable, especially timezone utilities, remains open.

**No SPDX expression or license_concluded value was changed.** The package rows remain unresolved pending file-level mapping and legal review.

### Fix applied

- `scripts/audit_container_image.py` now records symlink targets from the final image tar and resolves package-list paths through absolute and relative symlink components before filtering.
- Resolution has a 40-hop cap and rejects cycles / paths that do not exist in the image.
- Added tests for Debian merged-/usr `/lib` resolution, relative nested symlinks and symlink cycles.
- Parser unit-test job passed in Container Build run [50549264189](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50549264189).
- The code and test commits are `1f73f3b3ae35a7f292fcb05cd54c2d7db31c68da0c4e41c22482932ea9842521`, `7661229f4c46b7e0b37afd2931b90d214e54572f2d6f43bc45bf2576ab5f857b`, and `fc69778425159df8c7279c875b23dd84b1aa552d522c24e8b12671dedab03b13`.

### Exact-source evidence already confirmed

- GCC 12 source package `12.2.0-14+deb12u1`: [Debian copyright](https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1/debian/copyright) explicitly lists `libgcc` and `libstdc++-v3` among runtime libraries covered by GPLv3-or-later with GCC Runtime Library Exception 3.1. [Debian control](https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1/debian/control) describes `libstdc++6` as GNU Standard C++ Library v3. [libgcc symbol map](https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1/debian/libgcc-s.symbols) identifies the `libgcc_s.so.1` runtime library.
- The prior Worker bundle records `libstdc++6` paths `usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30` and the `libstdc++-v3` Python/GDB helper files. The shared library has a clear source-family match to the exception list. The Python/GDB helper files need separate file-header/scope confirmation before treating the whole binary package as one license expression.
- `gcc-12-base` had only its package copyright file in the prior inventory, no runtime code path. Keep its package-level scanner result unresolved until the corrected bundle and package metadata are reconciled.
- glibc `2.36-9+deb12u14`: [exact Debian source package](https://sources.debian.org/src/glibc/2.36-9%2Bdeb12u14) and [package source details](https://packages.debian.org/en/bookworm/devel/glibc-source). Its copyright notice says most library code is LGPL-2.1-or-later, while utilities are GPL-2 and separately enumerates BSD, ISC, DEC, Oracle/Sun RPC, CMU, Intel, Inner Net and other file-specific notices.
- The prior bundle's `libc-bin` inventory includes utilities such as `getconf`, `getent`, `iconv`, `ld.so`, `ldd`, `locale`, `localedef`, `pldd`, `zic` and `zdump`. The `libc6` inventory includes a large set of gconv modules. These package contents require separate review; the glibc copyright document's first/main LGPL paragraph is not enough to conclude every file in both binary packages.

**Important:** the corrected Container Build run is still building the API and Worker images. Do not use the old GCC/glibc path inventory as final evidence. A fresh artifact is required before closing any of these package rows. No SPDX or `license_concluded` values were changed.
 
## Debian 12.15

### Exact unresolved set

API has 21 unresolved package records; Worker has 15. The common set is:

- `base-files` 12.4+deb12u15
- `debian-archive-keyring` 2023.3+deb12u2
- `gcc-12-base`, `libgcc-s1`, `libstdc++6` 12.2.0-14+deb12u1
- `libc-bin`, `libc6` 2.36-9+deb12u14
- `libcrypt1` 1:4.4.33-2
- `libgcrypt20` 1.10.1-3+deb12u1
- `libgnutls30` 3.7.9-2+deb12u7
- `libselinux1` 3.4-1+b6
- `libsemanage-common` 3.4-1 and `libsemanage2` 3.4-1+b5
- `libtasn1-6` 4.19.0-2+deb12u1
- `tzdata` 2026f-0+deb12u1

API-only unresolved packages:

- `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0` 1.20.1-2+deb12u5
- `librtmp1` 2.4+20151223.gitfa8646d.1-2+b2
- `libssh2-1` 1.10.0-3+deb12u1

The package inventory, exact source map, notice status and extracted copyright documents are included in the API and Worker artifacts. Direct notice presence does not by itself prove which source-file license applies to each installed binary.

### Evidence and disposition by source family

| Source family / binary packages | Exact evidence in artifact | Technical interpretation | Remaining blocker |
|---|---|---|---|
| GCC 12: `gcc-12-base`, `libgcc-s1`, `libstdc++6` | Exact binary/source version map to `gcc-12 12.2.0-14+deb12u1`. Direct GCC copyright file is present; its opening sections describe GPL terms and a GCC Runtime Library Exception for runtime libraries. | A runtime exception is explicitly documented. It is incorrect to classify the whole source tree as a single plain GPL expression or to infer the exact exception scope for every shipped object from the package name alone. | Map the installed runtime ELF objects to GCC runtime source components and the exact exception-covered files. Confirm the exception version and required notices for those objects. Keep the three package rows unresolved pending that mapping. |
| glibc: `libc-bin`, `libc6` | Exact source map to `glibc 2.36-9+deb12u14`. Both package-owned copyright paths contain the same 509-line document, SHA-256 `40c7e1f2118531f038ca22999bd976901254e1bc5cd1b0f0211bdd064c599987`. | The notice describes the main library under LGPL 2.1-or-later and separately lists components with different terms. A package-wide one-license conclusion would lose those distinctions. | Map installed ELF objects and helper binaries to the exact copyright stanzas, including separately licensed components. |
| libxcrypt: `libcrypt1` | Direct 159-line copyright file, SHA-256 `5a5e7ca0e9f3f9679977e3a3e9ede45ad92885a3297ea78e766979f9866c5a16`. It says the overall library is LGPL 2.1-or-later and enumerates files under other licenses, including BSD and public-domain material. | The source notice is available. The overall statement is not enough to conclude every object or embedded file has the same terms. | Match the installed shared library contents to the source file groups and preserve any additional notices that apply. |
| libgcrypt: `libgcrypt20` | Direct 634-line copyright document, SHA-256 `95db2f9da663f2bfe2aabe9c72fce9d6c9ae767b912f397d7823f50bd55a1a7d`. It distinguishes LGPLv2.1+ for the library from GPLv2+ for manuals/tools and points to extra contribution notices. | The main library's stated license is identifiable in the source notice, but the artifact does not establish a complete binary-to-source mapping or confirm all contribution notices relevant to the shipped library. | Verify the exact shared-library source-file set and required contribution notices for version 1.10.1. |
| GnuTLS: `libgnutls30` | Direct DEP5-format copyright file with 78 parsed paragraphs, 1,189 lines and SHA-256 `bb7e5c24b3e27bbba5671dd710d159a0066833bda4caa1d55d8027ffed539337`. Source map identifies `gnutls28 3.7.9-2+deb12u7`. | The document distinguishes the main library (LGPL 2.1+), GnuTLS Extra, tools, bindings and other embedded components. It is better structured than legacy documents, but not a single-license package. | Identify the exact runtime library objects and map their source stanzas. Confirm the notices for any included components and dependencies. |
| Kerberos: `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0` | All four map to source `krb5 1.20.1-2+deb12u5`; each has a direct package-owned 1,374-line legacy copyright document with the same hash. | The notice includes MIT-style terms and additional separately licensed contributions; documentation terms are distinct. | Parse and map the relevant source stanzas to each runtime library. Do not apply documentation licenses to binary libraries without evidence. |
| SELinux: `libselinux1`, `libsemanage-common`, `libsemanage2` | Exact source mappings to `libselinux 3.4-1` and `libsemanage 3.4-1`. Direct package copyright files exist. libselinux notice says the library is public domain but also describes separately licensed components; libsemanage notice describes LGPL 2.1-or-later and additional GPL material. | The notice texts provide meaningful candidate scope, but the legacy documents are not reliably machine-parsed. | Establish source-file scope for the installed shared objects and any separately shipped helpers. Keep package-wide conclusions open. |
| libtasn1: `libtasn1-6` | Direct 83-line legacy copyright document, SHA-256 `572ad60ad184d8f52c6dc66d83a61a68f137db560b3452ce00588c9ecf128a65`. It explicitly says the library is LGPL 2.1+ and build system, tests and command-line tools use GPL terms. | The library-vs-tool distinction is explicit. | Verify the final package file list contains only the library components expected and that any additional binaries are accounted for. Keep SPDX untouched until the mapping is reviewed. |
| tzdata: `tzdata` | Direct DEP5 copyright file; `Files: *`, copyright IANA, license text says the database is public domain. Package file inventory shows timezone database files under `usr/share/zoneinfo`. | This is strong evidence for the installed timezone data subset. The scanner's `LicenseRef-public-domain` is still a local reference, not an SPDX standard identifier. | Retain the existing SPDX value until a reviewed representation is selected and tested. Preserve the exact notice and scope evidence. |
| base-files / archive keyring | Direct package-owned copyright files exist, but both are classified `LEGACY_UNSTRUCTURED`; the SPDX conclusion is a hash-derived LicenseRef. | Notice availability is confirmed; the document structure and applicable file scope have not been normalized or reviewed. | Manually identify applicable file/license statements and package-specific obligations. |
| API-only librtmp: `librtmp1` | Direct copyright document distinguishes GPL-licensed programs from the librtmp library under LGPL 2.1-or-later. | The package source contains distinct program and library scopes. | Prove the installed binary package contains only the library files governed by the LGPL notice; retain the separate program license in the source inventory without attributing it automatically to the runtime library. |
| API-only libssh2: `libssh2-1` | Direct DEP5 file uses the Debian short identifier `BSD3`; the notice contains three redistribution conditions. | The text is consistent with a three-clause BSD-style license, but the scanner's `LicenseRef-BSD3` is not itself an SPDX license identifier. | Record the reviewed alias-to-SPDX mapping in the audit tooling/tests before changing any SPDX value. |

### Debian conclusion

The audit has moved beyond missing-notice detection for these packages: exact package versions, source package versions and direct copyright files are present for the unresolved set. Several source notices identify likely license families and distinguish runtime libraries from tools, tests, documentation or other contributions.

That is not yet a complete binary-to-source license conclusion. The highest-effort remaining work is GCC runtime exception scope, glibc component scope, and source-file mapping for libxcrypt, libgcrypt, GnuTLS, Kerberos and SELinux. Legacy notice parsing also needs manual review. No Debian package is promoted to cleared by this document.

## Alpine 3.21.3 Dashboard

### tzdata 2025b-r0

Evidence in the exact artifact and pinned Alpine recipe:

- Runtime package inventory records `tzdata 2025b-r0` with `license_declared=LicenseRef-Public-Domain`, `license_concluded=NOASSERTION`.
- Installed APK database maps the package to Alpine aports commit [`c4a545b4457088daf2edfe933fecbaa8eeb774a4`](https://github.com/alpinelinux/aports/commit/c4a545b4457088daf2edfe933fecbaa8eeb774a4).
- The exact `main/tzdata/APKBUILD` at that commit declares `license="Public-Domain"`, pins the IANA tzcode/tzdata 2025b source archives by SHA-512, and splits `tzdata-utils` from the main package.
- Its `package()` installs generated timezone data under `/usr/share/zoneinfo` and the zone tables. Its `utils()` moves `/usr/bin` and `/usr/sbin` into the separate utils package.
- The exact runtime artifact's `package-files.csv` lists 603 installed paths for tzdata, all under `usr/share/zoneinfo/`. No `date.c`, `newstrftime.3`, `strftime.c`, `zic`, `zdump` or other utility executable appears in the tzdata runtime package file list.
- The curated ORVEX notice bundle contains the upstream tzdata `LICENSE` and separate BSD 3-Clause notice. The LICENSE says tz code and data are public domain unless otherwise specified, and identifies the strftime-derived files as BSD 3-Clause.
- The package notice map reports no package-owned direct notice path. The curated notice is nevertheless present in the final image.

**Disposition:** The source recipe, package split, exact runtime file inventory and delivered license/exception texts now establish that this runtime package consists of timezone data files, not the separately licensed tzcode utilities or strftime source files. The previous source-exception file correlation blocker is closed at the package-content level. The scanner's `LicenseRef-Public-Domain` remains a custom reference and `license_concluded` remains `NOASSERTION`. Keep both SBOM values unchanged until the project's SPDX representation policy is reviewed and tested. This is technical evidence, not legal clearance.

### NGINX and four modules

Affected runtime packages:

- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`

Evidence in the exact artifact:

- All five packages have installed-path COPYRIGHT notices.
- The NGINX core curated LICENSE text contains a two-condition redistribution grant and disclaimer.
- The four module COPYRIGHT files are present; the njs module also has its own curated LICENSE text.
- The five APK records have empty source commit values in `package-source-map.csv`. The package metadata therefore does not pin an Alpine aports recipe commit for these packages.
- The unresolved SBOM expression remains `LicenseRef-2-clause AND LicenseRef-BSD-like AND LicenseRef-license` for each package.

**Disposition:** Notice delivery is confirmed, but source provenance and module-to-source mapping are incomplete. The repeated COPYRIGHT file is not enough to conclude the license of every module's compiled contents. Establish the actual package publisher/repository, retrieve the exact source recipes and source archives for all five packages, map each module's compiled objects to source files, and confirm the delivered notices cover all applicable components. Do not infer that all five packages share one license expression from the NGINX core LICENSE alone.

### Alpine conclusion

The Alpine bundle now contains the tzdata license and exception notice, NGINX core license text, njs license text and per-package COPYRIGHT notices. These are concrete notice improvements. The remaining blockers are exact package-source provenance, module/source-file mapping, and tzdata's exception-file correlation. No Alpine package is promoted to cleared.

## glibc executable and core-library source-header triage

The corrected libc-bin inventory contains these command paths. The source headers in the upstream glibc 2.36 tree show that the Debian legacy copyright document's broad "utilities" paragraph is not sufficient to assign one license to every path:

| Installed path | Upstream source path | Header-level license evidence |
|---|---|---|
| usr/bin/getconf | posix/getconf.c | GPL-2.0-or-later |
| usr/bin/getent | nss/getent.c | LGPL-2.1-or-later |
| usr/bin/iconv | iconv/iconv_prog.c | GPL-2.0-or-later |
| usr/sbin/iconvconfig | iconv/iconvconfig.c | GPL-2.0-or-later |
| usr/bin/locale | locale/programs/locale.c | GPL-2.0-or-later |
| usr/bin/localedef | locale/programs/localedef.c | GPL-2.0-or-later |
| sbin/ldconfig | elf/ldconfig.c | GPL-2.0-or-later |
| usr/bin/pldd | elf/pldd.c | LGPL-2.1-or-later |
| usr/bin/ldd | elf/ldd.bash.in | LGPL-2.1-or-later |
| usr/bin/zic | timezone/zic.c | Public domain |
| usr/bin/zdump | timezone/zdump.c | Public domain |
| usr/bin/tzselect | timezone/tzselect.ksh | Public domain |
| usr/bin/ld.so | package path present; target/type not established by this inventory | Needs symlink/target verification |

The source headers were inspected in the upstream glibc 2.36 tag. The exact Debian source package is glibc 2.36-9+deb12u14 and applies Debian patches; the final legal disposition must reconcile these source headers with the patch-applied Debian source and binary package build manifest. The mixed header results above are triage evidence, not a final legal conclusion.

Relevant upstream source references:
- [getconf.c](https://github.com/bminor/glibc/blob/glibc-2.36/posix/getconf.c)
- [getent.c](https://github.com/bminor/glibc/blob/glibc-2.36/nss/getent.c)
- [iconv_prog.c](https://github.com/bminor/glibc/blob/glibc-2.36/iconv/iconv_prog.c)
- [iconvconfig.c](https://github.com/bminor/glibc/blob/glibc-2.36/iconv/iconvconfig.c)
- [locale.c](https://github.com/bminor/glibc/blob/glibc-2.36/locale/programs/locale.c)
- [localedef.c](https://github.com/bminor/glibc/blob/glibc-2.36/locale/programs/localedef.c)
- [ldconfig.c](https://github.com/bminor/glibc/blob/glibc-2.36/elf/ldconfig.c)
- [pldd.c](https://github.com/bminor/glibc/blob/glibc-2.36/elf/pldd.c)
- [ldd.bash.in](https://github.com/bminor/glibc/blob/glibc-2.36/elf/ldd.bash.in)
- [zic.c](https://github.com/bminor/glibc/blob/glibc-2.36/timezone/zic.c)
- [zdump.c](https://github.com/bminor/glibc/blob/glibc-2.36/timezone/zdump.c)
- [tzselect.ksh](https://github.com/bminor/glibc/blob/glibc-2.36/timezone/tzselect.ksh)

The libc6 inventory also includes these core objects with identifiable mixed source families:
- libnsl.so.1 includes Sun RPC source components. The glibc copyright file gives Oracle America, Inc. terms for the Sun RPC support; upstream sunrpc/clnt_udp.c carries the corresponding three-condition BSD-style notice.
- libc.so.6 includes inet/getnameinfo.c and sysdeps/posix/getaddrinfo.c, which carry the Inner Net License notice in addition to the main GNU C Library LGPL notice.
- libm.so.6 includes Sun fdlibm code, whose source notice grants use with preservation of the notice, and long-double math functions attributed to Stephen L. Moshier under LGPL-2.1-or-later.
- The 256 installed gconv modules remain to be correlated against their exact iconvdata source files and any embedded third-party notices.

This confirms that libc-bin and libc6 are mixed-scope packages. The broad Debian copyright summary cannot be copied into one package-wide SPDX expression without source-file analysis.

## Required next work

1. Obtain exact source provenance for the five NGINX APKs. Their current installed metadata has no source commit.
2. Compare the installed Alpine tzdata file list against the exact pinned tzdata source tree and its BSD exception file list.
3. Complete object/source mapping for GCC runtime and glibc.
4. Map the runtime shared-library source stanzas for libxcrypt, libgcrypt, GnuTLS, Kerberos, SELinux and libtasn1.
5. Manually review legacy Debian copyright documents for base-files, archive-keyring and the remaining mixed-license packages.
6. Add explicit tested alias mappings for Debian identifiers such as `BSD3` only after the underlying license text is verified.
7. Regenerate all three exact-head audit bundles after any change to source mapping, notice packaging or SBOM generation.

## Change-control record

- No SPDX expression was modified.
- No `license_concluded` value was changed.
- No package was marked legally cleared.
- No production image was published or deployed.
- This document is technical evidence and triage, not a legal opinion or release authorization.
