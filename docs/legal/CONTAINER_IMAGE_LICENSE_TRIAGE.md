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
