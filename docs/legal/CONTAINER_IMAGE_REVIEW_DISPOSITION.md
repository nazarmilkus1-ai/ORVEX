# Container image license review disposition register

Date: 2026-12-19  
Repository: `nazarmilkus1-ai/ORVEX`  
Scope: final-runtime Dashboard image, Alpine 3.21.3  
Evidence baseline: Dashboard audit artifact `17305415815`, produced by Container Build run `50475740031` on PR #7 commit `9eefe83f29ae81dff96fc80de97eaf0a1f86502bcc112dea7ce7f42bea0e4fe6`. ZIP SHA-256: `8feaacff93d34f6038c93a4a78d559ef870d53f2bf3d67ffee0a81fb39f169b0`.

## Decision

Stop treating every package as a separate research task. Use this grouped register as the remaining technical-review queue. Keep the generated SBOM unchanged. Do not replace `NOASSERTION`, `LicenseRef-*`, or scanner review labels with guessed conclusions.

This register is a workflow disposition, not a legal opinion. It does not grant license compatibility, redistribution, or proprietary/commercial distribution clearance.

## Inventory totals

| Scanner review label | Packages | Disposition |
|---|---:|---|
| `MANUAL REVIEW` | 35 | 6 have scoped source evidence recorded; 29 remain grouped for follow-up |
| `UNRESOLVED LICENSE` | 6 | Keep unresolved pending approved identifier mapping |
| `Metadata review` | 27 | Retain source metadata and inventory; no separate package-by-package source reconstruction in this cycle |
| **Total** | **68** | Exact package inventory from the artifact above |

## A. Existing scoped evidence. Keep manual review

The following six packages already have dedicated technical evidence documents. Do not repeat their source research in this cycle:

- `aom-libs 3.11.0-r0` — AOM source and separate patent notice.
- `libbz2 1.0.8-r6` — bzip2 source archive and runtime shared-library scope.
- `libjpeg-turbo 3.0.4-r0` — runtime shared-library scope versus the separate TurboJPEG subpackage.
- `libmd 1.1.0-r0` — source-file license notices and mixed terms.
- `libpng 1.6.47-r0` — shared-library scope and APNG patch limitation.
- `xz-libs 5.6.3-r1` — liblzma runtime paths and source-level mixed-license expression.

References: `ALPINE_AOM_RUNTIME_SOURCE_EVIDENCE.md`, `ALPINE_LIBBZ2_RUNTIME_SOURCE_EVIDENCE.md`, `ALPINE_LIBJPEG_TURBO_RUNTIME_SOURCE_EVIDENCE.md`, `ALPINE_LIBMD_RUNTIME_SOURCE_EVIDENCE.md`, `ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md`, and `ALPINE_XZ_LIBS_SOURCE_EVIDENCE.md`.

## B. Remaining manual review. Grouped queue

These 29 package rows remain under the scanner's `MANUAL REVIEW` label. Resolve them by source family or shared upstream notice, not one isolated package at a time:

- **Alpine base and command utilities (8):** `alpine-baselayout`, `alpine-baselayout-data`, `apk-tools`, `busybox`, `busybox-binsh`, `musl-utils`, `scanelf`, `ssl_client`.
- **TLS, network, and internationalization (11):** `ca-certificates`, `ca-certificates-bundle`, `curl`, `libcurl`, `libgcrypt`, `libgpg-error`, `libidn2`, `libintl`, `gettext-envsubst`, `geoip`, `libunistring`.
- **Graphics, fonts, and image formats (3):** `freetype`, `libgd`, `tiff`.
- **X11 and terminal libraries (5):** `libice`, `libncursesw`, `libx11`, `libxpm`, `ncurses-terminfo-base`.
- **XML processing (1):** `libxslt`.
- **Compression (1):** `zstd-libs`.

A group can be closed as a documentation task only when its exact package/source versions, runtime file scope, and required notices are recorded. Otherwise keep it explicitly open. Do not infer that a source-package license applies to every binary in a split package.

## C. Unresolved SPDX identifiers. Keep unchanged

- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`

The five runtime COPYRIGHT documents and upstream package provenance are documented in `NGINX_PACKAGE_SOURCE_EVIDENCE.md`. Their scanner identifiers `LicenseRef-2-clause`, `LicenseRef-BSD-like`, and `LicenseRef-license` remain unresolved. Do not replace them with a guessed SPDX expression.

- `tzdata 2025b-r0`

The Alpine recipe and installed zoneinfo file scope support a Public-Domain candidate, but the artifact's `LicenseRef-Public-Domain` remains unchanged pending an approved identifier mapping.

## D. Metadata review only

The 27 rows labeled `Metadata review` in the source artifact are:

`alpine-keys`, `alpine-release`, `brotli-libs`, `c-ares`, `fontconfig`, `libavif`, `libbsd`, `libcrypto3`, `libdav1d`, `libedit`, `libexpat`, `libpsl`, `libsharpyuv`, `libsm`, `libssl3`, `libuuid`, `libwebp`, `libxau`, `libxcb`, `libxdmcp`, `libxext`, `libxml2`, `libxt`, `musl`, `nghttp2-libs`, `pcre2`, `zlib`.

This is the scanner's inventory classification, not a statement that these packages have received independent legal review. Preserve their declared metadata and generated notices.

## Exit criteria for this PR workstream

1. Re-run the dependency-lock, parser, SBOM, image-build, and staging checks on the latest relevant code head.
2. Confirm this register and the detailed evidence documents are linked from the main container audit index.
3. Keep unresolved SPDX identifiers and incomplete source-to-binary mappings explicit.
4. Record commercial container redistribution as **not cleared** until a qualified legal review resolves compatibility and notice obligations.
5. Do not hold the reproducible-build and staging work hostage to a claim of legal clearance that this engineering audit cannot provide.

No production deployment or PR merge is performed by this document.
