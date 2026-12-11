# Container image license triage. Fresh audit 2026-12-11

## Scope

This report reviews the final-runtime SPDX 2.3 SBOMs, package inventories, and extracted legal texts from Container Build workflow run [48860104258](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48860104258), commit `e24beedbaed57e70bb7ee748518cf074eed650574ded18f283b995efd76abcc6`.

| Image | Runtime packages | No usable expression | Packages with unresolved LicenseRef | Audit review flags | Extracted legal texts | Artifact |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 21 | 79 | 103 | 105 | `16561778022` |
| Worker | 91 | 15 | 68 | 89 | 90 | `16560699088` |
| Dashboard | 68 | 6 | 9 | 41 | 5 | `16561468815` |

The counts are scanner findings, not counts of incompatible packages. In particular, the broad `MANUAL REVIEW` bucket includes package metadata that combines licenses for many source files and non-SPDX identifiers. It does not mean that all flagged packages are prohibited or that all their files are under every listed license.

The audit inspected the final runtime filesystems. It did not infer license grants from package names, overwrite original SBOM values, or treat a package-wide expression as proof of the license for each installed binary.

## Evidence-backed candidates

These candidates are supported by copyright/license texts extracted from the same package versions in the current runtime audit bundles or by the previously recorded exact-version review. They remain candidates until installed-file scope is mapped.

| Image/package | Current version | Evidence and candidate | Limitation |
|---|---|---|---|
| API + Worker: `base-files` | `12.4+deb12u15` | Debian copyright text states GPL version 2 or later. Candidate: GPL-2.0-or-later. | Confirm notice scope for all installed files. |
| API + Worker: `libgcrypt20` | `1.10.1-3+deb12u1` | Debian notice identifies the library as LGPL-2.1-or-later and distinguishes manuals/tools under GPL. | Candidate applies to the library, not automatically to every file. |
| API: `librtmp1` | `2.4+20151223.gitfa8646d.1-2+b2` | Debian copyright notice includes LGPL terms. Candidate: LGPL-2.1-or-later for the runtime library. | Verify the exact shared-library source-file scope. |
| API: `libssh2-1` | `1.10.0-3+deb12u1` | Exact Debian copyright text declares BSD3 and includes three-condition redistribution terms. Candidate: BSD-3-Clause. | Keep the original custom SPDX reference until source-to-binary mapping is documented. |
| API + Worker: `libselinux1` | `3.4-1+b6` | Debian copyright notice describes libselinux as public-domain software. | Retain the notice and check bundled files. |
| API + Worker: `libsemanage-common`, `libsemanage2` | `3.4-1`, `3.4-1+b5` | Debian copyright text states LGPL-2.1-or-later. | Verify package/file scope. |
| API + Worker: `libtasn1-6` | `4.19.0-2+deb12u1` | Debian notice distinguishes the library (LGPL-2.1-or-later) from build/test/tool components (GPL). | Do not apply tool licenses to the shared library without file-level evidence. |
| API + Worker: `tzdata` | `2026f-0+deb12u1` | Exact Debian copyright notice identifies the timezone database as public domain. | Preserve the notice and check auxiliary files. |
| API + Worker: `libcrypt1` | `1:4.4.33-2` | Debian notice identifies LGPL-2.1-or-later as the overall libxcrypt license and lists individual BSD/public-domain files. | Do not flatten file-level exceptions into one blanket expression. |
| API + Worker: GCC runtime packages `gcc-12-base`, `libgcc-s1`, `libstdc++6` | `12.2.0-14+deb12u1` | GCC copyright text includes GPLv3 with GCC Runtime Library Exception 3.1 and separately licensed runtime libraries. | Exact installed-file mapping is still required before assigning expressions. |
| API + Worker: `libc6`, `libc-bin` | `2.36-9+deb12u14` | glibc notice identifies LGPL-2.1-or-later for the main C library and separate terms for utilities and individual files. | Package-wide blanket mapping is unsafe. |
| API + Worker: `libgnutls30` | `3.7.9-2+deb12u7` | Debian notice identifies LGPL-2.1-or-later for the main library and separate terms for GnuTLS Extra, utilities, and other components. | Confirm installed binary contents against component boundaries. |
| API: MIT Kerberos runtime packages | `1.20.1-2+deb12u5` | Extracted copyright notices contain an MIT-style grant and additional source-file terms. | Applies only to files covered by the grant; map each installed shared object to its source section. |
| Dashboard: `nginx` and four packaged modules | `1.27.5-r1`; njs `1.27.5.0.8.10-r1` | Five extracted Alpine COPYRIGHT files contain two-condition BSD-style redistribution terms. Candidate: BSD-2-Clause for covered code. | Confirm exact Alpine source package and file-level scope, including bundled components. |

## Exact entries still requiring source-to-binary review

### API

The current inventory marks these 21 package records as having no usable SPDX expression:

- `base-files 12.4+deb12u15`
- `debian-archive-keyring 2023.3+deb12u2`
- `gcc-12-base 12.2.0-14+deb12u1`
- `libc-bin 2.36-9+deb12u14`
- `libc6 2.36-9+deb12u14`
- `libcrypt1 1:4.4.33-2`
- `libgcc-s1 12.2.0-14+deb12u1`
- `libgcrypt20 1.10.1-3+deb12u1`
- `libgnutls30 3.7.9-2+deb12u7`
- `libgssapi-krb5-2 1.20.1-2+deb12u5`
- `libk5crypto3 1.20.1-2+deb12u5`
- `libkrb5-3 1.20.1-2+deb12u5`
- `libkrb5support0 1.20.1-2+deb12u5`
- `librtmp1 2.4+20151223.gitfa8646d.1-2+b2`
- `libselinux1 3.4-1+b6`
- `libsemanage-common 3.4-1`
- `libsemanage2 3.4-1+b5`
- `libssh2-1 1.10.0-3+deb12u1`
- `libstdc++6 12.2.0-14+deb12u1`
- `libtasn1-6 4.19.0-2+deb12u1`
- `tzdata 2026f-0+deb12u1`

Evidence-backed candidates above exist for several of these packages, but their SPDX records remain unchanged until the exact installed-file scope is established. The remaining high-priority source mapping is Debian archive keyring, GCC runtime files, glibc files/utilities, GnuTLS components, and the Kerberos shared objects.

### Worker

The current inventory has 15 package records without a usable expression:

- `base-files 12.4+deb12u15`
- `debian-archive-keyring 2023.3+deb12u2`
- `gcc-12-base 12.2.0-14+deb12u1`
- `libc-bin 2.36-9+deb12u14`
- `libc6 2.36-9+deb12u14`
- `libcrypt1 1:4.4.33-2`
- `libgcc-s1 12.2.0-14+deb12u1`
- `libgcrypt20 1.10.1-3+deb12u1`
- `libgnutls30 3.7.9-2+deb12u7`
- `libselinux1 3.4-1+b6`
- `libsemanage-common 3.4-1`
- `libsemanage2 3.4-1+b5`
- `libstdc++6 12.2.0-14+deb12u1`
- `libtasn1-6 4.19.0-2+deb12u1`
- `tzdata 2026f-0+deb12u1`

### Dashboard

The six package records without a usable expression are:

- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`
- `tzdata 2025b-r0`

The extracted Nginx copyright files support a BSD-2-Clause candidate for the covered code. The Alpine tzdata record still lacks an extracted matching copyright notice. Dashboard also has unresolved custom identifiers for `aom-libs`, `libmd`, and `xz-libs`; the exact source-package versions and file-level terms need evidence. The five legal texts extracted from this image are the Nginx copyright files only.

## Release controls

1. Do not replace `LicenseRef` or `NOASSERTION` values with guessed SPDX identifiers.
2. Preserve all extracted copyright/license texts in the distribution bundle.
3. Complete file-level source mapping for the unresolved packages and record the exact evidence and source version.
4. Check required notices, attribution, source-offer, and corresponding-source obligations for each license actually applying to distributed files.
5. Re-run final-image SBOM and notice extraction after any base image, package set, or Dockerfile change.
6. Keep all three images uncleared for proprietary commercial distribution until the file-level review and required-notice checks are complete.

## Disposition

**Technical disposition: inventory complete; license review open; no commercial distribution clearance.**

The scanner's manual-review counts are triage workload indicators, not legal conclusions. This document is a technical evidence record, not legal advice or approval for release.
