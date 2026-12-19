

## Exact-head libpng runtime source mapping — PR #7 HEAD 91b4741, 19 Dec 2026

Dashboard artifact `17302840687` from Container Build run `50474784720` records `libpng 1.6.47-r0` from Alpine aports recipe commit `b7f398fb35c0533ad2b0d3b693c09dcb08eb5974`. The APKBUILD pins upstream libpng 1.6.47 source archive SHA-512 `c3de2fa8c4de46bcd9aed559ba85239ceb14e2e84f93001bac3a9e393990a848066b4f06896805e1c202aa077a60150ec3bb077412a4542fc1535bd5065ba462`. The upstream signed v1.6.47 tag resolves to commit `872555f4ba910252783af1507f9e7fe1653be252`.

The exact-head installed-file inventory maps the runtime package to only `usr/lib/libpng16.so.16` and `usr/lib/libpng16.so.16.47.0`. The Alpine recipe splits utilities into `libpng-utils` by moving `usr/bin`; static and development outputs are also separate subpackages.

The upstream v1.6.47 LICENSE and `png.h` contain PNG Reference Library License version 2. The exact upstream `Makefile.am` defines the shared library source set. Core source headers and x86_64 Intel SSE2 implementation headers identify the libpng license. The Alpine recipe also applies the pinned APNG patch; its project metadata identifies the patch project's license as zlib/libpng. Exact binary object provenance and every patched hunk were not independently reconstructed.

**Candidate:** the two installed shared-library paths are consistent with the upstream `Libpng` license. Preserve package inventory values `license_declared=Libpng`, `license_concluded=NOASSERTION`, and `review=MANUAL REVIEW`. This is scoped technical evidence, not legal clearance. Full details: [ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md](ALPINE_LIBPNG_RUNTIME_SOURCE_EVIDENCE.md).
