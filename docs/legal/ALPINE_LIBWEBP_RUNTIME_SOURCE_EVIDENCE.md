# Alpine libwebp 1.4.0-r0 runtime source and license evidence

Date: 2026-12-19.

## Audit target

- Image: Dashboard runtime, Alpine 3.21.3 x86_64.
- Runtime packages: `libwebp 1.4.0-r0` and `libsharpyuv 1.4.0-r0`.
- Source package: `libwebp`.
- Exact Alpine aports commit: `9e9632efda29b66bba6f82b0010a94660831760e`.
- Commit message: `main/libwebp: upgrade to 1.4.0`.
- Exact recipe: [APKBUILD at commit 9e9632e](https://github.com/alpinelinux/aports/blob/9e9632efda29b66bba6f82b0010a94660831760e/main/libwebp/APKBUILD).

## Exact source provenance

The pinned APKBUILD declares:

- `pkgname=libwebp`
- `pkgver=1.4.0`
- `pkgrel=0`
- `license="BSD-3-Clause"`
- Upstream archive: `https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.4.0.tar.gz`
- SHA-512: `1217363fbb5c860b17c2ba4612f240f121c74ced6e3e58e8aa61252a9022f59893c5874bfa433cc50a7e65bac1ae2bfa99fa2cede070183b7a467f148cebb0bd`

The upstream source is WebM libwebp tag `v1.4.0`, commit `845d5476a866141ba35ac133f856fa62f0b7445f`: [exact upstream tag](https://chromium.googlesource.com/webm/libwebp/+/v1.4.0).

## Copyright license and patent notice

The upstream `COPYING` file at the exact v1.4.0 tag contains the Google three-condition BSD license, including source and binary redistribution notice requirements and the non-endorsement condition: [COPYING](https://chromium.googlesource.com/webm/libwebp/+/v1.4.0/COPYING).

The upstream README distinguishes this copyright license from the separate `PATENTS` grant. The PATENTS file is an additional intellectual-property grant, not the copyright license. The Alpine recipe installs `PATENTS` and `README.md` in the documentation package path; the exact-version `libwebp-doc 1.4.0-r0` evidence extracted from the audit bundle includes `usr/share/doc/libwebp/PATENTS`, SHA-256 `cc3273e0694ea5896145e0677699b53471b03ea43021ddc50e7923fbb9f5023c`.

## Installed runtime files and source-package split

The exact-head Dashboard `package-files.csv` records these runtime-owned paths:

- `libwebp 1.4.0-r0`: `usr/lib/libwebp.so.7`, `usr/lib/libwebp.so.7.1.9`.
- `libsharpyuv 1.4.0-r0`: `usr/lib/libsharpyuv.so.0`, `usr/lib/libsharpyuv.so.0.1.0`.

The exact Alpine APKBUILD declares `libsharpyuv:_lib` as a subpackage. Its `_lib()` function moves `usr/lib/$subpkgname.so.*` into the matching runtime subpackage. Therefore both runtime packages originate from the same pinned `libwebp 1.4.0` source package, while retaining distinct binary package ownership.

The upstream SharpYUV source file `sharpyuv/sharpyuv.c` explicitly says its code is governed by the root `COPYING` BSD-style license and points separately to `PATENTS`: [sharpyuv.c at v1.4.0](https://chromium.googlesource.com/webm/libwebp/+/v1.4.0/sharpyuv/sharpyuv.c). The remaining SharpYUV source files need a complete source-file inventory correlation before asserting every object in the shared library has identical coverage.

## Disposition

- The exact Alpine recipe and upstream tag support a BSD-3-Clause candidate for the `libwebp 1.4.0-r0` source package.
- The SharpYUV source entry point explicitly references the same root copyright license; this supports a BSD-3-Clause candidate for the `libsharpyuv 1.4.0-r0` component.
- Keep the existing SBOM expressions unchanged. Do not infer that the separate patent grant is a copyright license.
- Complete the source-file-to-object mapping for the two installed shared libraries and retain all required notices before considering the audit closed.

This is technical provenance evidence, not legal advice or release approval. It does not provide independent legal clearance for commercial distribution.
