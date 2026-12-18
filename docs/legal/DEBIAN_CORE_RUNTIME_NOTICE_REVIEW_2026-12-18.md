# Debian core runtime notice review · 2026-12-18

## Scope and exact-head evidence

Reviewed the API and Worker container-audit artifacts produced by Container Build run [50251241409](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50251241409) for PR #15 head `6b04ea3a9d015af61e0ae483f1088f717c0c7f5ec45deae685f3ca64a4e649ad`.

- API: 106 Debian runtime packages; 105 direct package-path notice mappings and 2 shared-source candidates in the notice map.
- Worker: 91 Debian runtime packages; 90 direct package-path notice mappings and 2 shared-source candidates in the notice map.
- The same source copyright file hashes were observed in API and Worker where the package exists in both.
- API includes the Kerberos runtime package group. Worker does not include that group in its package inventory.

The package inventory marks the reviewed rows with `NOASSERTION` declared license and unresolved LicenseRef conclusions. The review below records the installed notice evidence. It does not convert scanner metadata into a legal conclusion.

## Verified installed notice files

| Source package / runtime package | Version | Installed notice path | SHA-256 |
|---|---|---|---|
| glibc / `libc6` | `2.36-9+deb12u14` | `usr/share/doc/libc6/copyright` | `40c7e1f2118531f038ca22999bd976901254e1bc5cd1b0f0211bdd064c599987` |
| libxcrypt / `libcrypt1` | `1:4.4.33-2` | `usr/share/doc/libcrypt1/copyright` | `5a5e7ca0e9f3f9679977e3a3e9ede45ad92885a3297ea78e766979f9866c5a16` |
| gnutls28 / `libgnutls30` | `3.7.9-2+deb12u7` | `usr/share/doc/libgnutls30/copyright` | `bb7e5c24b3e27bbba5671dd710d159a0066833bda4caa1d55d8027ffed539337` |
| krb5 / Kerberos runtime packages | `1.20.1-2+deb12u5` | package-specific `usr/share/doc/<package>/copyright` paths | `936728f4181718f42951b881c1e8f1386bf6b2723c4fbc533c374d6f42c71816` |

The glibc, libxcrypt, and GnuTLS notice files were found in both API and Worker artifacts. The Kerberos copyright file was found for each of the four API runtime packages: `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, and `libkrb5support0`. Those four files have identical size and SHA-256.

## License text review and findings

### glibc · `libc6`

The installed copyright file describes most of glibc under LGPL-2.1-or-later. It separately identifies utilities under GPL-2.0-or-later and includes distinct BSD, ISC, DEC, Sun RPC, CMU and other third-party notices.

**Important discrepancy:** the installed copyright file's opening line calls itself the Debian prepackaged GNU C Library version 2.23, while the installed binary package is `libc6 2.36-9+deb12u14`. This is an evidence-quality warning. The file is present and its bytes are verified, but the version mismatch needs reconciliation against the exact Debian Bookworm source package and packaging metadata. Do not normalize this package's SPDX expression from the first license paragraph.

### libxcrypt · `libcrypt1`

The notice states an overall LGPL-2.1-or-later license and explicitly warns that individual source files use other licenses. It points to the source-tree license inventory and says the full LGPL text is available in Debian's common licenses. The notice is a direct installed-path match.

The complete file-level source mapping and exact source archive bytes have not been independently checked. Preserve the full notice and do not reduce the package to a single license based only on its overall-license statement.

### GnuTLS · `libgnutls30`

The notice states that the main library is LGPL-2.1-or-later. GnuTLS Extra, the build system, tests and command-line utilities are GPL-3.0-or-later. Documentation is under the GNU Free Documentation License. The file also records additional component licenses, including BSD, CC0, Expat, Apache-2.0 and dual-license terms for selected code.

This is a multi-license source tree. The package-level runtime binary mapping still needs verification against the exact Debian source package and build/install rules. The full copyright notice is present in both runtime images.

### Kerberos · `krb5`

The common copyright notice begins with the MIT Kerberos project's BSD-style license and includes additional component-specific notices, including OpenVision, FundsXpress, Brian Gladman, and documentation under CC BY-SA 3.0. The notice also includes export-control language. This review records the presence of that text; it is not export-control advice or a legal determination.

The same 63,047-byte notice is installed for each of the four API packages listed above. The source-to-binary mapping for each runtime library still needs confirmation from the exact Debian packaging rules.

## Limitations and decision

- Installed notice bytes were extracted from the exact-head API and Worker audit artifacts and hashed locally.
- Debian source archives and packaging archives were not downloaded and independently verified in this review.
- The glibc notice's stated upstream version (2.23) does not match the installed Debian binary package version (2.36-9+deb12u14). Treat this as an open evidence issue, not as proof that the notice is invalid.
- Direct notice-path presence does not prove that every binary and embedded third-party component has been mapped to the correct license text.
- Package inventory rows remain unresolved. No SPDX expressions or SBOM fields were changed.
- No legal clearance or release approval is claimed.

## Follow-up

1. Reconcile the glibc 2.23 notice header against Debian's exact Bookworm `glibc 2.36-9+deb12u14` source and copyright metadata.
2. Verify the exact source and Debian packaging archives for glibc, libxcrypt, GnuTLS and krb5 by independently checking published hashes.
3. Map runtime binaries and helper files to source components using the exact package build/install rules.
4. Preserve the complete installed notices in all distributed image variants.
5. Only after evidence is complete, review SPDX conclusions separately. Keep unresolved rows unchanged until then.


## Artifact cross-check correction · API and Worker

A second pass against the raw `package-inventory.csv`, `package-notice-map.csv`, and extracted notice files found one additional glibc binary package omitted from the initial summary:

- `libc-bin 2.36-9+deb12u14` is present in both API and Worker inventories.
- It has a direct notice mapping to `usr/share/doc/libc-bin/copyright`.
- The file is byte-identical to `usr/share/doc/libc6/copyright`, SHA-256 `40c7e1f2118531f038ca22999bd976901254e1bc5cd1b0f0211bdd064c599987`, 25,467 bytes.
- Its package inventory row is also marked `NOASSERTION` / `UNRESOLVED LICENSE`.

The notice-map totals are 107 rows for API (105 direct package-path matches and 2 shared-source candidates) and 92 rows for Worker (90 direct matches and 2 shared-source candidates). These counts exceed the package counts because the notice map is not a one-row-per-package table. Package inventory totals remain 106 API and 91 Worker.

This strengthens the glibc evidence discrepancy: both `libc6` and `libc-bin` use the same installed copyright notice whose opening line identifies version 2.23, while both installed binary packages are version `2.36-9+deb12u14`. Keep both package rows unresolved pending reconciliation. The initial table's glibc row should be read as the `libc6` mapping only; `libc-bin` is an additional direct mapping, not a new source license conclusion.
