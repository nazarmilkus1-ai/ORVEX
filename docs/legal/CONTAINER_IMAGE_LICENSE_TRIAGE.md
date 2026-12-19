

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


## External runtime notice carry-forward — 19 Dec 2026

Historical PR #15 notice research was reconciled against current PR #16 runtime artifacts. The external provenance map and eight source license/notice texts are restored to the active Dashboard build and copied into the runtime image. Exact source pins, package versions, SHA-256 values, current artifact baselines and unresolved boundaries are recorded in [EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md](EXTERNAL_RUNTIME_NOTICE_EVIDENCE.md). The bundle improves notice delivery only; it does not change SBOM expressions, resolve LicenseRef values, or establish package-wide legal clearance. Rebuild and inspect the exact updated Dashboard artifact before claiming the files are present in the image.