# Debian runtime license review. 18 Dec 2026

## Scope and exact artifacts

Reviewed the final-runtime API and Worker audit bundles produced by Container Build run `50174740342` on PR #15 head `c9cc80687e93fbfd06c3c0ec207be1686c25d0fccdd0759d230ac1fa3105713a`.

| Image | Artifact | Runtime packages | Declared NOASSERTION | Unresolved LicenseRef terms | No usable expression | Manual-review flags |
|---|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | `17172124187` | 106 | 19 | 79 | 21 | 103 |
| Worker / Debian 12 | `17171224032` | 91 | 14 | 68 | 15 | 89 |

These are scanner findings. They are not counts of incompatible packages or legal violations.

## Notice inventory and package correlation

| Image | Direct package-path matches | Shared-source candidates | Packages without a direct/shared candidate |
|---|---:|---:|---:|
| API | 104 | 2 | 0 |
| Worker | 89 | 2 | 0 |

The two shared-source candidates in both images are:
- `libgcc-s1 12.2.0-14+deb12u1`
- `libstdc++6 12.2.0-14+deb12u1`

Both map to the Debian source package `gcc-12` and the installed notice `/usr/share/doc/gcc-12-base/copyright`. This is a source-package notice candidate, not a file-level determination of which GCC license and Runtime Library Exception cover each installed binary.

The API artifact contains 106 extracted runtime legal-text files; Worker contains 91. The package notice map contains no runtime package marked `NO_DIRECT_MATCH`. Every runtime package therefore has a direct package-path notice or a shared GCC source-package candidate in these artifacts. Notice presence does not prove the notice covers every installed file.

## SPDX metadata limitation

The SBOMs contain custom `LicenseRef-*` identifiers whose corresponding `hasExtractedLicensingInfos[].extractedText` values are `NOASSERTION`. The audit therefore reports unresolved LicenseRef terms even when a Debian copyright file is present in the image.

The artifacts contain 93 distinct unresolved LicenseRef IDs for API and 66 for Worker. Examples of high-frequency terms include:
- `LicenseRef-public-domain`
- `LicenseRef-GPL`
- `LicenseRef-Expat`
- `LicenseRef-LGPL`
- `LicenseRef-BSLA`
- `LicenseRef-Artistic`
- `LicenseRef-BSD-tcp-wrappers`

Hash-shaped LicenseRef IDs also occur for specific package families, including GCC runtime, glibc, libxcrypt, GnuTLS, Kerberos and other Debian packages. These IDs must be reconciled against the exact copyright stanzas and installed file scope. Do not replace them with guessed SPDX expressions.

## Priority file-level review

1. GCC runtime: `gcc-12-base`, `libgcc-s1`, `libstdc++6`. Map installed shared objects and runtime files to the precise GCC copyright sections and GCC Runtime Library Exception.
2. glibc: `libc-bin`, `libc6`. Separate the C library from utilities and file-specific licenses.
3. libxcrypt: `libcrypt1`. Preserve its mixed file-level terms.
4. GnuTLS: `libgnutls30`. Distinguish the main library from GnuTLS Extra, utilities and other components.
5. Kerberos (API only): `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0`. Map each installed shared object to its source-file license sections.
6. Other Debian packages with unresolved expressions or no usable expression remain listed in each artifact's `package-inventory.csv`. Keep exact versions tied to the artifact.

## Validation and release handling

- API, Worker and Dashboard images all built and produced audit bundles on the exact PR head.
- Do not rewrite SPDX package declarations based only on a package copyright file or a scanner's LicenseRef label.
- Keep the original notices in the image and distribution bundle.
- Complete source-package and installed-file mapping before treating candidate terms as final conclusions.
- The container-image commercial distribution gate remains open. This document is a technical evidence record, not legal advice or release approval.
