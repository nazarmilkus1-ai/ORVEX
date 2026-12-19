# Alpine libjpeg-turbo runtime source evidence

Date: 19 Dec 2026

## Scope

This record reviews the exact Dashboard final-runtime artifact produced by Container Build run `50472118513` on PR #7 head `82252227dab5966981799b13a121d87e23375368e47d136118d71c05dbeedd3c`.

The artifact is `orvex-container-audit-dashboard`, ID `17303770874`. Its `package-files.csv` records exactly two paths for runtime package `libjpeg-turbo 3.0.4-r0`:

- `usr/lib/libjpeg.so.8`
- `usr/lib/libjpeg.so.8.3.2`

No `libturbojpeg.so.*` path is assigned to this runtime package in the exact-head inventory.

## Exact Alpine packaging source

- Alpine aports commit: [30b4b4d47dba66db916d78a58ea7a4639447a04f](https://github.com/alpinelinux/aports/commit/30b4b4d47dba66db916d78a58ea7a4639447a04f), commit message `main/libjpeg-turbo: upgrade to 3.0.4`.
- Recipe: [main/libjpeg-turbo/APKBUILD at that commit](https://github.com/alpinelinux/aports/blob/30b4b4d47dba66db916d78a58ea7a4639447a04f/main/libjpeg-turbo/APKBUILD).
- Alpine metadata declares `BSD-3-Clause AND IJG AND Zlib`.
- Upstream source archive: `libjpeg-turbo-3.0.4.tar.gz`.
- APKBUILD SHA-512: `04d37d65131f7ab8586507fe6520452e791e9b8d72a08cf52f81279450b4c6b8a5b49ff3e14e358d3c32cb5666b6d4576d1e16895af8213a1761464de5dc9d31`.

## Upstream version-pinned scope evidence

- Upstream tag [3.0.4](https://github.com/libjpeg-turbo/libjpeg-turbo/tree/3.0.4) resolves to commit `f29eda648547b36aa594c4116c7764a6c8a079b9`.
- Exact-version [LICENSE.md](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.0.4/LICENSE.md) states that the IJG license applies to the libjpeg API library and associated programs. It separately states that the Modified 3-clause BSD license applies to the TurboJPEG API library and associated programs, and the build/test system. It also states that SIMD source code bears the zlib license, whose terms are subsumed by the IJG terms in the context of the overall libjpeg API library.
- The exact-version [shared library build definition](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.0.4/sharedlib/CMakeLists.txt) defines the shared target as `jpeg`, assembled from `JPEG_SOURCES` plus SIMD objects, and installs that target as the libjpeg API library.
- Alpine's APKBUILD builds the shared and static variants, then defines a separate `libturbojpeg()` subpackage that moves `usr/lib/libturbojpeg.so.*` out of the main package. The exact-head runtime inventory confirms that the audited main package contains only the `libjpeg.so` paths and does not contain the TurboJPEG shared library.

## Scoped candidate interpretation

For the two installed `libjpeg.so` paths in this exact runtime package, upstream's component-scope statement supports an **IJG candidate**. SIMD source incorporated into the libjpeg API library is described by upstream as zlib-licensed, with those zlib terms subsumed by the IJG terms for that library context.

The separate Modified BSD-3-Clause scope is stated for the TurboJPEG API and associated programs. Alpine splits the TurboJPEG shared library into `libturbojpeg`, and that shared library is absent from the audited runtime package. This supports treating the Modified BSD-3-Clause scope as not present in this specific main-package runtime file set. It does not change the package-level SBOM expression.

The exact-version `LICENSE.md` is harvested from `libjpeg-turbo-doc 3.0.4-r0` and included in the generated `NOTICE-ALPINE-OS-PACKAGES.txt` bundle. That document contains the upstream binary-distribution IJG attribution requirement and its requested attribution wording. This record does not independently certify the legal sufficiency or presentation of the final notice bundle.

## Limits and disposition

- The evidence correlates the exact Alpine package split, installed runtime paths, upstream target definition, and upstream-declared component license scope.
- It is not an ELF section/symbol or object-file-to-source-file provenance map. The compiled `JPEG_SOURCES` and architecture-selected SIMD object list have not been reconstructed from the final binary.
- Preserve the original SBOM expression `BSD-3-Clause AND IJG AND Zlib`; do not normalize or replace it with the narrower runtime candidate.
- Preserve the complete exact-version `LICENSE.md` in the notice bundle.
- This is technical evidence only, not legal advice, independent legal review, or distribution clearance.

## References

- [Alpine aports exact recipe commit](https://github.com/alpinelinux/aports/commit/30b4b4d47dba66db916d78a58ea7a4639447a04f)
- [Upstream 3.0.4 tag commit](https://github.com/libjpeg-turbo/libjpeg-turbo/tree/3.0.4)
- [Upstream 3.0.4 LICENSE.md](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.0.4/LICENSE.md)
- [Upstream shared library target definition](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.0.4/sharedlib/CMakeLists.txt)
