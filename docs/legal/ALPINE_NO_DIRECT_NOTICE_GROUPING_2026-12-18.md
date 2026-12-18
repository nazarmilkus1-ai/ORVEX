# Alpine runtime packages without direct notice-path matches

**Audit artifact:** `orvex-container-audit-dashboard`  
**Workflow run:** `50236150530`  
**Commit under test:** `40ed28fe00c142b10a7f4d9ce2bc838a406de8b8b033de6e7823e973867295b4`  
**Image:** `orvex-dashboard:ci`, Alpine 3.21.3

## Result

The exact-head artifact reports **54 runtime package rows** with `NO_DIRECT_MATCH`, grouped into **45 APK source-package origins**. This is a path-matching result, not proof that a package has no license or that the image is non-compliant. Shared-source candidates and notices outside indexed paths still require review.

## Grouped inventory

| APK source origin | Package rows | Runtime packages |
|---|---:|---|
| `busybox` | 3 | busybox, busybox-binsh, ssl_client |
| `alpine-baselayout` | 2 | alpine-baselayout, alpine-baselayout-data |
| `ca-certificates` | 2 | ca-certificates, ca-certificates-bundle |
| `curl` | 2 | curl, libcurl |
| `gettext` | 2 | gettext-envsubst, libintl |
| `musl` | 2 | musl, musl-utils |
| `ncurses` | 2 | libncursesw, ncurses-terminfo-base |
| `openssl` | 2 | libcrypto3, libssl3 |
| `alpine-base` | 1 | alpine-release |
| `alpine-keys` | 1 | alpine-keys |
| `apk-tools` | 1 | apk-tools |
| `bzip2` | 1 | libbz2 |
| `c-ares` | 1 | c-ares |
| `dav1d` | 1 | libdav1d |
| `expat` | 1 | libexpat |
| `fontconfig` | 1 | fontconfig |
| `freetype` | 1 | freetype |
| `geoip` | 1 | geoip |
| `libavif` | 1 | libavif |
| `libbsd` | 1 | libbsd |
| `libedit` | 1 | libedit |
| `libgcrypt` | 1 | libgcrypt |
| `libgpg-error` | 1 | libgpg-error |
| `libice` | 1 | libice |
| `libidn2` | 1 | libidn2 |
| `libpng` | 1 | libpng |
| `libpsl` | 1 | libpsl |
| `libsm` | 1 | libsm |
| `libunistring` | 1 | libunistring |
| `libxcb` | 1 | libxcb |
| `libxdmcp` | 1 | libxdmcp |
| `libxext` | 1 | libxext |
| `libxml2` | 1 | libxml2 |
| `libxpm` | 1 | libxpm |
| `libxslt` | 1 | libxslt |
| `libxt` | 1 | libxt |
| `nghttp2` | 1 | nghttp2-libs |
| `pax-utils` | 1 | scanelf |
| `pcre2` | 1 | pcre2 |
| `tiff` | 1 | tiff |
| `tzdata` | 1 | tzdata |
| `util-linux` | 1 | libuuid |
| `xz` | 1 | xz-libs |
| `zlib` | 1 | zlib |
| `zstd` | 1 | zstd-libs |

## Focus review: BusyBox family

The exact installed APK database maps `busybox`, `busybox-binsh`, and `ssl_client` to source origin `busybox`, all using aports recipe commit `9c49608930ef6a9936750e9e39edec56b3db9cd5`.

The pinned recipe at [main/busybox/APKBUILD](https://github.com/alpinelinux/aports/blob/9c49608930ef6a9936750e9e39edec56b3db9cd5/main/busybox/APKBUILD):
- declares `license="GPL-2.0-only"`;
- creates the `busybox-doc`, `ssl_client`, and `busybox-binsh` subpackages from the same source recipe;
- installs `/bin/busybox` in the main package, `/usr/bin/ssl_client` in `ssl_client`, and `/bin/sh` as a symlink in `busybox-binsh`;
- does not show an explicit `LICENSE` or `COPYING` install command in its package functions.

The runtime artifact's package file inventory lists:
- `busybox`: `bin/busybox` plus its configuration/script paths;
- `busybox-binsh`: `bin/sh`;
- `ssl_client`: `usr/bin/ssl_client`.

The artifact contains no direct notice-path match for any of these three rows. The pinned APKBUILD is strong evidence for the source package's declared license and subpackage relationships, but it does **not** establish the exact upstream source archive contents or the license text's presence/absence in the produced APK. The source archive checksum is recorded in the APKBUILD; it has not been independently downloaded and verified in this review. Do not mark the three rows cleared yet.

## Existing evidence to preserve

- The audit artifact includes exact installed-package file mappings and APK source-origin/recipe-commit mappings.
- The package notice map reports only exact package-owned notice paths as direct matches. A source origin grouping does not itself prove shared source or license applicability.
- The runtime image includes 9 extracted legal-text files. Nginx and its modules have direct `COPYRIGHT` files; the NJS and QuickJS license files are separately mapped as source-notice candidates.
- Exact-version Alpine `-doc` package indexing covers 454 files from 16 source origins. Only 9 legal-named paths were mapped in the current notice map; ordinary manuals are not automatically legal notices.
- `libpng`, `tiff`, and `tzdata` still have no direct/shared notice candidate in the current artifact. Their recipe/source metadata is not a substitute for validating the exact source archive and the installed runtime's applicable license.

## Recommended review sequence

1. **BusyBox family:** obtain and hash the exact source archive, inspect its license/copyright material, and establish which text must accompany the three runtime APK rows. Then map the evidence to each package separately.
2. **Core libc and crypto families:** review `musl`, `openssl`, and `libgcrypt` using exact source-package metadata and installed paths. Keep each binary package row traceable.
3. **Certificate and network families:** inspect `ca-certificates`, `curl`/ `libcurl`, `nghttp2`, `c-ares`, and `libpsl`.
4. **Graphics and XML families:** inspect `fontconfig`, `freetype`, `libpng`, `tiff`, `libavif`, `dav1d`, `libxml2`, and `libxslt`.
5. **Remaining single-package origins:** resolve by exact APK recipe commit and package file list; do not infer license coverage from a package name or a scanner expression alone.

## Scope and decision

This document is a triage index for the 54 no-direct-match rows in this exact artifact. It does not alter SPDX expressions, declare packages cleared, or approve a release. Any new mapping must cite the exact notice bytes, their source origin, the package's installed-file evidence, and the reason the notice applies to that package.
