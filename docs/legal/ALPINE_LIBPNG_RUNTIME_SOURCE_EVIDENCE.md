# Alpine libpng runtime source evidence

Date: 2026-12-19

## Scope

This note records technical source and installed-file evidence for the Dashboard runtime package `libpng 1.6.47-r0` in Alpine 3.21.3, x86_64. It is a candidate mapping only. It does not change the SPDX inventory or provide legal clearance.

## Exact runtime artifact

- Container Build run: `50474784720`
- PR #7 audited commit: `91b474135da9c6a62b9d5f77933f0d28606c04278a3fff6d9e3ddce0cc2ea853`
- Dashboard audit artifact: `17302840687`
- Artifact ZIP SHA-256: `acebf7a69afa01727ea60efac6b9ef79cd864fad1e8861cb6cac614f71cecd33`
- Runtime package: `libpng 1.6.47-r0`
- Alpine source package: `libpng`
- Alpine aports recipe commit: `b7f398fb35c0533ad2b0d3b693c09dcb08eb5974`
- Exact recipe: [main/libpng/APKBUILD](https://github.com/alpinelinux/aports/blob/b7f398fb35c0533ad2b0d3b693c09dcb08eb5974/main/libpng/APKBUILD)
- Recipe license metadata: `Libpng`
- Upstream source: `libpng 1.6.47`
- Upstream tag: [v1.6.47](https://github.com/pnggroup/libpng/tree/v1.6.47)
- Annotated tag object: `7d08dbab979e579c5ab98da0eaf7f05af48b2ee6`
- Tag resolves to source commit: `872555f4ba910252783af1507f9e7fe1653be252`
- Upstream release source archive: `libpng-1.6.47.tar.gz`
- APKBUILD-pinned source archive SHA-512: `c3de2fa8c4de46bcd9aed559ba85239ceb14e2e84f93001bac3a9e393990a848066b4f06896805e1c202aa077a60150ec3bb077412a4542fc1535bd5065ba462`
- APKBUILD also pins `libpng-1.6.47-apng.patch.gz` (SHA-512 `5ea0e661f83a1966791eef3479ad7496787d3bc9eb6911475384da1c027444b1158bdb0f169d400ee9e1444c93e2bf435a4d8eb411901dd8e839b059baf9f38d`) and `libpng-fix-arm-neon.patch` (SHA-512 `0a5efa609bda4c2a38f5110b7287020a5f9dc81583f2b05a951d897a18ce62ea80350baf52daa3d02f20dff51bbc177b3af317ab7bbc09eb23a3c252600414a5`).

## Installed runtime paths

The exact-head `package-files.csv` contains exactly two paths owned by `libpng 1.6.47-r0`:

- `usr/lib/libpng16.so.16`
- `usr/lib/libpng16.so.16.47.0`

No utility executable is owned by this runtime package. The exact APKBUILD defines `libpng-doc`, `libpng-static`, `libpng-dev`, and `libpng-utils` subpackages. Its `utils()` function moves `usr/bin` to the separate `libpng-utils` package. The audited runtime package is therefore the shared library package, not the utility package or development/static subpackages.

## Upstream license and library build scope

The exact upstream v1.6.47 `LICENSE` and `png.h` contain the **PNG Reference Library License version 2**. The three conditions require accurate origin attribution, clear marking of altered source versions, and retention of the copyright notice in source or altered-source distributions. Product documentation acknowledgment is appreciated but not required.

The upstream `Makefile.am` defines the shared `libpng16.la` target from the core library source modules (`png.c`, `pngerror.c`, `pngget.c`, `pngmem.c`, `pngpread.c`, `pngread.c`, `pngrio.c`, `pngrtran.c`, `pngrutil.c`, `pngset.c`, `pngtrans.c`, `pngwio.c`, `pngwrite.c`, `pngwtran.c`, and `pngwutil.c`) plus public/private headers and generated configuration. On x86_64, the build definition also conditionally includes the Intel SSE2 implementation files when that optimization is enabled. The core source headers and Intel SSE2 source headers explicitly state that the code is released under the libpng license and refer to the disclaimer and license in `png.h`.

The Alpine recipe applies the version-matched APNG patch. The SourceForge project metadata identifies the APNG patch project license as zlib/libpng; its exact patch hash is pinned by the Alpine recipe above. This review has not independently reconstructed every patched hunk against the final binary.

## Candidate mapping and limits

**Candidate:** the two installed `libpng16.so` runtime paths are consistent with the upstream PNG Reference Library License version 2 (`Libpng`) for the shared library sources listed by the exact upstream build definition.

Keep the original package inventory unchanged:

- `license_declared = Libpng`
- `license_concluded = NOASSERTION`
- `review = MANUAL REVIEW`

The evidence establishes exact package/source versions, the installed runtime path set, the source build target and upstream license declarations. It is not an ELF object-to-source proof, a complete review of the applied patch, a legal opinion, or commercial distribution clearance. Preserve the full upstream license notice in the distribution materials and retain the unresolved review state pending independent review.
