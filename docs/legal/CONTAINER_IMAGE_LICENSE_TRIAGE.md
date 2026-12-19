

## Exact-head libpng runtime source mapping — PR #7 HEAD 91b4741, 19 Dec 2026

Dashboard artifact `17302840687` from Container Build run `50474784720` records `libpng 1.6.47-r0` from Alpine aports recipe commit `b7f398fb35c0533ad2b0d3b693c09dcb08eb5974`. The APKBUILD pins upstream libpng 1.6.47 source archive SHA-512 `c3de2fa8c4de46bcd9aed559ba85239ceb14e2e84f93001bac3a9e393990a848066b4f06896805e1c202aa077a60150ec3bb077412a4542fc1535bd5065ba462`. The upstream signed v1.6.47 tag resolves to commit `872555f4ba910252783af1507f9e7fe1653be252`.

The exact-head installed-file inventory maps the runtime package to only `usr/lib/libpng16.so.16` and `usr/lib/libpng16.so.16.47.0`. The Alpine recipe splits utilities into `libpng-utils` by moving `usr/bin`; static and development outputs are also separate subpackages.

The upstream v1.6.47 LICENSE and `png.h` contain PNG Reference Library License version 2. The exact upstream `Makefile.am` defines the shared library source set. Core source headers and x86_64 Intel SSE2 implementation headers identify the libpng license. The Alpine recipe also applies the pinned APNG patch; its project metadata identifies the patch project's license as zlib/libpng. Exact binary object provenance and every patched hunk were not independently reconstructed.

**Candidate:** the two installed shared-library paths are consistent with the upstream `Libpng` license. Preserve package inventory values `license_declared=Libpng`, `license_concluded=NOASSERTION`, and `review=MANUAL REVIEW`. This is scoped technical evidence, not legal clearance. Full details: [ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md).


## Exact-head libbz2 runtime source mapping — PR #7 HEAD 9eefe83, 19 Dec 2026

Dashboard artifact `17305415815` from Container Build run `50475740031` records `libbz2 1.0.8-r6` with exactly two installed runtime paths: `usr/lib/libbz2.so.1` and `usr/lib/libbz2.so.1.0.8`. The package source map identifies Alpine source package `bzip2` at aports commit `33283848034c9885d984c8e8697c645c57324938`. Its APKBUILD pins upstream bzip2 1.0.8 archive SHA-512 `083f5e675d73f3233c7930ebe20425a533feedeaaa9d8cc86831312a6581cefbe6ed0d08d2fa89be81082f2a5abdabca8b3c080bf97218a1bd59dc118a30b9f3` and declares `bzip2-1.0.6`.

The APKBUILD defines a separate `libbz2` subpackage that moves the versioned shared objects into the runtime package. Upstream bzip2 1.0.8 manual documents the license applying to both the bzip2 program and associated libbzip2 library. Exact ELF object-to-source mapping and complete patch-effect reconstruction were not performed.

Preserve SBOM values `license_declared=bzip2-1.0.6`, `license_concluded=NOASSERTION`, and `review=MANUAL REVIEW`. Detailed evidence: [ALPINE_LIBBZ2_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBBZ2_RUNTIME_SOURCE_EVIDENCE.md). This is not legal clearance.


## Consolidated review queue — 19 Dec 2026

The exact Dashboard package inventory and grouped remaining work are recorded in [CONTAINER_IMAGE_REVIEW_DISPOSITION.md](CONTAINER_IMAGE_REVIEW_DISPOSITION.md). Baseline: artifact `17305415815` from Container Build run `50475740031`, ZIP SHA-256 `8feaacff93d34f6038c93a4a78d559ef870d53f2bf3d67ffee0a81fb39f169b0`, generated on PR #7 commit `9eefe83f29ae81dff96fc80de97eaf0a1f86502bcc112dea7ce7f42bea0e4fe6`.

The register groups the 35 `MANUAL REVIEW` rows into six with existing scoped evidence and 29 grouped follow-ups; keeps all six `UNRESOLVED LICENSE` rows unchanged; and records 27 `Metadata review` rows without claiming legal clearance. This is a workflow consolidation only. Original SPDX data remains unchanged, and commercial container redistribution remains uncleared.

## Exact-head legal triage refresh — PR #16 HEAD cac8a37, 18 Dec 2026

Evidence source: exact-head Container Build run [50360960573](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50360960573), artifacts API `17255821406`, Worker `17255841238`, Dashboard `17254827618`. ZIP SHA-256 values and scanner totals are recorded in `CONTAINER_IMAGE_LICENSE_AUDIT.md`.

### AOM — Dashboard / Alpine 3.21.3

- Runtime package: `aom-libs 3.11.0-r0`, source origin `aom`, recipe commit `566a03ffbe0922833d0cc76ee4f93a44df5dfb93`.
- Installed files: `usr/lib/libaom.so.3`, `usr/lib/libaom.so.3.11.0`.
- New evidence: exact-version `aom-doc 3.11.0-r0` notice bundle contains the BSD-style `LICENSE` and the separate Alliance for Open Media Patent License 1.0 `PATENTS` file. Both source paths and SHA-256 hashes are preserved in the artifact's `apk-doc-notice-map.tsv` and consolidated notice bundle.
- Candidate interpretation: the prior missing-notice gap is reduced. The patent file is separate patent evidence; it does not replace the copyright license. The installed ELF object's source-file/license composition is still not proven by the package file list or source recipe alone.
- Disposition: keep `LicenseRef-AND AND BSD-2-Clause AND LicenseRef-custom` unchanged and retain manual review. Do not mark cleared.

### libmd — all three runtime images

- Dashboard: Alpine `libmd 1.1.0-r0`, source origin `libmd`, recipe commit `73e716067b9edc32c4cc7818cb7d206e57fdde15`; installed files `libmd.so.0` and `libmd.so.0.1.0`. Exact-version `libmd-doc 1.1.0-r0` contributes `/usr/share/licenses/libmd/COPYING` (SHA-256 `4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6`).
- API and Worker: Debian `libmd0 1.0.4-2`; installed files `libmd.so.0` and `libmd.so.0.0.5`; direct package-owned `usr/share/doc/libmd0/copyright` is present in each image.
- The extracted source copyright text distinguishes BSD-3-Clause default and sha2, BSD-2-Clause rmd160 and md2, public-domain md4/md5/sha1, Beerware helper, and ISC manual pages. The runtime artifact lists the shared library paths but does not provide ELF symbol or object-level evidence tying the compiled shared object to the relevant source stanzas.
- Disposition: notice availability improved, but source-to-binary license scope remains open. Preserve the original SPDX expressions and manual-review status in all images.

### tzdata — Debian vs Alpine

- API and Worker: Debian `tzdata 2026f-0+deb12u1` has a direct package-owned copyright file. It declares `Files: *` and `License: public-domain`, and the runtime package file inventory confirms the timezone data paths. Record this as direct notice evidence; preserve original SPDX `LicenseRef-public-domain` / `NOASSERTION` until reviewed.
- Dashboard: Alpine `tzdata 2025b-r0` maps to exact aports commit `c4a545b4457088daf2edfe933fecbaa8eeb774a4`. The runtime file inventory contains timezone data, but no corresponding notice is present in the runtime image or extracted exact-version -doc notice bundle. The source recipe metadata's Public-Domain declaration is not enough to establish delivered notice coverage.
- Disposition: Debian evidence is present; Alpine tzdata remains unresolved. Do not transfer the Debian notice conclusion to the Alpine package.

### Remaining legal status

This exact-head refresh improves evidence for AOM, libmd, and Debian tzdata. It does not close the file-level mapping for the AOM/libmd shared objects, the Alpine tzdata notice gap, or the wider Debian mixed-license review (GCC runtime, glibc, GnuTLS, Kerberos, libxcrypt and related packages). Original SPDX expressions remain unchanged. No commercial-distribution clearance is established.

## Exact-head legal evidence refresh — PR #16 HEAD 42855ed, 19 Dec 2026

Source: final-runtime artifacts from successful Container Build run [50396264106](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50396264106). All 11 check-runs passed on exact head 42855edb90169eaca92e0c099a3140c05a2b80de3375ddf2279894c9cd851a64.

| Image | Artifact ID | Runtime packages | NOASSERTION | Unresolved LicenseRef | No usable expression | Manual-review flags | Direct notice matches | Shared-source candidates | No direct/shared match |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| API / Debian 12 | 17270758157 | 106 | 19 | 79 | 21 | 103 | 104 | 2 | 0 |
| Worker / Debian 12 | 17270957286 | 91 | 14 | 68 | 15 | 89 | 89 | 2 | 0 |
| Dashboard / Alpine 3.21.3 | 17270234236 | 68 | 0 | 9 | 6 | 41 | 5 | 9 | 54 |

The API and Worker notice-map entries are copyright notices, not license-text or patent-notice coverage. Their unresolved Debian package families still include GCC runtime / Runtime Library Exception scope, glibc, GnuTLS, Kerberos, libxcrypt and related mixed-license packages. Dashboard AOM and libmd shared-object source-to-file scope and Alpine tzdata notice evidence remain open. The Dashboard bundle includes 7 license-text and 3 patent-notice mappings; these are evidence categories, not a clearance count.

Artifact ZIP SHA-256 values: API 6348f262ebc64b03dc8686d026dd3b90ec43b41b6ffed5505832b9429ab7d541; Worker cf8ee5b38c7f18595b8b8cf3cf791f2e419d075daecafa00992b3de177fc70a3; Dashboard 73435eeb880ead9bbe4c33bf2319899b1a0765c3f84f9b9055cf8b6215bad130.

No SPDX expressions were changed. No commercial distribution clearance is established. Keep the release blocked on legal review; do not treat successful image builds or a complete SBOM as license approval.


## External runtime notice carry-forward — 19 Dec 2026

The latest PR #7 evidence package is carried into this integration: eight source-pinned notice texts, a 12-row manifest, and SHA-256 validation tests. PR #16 preserves its own exact-head package findings and non-root Dashboard Dockerfile hardening. See [EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md](EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md) for source pins, package scope, artifact checks and remaining legal limits. Notice delivery does not resolve any LicenseRef, establish binary-to-source scope, or grant distribution clearance. Rebuild and inspect the exact PR #16 image artifact before treating these files as delivered.
