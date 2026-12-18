# Debian crypto, transport and SELinux runtime notice review · 2026-12-18

## Scope and evidence

Reviewed the API and Worker Debian 12 runtime audit artifacts from Container Build run [50251241409](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50251241409), produced for PR #15 commit `6b04ea3a9d015af61e0ae483f1088f717c0c7f5ec45deae685f3ca64a4e649ad`.

This report records installed notice files and their content. The source archives and Debian packaging archives were not downloaded and independently hashed. No legal clearance is claimed.

## Verified notice files

| Package | Version | Runtime artifact(s) | Notice SHA-256 |
|---|---|---|---|
| `libgcrypt20` | `1.10.1-3+deb12u1` | API, Worker | `95db2f9da663f2bfe2aabe9c72fce9d6c9ae767b912f397d7823f50bd55a1a7d` |
| `libtasn1-6` | `4.19.0-2+deb12u1` | API, Worker | `572ad60ad184d8f52c6dc66d83a61a68f137db560b3452ce00588c9ecf128a65` |
| `libselinux1` | `3.4-1+b6` | API, Worker | `641806738b0c6a3d03168c2649e6b94205198bb66cd557e6bae3a20b71c9bb0b` |
| `libsemanage-common` | `3.4-1` | API, Worker | `e00e6a86c598f9e24ced0180a70a5f2f2e45e133d93adf2b17ce8a06ce4b1b51` |
| `libsemanage2` | `3.4-1+b5` | API, Worker | same notice as `libsemanage-common` |
| `librtmp1` | `2.4+20151223.gitfa8646d.1-2+b2` | API | `4302abcc1ea1b6cbe8d19c79b892acf78878030220210707c19006828866207c` |
| `libssh2-1` | `1.10.0-3+deb12u1` | API | `98978241c573785aa7c8504e399bb66cfb3c40c1f20507a0d3c7580bfbf9d8d4` |
| `tzdata` | `2026f-0+deb12u1` | API, Worker | `cb61132bc0fc7b26ef5a82ee18b2fb644a1362f4f286ed980ff22e408471f59a` |

All listed files were found at package-specific paths under `/usr/share/doc/<package>/copyright`. Hashes were computed from extracted artifact bytes. The same file hashes were observed in both images where the package is installed.

## License content observations

### libgcrypt20

The notice describes the library as LGPL-2.1-or-later and its manual/tools as GPL-2.0-or-later. It also carries a substantial `LICENSES` contribution-notice section. That section includes BSD-3-Clause, X11, public-domain and additional special notices, including OCB patent-license text and a CRYPTOGAMS/assembly notice.

Do not represent the complete source package with a single license expression based only on the library's headline license. Preserve the full copyright notice and verify which files from the source package are included in the runtime binary package.

### libtasn1-6

The notice distinguishes the library (LGPL-2.1-or-later) from build system, tests and command-line tools (GPL-3.0-or-later). It also contains documentation under GFDL 1.3. The Debian runtime package is the library package, not `libtasn1-bin`, but the exact runtime source-file mapping still needs confirmation from Debian's source packaging and build rules.

### libselinux1

The notice describes the libselinux library as public-domain software, but the same notice also includes separate GPL and LGPL license text for other components/files. Do not apply the public-domain statement indiscriminately to every file in the source tree. The exact library source file set and package build mapping remain to be checked.

### libsemanage-common and libsemanage2

Both runtime packages carry an identical 1,830-byte notice. It states LGPL-2.1-or-later for libsemanage and also includes separate GPL-2 text. The common notice is a direct installed-path match for both package names, but the mapping of each binary/data file to its source component has not been independently reconstructed.

### librtmp1

The notice distinguishes the rtmpdump programs (GPL-2.0-or-later) from the librtmp library (LGPL-2.1-or-later). The runtime package is the library package. Keep the program license text in the distributed notice, but do not assign the program's GPL terms to the shared library without source-file evidence.

### libssh2-1

The Debian copyright-format notice identifies the upstream files and Debian packaging files under BSD-3-Clause. It contains the full BSD-3-Clause conditions and disclaimer. The notice is present in the API image. Exact source archive and file-level verification remain outstanding.

### tzdata

The installed 375-byte Debian copyright-format notice identifies the IANA time-zone database as public domain. This finding applies to the packaged database content described by the notice. Verify the exact package source and any separately shipped helper scripts before broadening the conclusion beyond the runtime data.

## Status and limitations

- These packages appear as `UNRESOLVED LICENSE` in the audit inventory despite direct installed-path notice matches. The scanner's `NOASSERTION` and LicenseRef values are not legal determinations.
- The notice files are present and byte hashes are verified. This does not prove every shipped binary, embedded component, or data file has been mapped to the right license.
- Source archives, Debian `.dsc` files and Debian packaging archives were not independently downloaded and verified.
- No SPDX or SBOM fields were changed.
- No legal clearance or release approval is claimed.

## Follow-up

1. Verify Debian source and packaging archive hashes for each source package.
2. Map runtime files to exact source files using Debian package build/install rules.
3. Separate runtime library licensing from source-tree tools, tests and documentation where the package split supports it.
4. Preserve the complete notice files in all distributed images.
5. Reassess SPDX conclusions only after source mapping and archive integrity checks are complete.
