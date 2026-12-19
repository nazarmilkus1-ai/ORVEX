# ORVEX runtime package-to-license evidence map

Date: 2026-12-11
Evidence: final runtime SBOMs and extracted legal-text files from Container Build run [48873022868](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48873022868), commit `fcf4f0bcaf8528caa628bda2bd982cd9cff23c08d52d1b3154bb812b93fd5159`.

## How to read this map

The package version and Debian source-package family come from each SPDX package PURL. The cited copyright file is the exact file extracted from that same runtime image. Candidate terms below describe the relevant source notice, not a final package-wide SPDX conclusion. Debian copyright files often contain multiple file-level licenses. The mapping from every installed binary file to a source-file stanza is still outstanding.

Do not replace the original `LicenseRef` or `NOASSERTION` fields in the SBOM with these candidates until file ownership and scope are verified.

## API and Worker. Debian Bookworm runtime

| Installed binary package | Exact version | Source package family | Extracted evidence | Evidence-backed interpretation |
|---|---|---|---|---|
| `debian-archive-keyring` | `2023.3+deb12u2` | `debian-archive-keyring` | `notices/0013_usr_share_doc_debian-archive-keyring_copyright` | Key material is stated to have no copyright; support files are GPL-2-or-later. Mixed package. |
| `gcc-12-base`, `libgcc-s1`, `libstdc++6` | `12.2.0-14+deb12u1` | `gcc-12` | `notices/0019_usr_share_doc_gcc-12-base_copyright` | GCC source notice includes GPL-3-or-later and runtime-library exceptions/other separately licensed files. Do not assign one blanket expression to all three binary packages. |
| `libc6`, `libc-bin` | `2.36-9+deb12u14` | `glibc` | `notices/0034_usr_share_doc_libc6_copyright` | Main C library is LGPL-2.1-or-later; associated utilities are GPL-2-or-later; embedded components have separate terms. |
| `libcrypt1` | `1:4.4.33-2` | `libxcrypt` | Runtime audit extracted package notice; source/file-level mapping remains open. | Notice identifies LGPL-2.1-or-later overall and lists individual BSD/public-domain files. Do not flatten exceptions. |
| `libgcrypt20` | `1.10.1-3+deb12u1` | `libgcrypt20` | `notices/0044_usr_share_doc_libgcrypt20_copyright` | Notice contains multiple grants and file-specific exceptions. Exact library-file stanza mapping remains open. |
| `libgnutls30` | `3.7.9-2+deb12u7` | `gnutls28` | `notices/0046_usr_share_doc_libgnutls30_copyright` | Main library and utilities/docs have different license terms. Confirm installed shared-object scope before assigning a single expression. |
| `libgssapi-krb5-2`, `libk5crypto3`, `libkrb5-3`, `libkrb5support0` | `1.20.1-2+deb12u5` | `krb5` | `notices/0054_usr_share_doc_libkrb5support0_copyright` | MIT-style terms cover substantial portions; individual files and documentation have additional terms. Map each installed shared object to the relevant source stanza. |
| `librtmp1` | `2.4+20151223.gitfa8646d.1-2+b2` | `rtmpdump` | Extracted package notice is present in API artifact; exact source-file mapping remains open. | LGPL candidate appears in the notice. Verify the library source-file stanza before assigning a package expression. |
| `libselinux1` | `3.4-1+b6` | `libselinux` | Extracted package notice is present in API and Worker artifacts. | Notice includes public-domain material; confirm the exact installed shared-library files and any exceptions. |
| `libsemanage-common`, `libsemanage2` | `3.4-1`, `3.4-1+b5` | `libsemanage` | Extracted package notice is present in API and Worker artifacts. | LGPL-2.1-or-later candidate for the library; package support files require separate scope review. |
| `libssh2-1` | `1.10.0-3+deb12u1` | `libssh2` | `notices/0079_usr_share_doc_libssh2-1_copyright` | The notice explicitly assigns BSD3 to `Files: *` and `debian/*`. Strong BSD-3-Clause candidate for this package version. |
| `libtasn1-6` | `4.19.0-2+deb12u1` | `libtasn1` | `notices/0082_usr_share_doc_libtasn1-6_copyright` | The notice explicitly says the library is LGPL-2.1-or-later; build system, tests, and command-line tools are GPL-3-or-later. This runtime binary package contains the library. |
| `tzdata` | `2026f-0+deb12u1` | `tzdata` | `notices/0101_usr_share_doc_tzdata_copyright` | The IANA time-zone database is stated to be public domain. |

The same Debian package versions and source families appear in both API and Worker runtime SBOMs. API additionally contains `curl` and its runtime dependencies; those require their own package-level review.

## Dashboard. Alpine runtime

The Dashboard SBOM and image audit are retained in artifact `orvex-container-audit-dashboard`. The image audit extracted five Nginx-related copyright files. The prior triage identifies Nginx and its packaged modules at Alpine version `1.27.5-r1` (njs `1.27.5.0.8.10-r1`) as BSD-2-Clause candidates for the covered code. The exact module-to-source-file mapping remains open. Alpine `tzdata 2025b-r0` has no matching extracted copyright file and remains unresolved.

## Outstanding exact mapping work

1. Obtain the exact Debian and Alpine source package archives matching the installed binary package versions.
2. Compare source manifests and copyright `Files:` patterns with the installed files from each image.
3. Record every installed file, owning binary package, source package/version, applicable copyright stanza, and license text hash.
4. Check whether the corresponding source and notice obligations apply to ORVEX's planned distribution model.
5. Keep original SBOM license expressions unchanged until this evidence table is complete.

This is a technical evidence map, not legal advice or commercial distribution clearance.
