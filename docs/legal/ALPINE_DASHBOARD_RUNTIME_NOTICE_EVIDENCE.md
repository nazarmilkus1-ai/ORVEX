# Alpine Dashboard runtime license evidence — 19 Dec 2026

## Scope and artifact

This note records a file-level review of the exact Dashboard runtime audit bundle from Container Build run `50469928231`.

- PR #7 head: `fcd470f758a77274754308095012d31a268876a6b25fa19dfdd8b62e8b29aad6`.
- Runtime: Alpine 3.21.3 x86_64.
- Artifact: `orvex-container-audit-dashboard`, ID `17302152575`.
- Artifact ZIP digest: `sha256:cf68f9a74a68029a6f145bcd4a6759a1938c243f31bce7a152213f8bccd5d21e`.

The audit bundle contains 68 runtime packages and 1,362 installed paths. The exact package-owned runtime files below were read from `package-files.csv`. Exact-version documentation files were indexed from the corresponding Alpine `-doc` packages. A documentation package is evidence about its source package, not proof that every component in the runtime binary has the same license.

## Exact-version documentation evidence

| Runtime package | Version | Exact-version documentation package | Extracted document | SHA-256 |
|---|---|---|---|---|
| `aom-libs` | `3.11.0-r0` | `aom-doc 3.11.0-r0` | `usr/share/doc/aom/LICENSE` | `4764a286d8b2faeaf42f4418e7d7a28d58fc8fd4d00a3d0a7f44b0a4099de7f2` |
| `aom-libs` | `3.11.0-r0` | `aom-doc 3.11.0-r0` | `usr/share/doc/aom/PATENTS` | `661fb8e504744e95587b556b94a58343448300606a41bea8c7a9b97125696e61` |
| `libmd` | `1.1.0-r0` | `libmd-doc 1.1.0-r0` | `usr/share/licenses/libmd/COPYING` | `4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6` |
| `libjpeg-turbo` | `3.0.4-r0` | `libjpeg-turbo-doc 3.0.4-r0` | `usr/share/doc/libjpeg-turbo/LICENSE.md` | `e548c96c0c09397c94b5c5531836c02ff2c403f1f2b130cad8e3ec9439b5a7cc` |
| `libjpeg-turbo` | `3.0.4-r0` | `libjpeg-turbo-doc 3.0.4-r0` | `usr/share/licenses/libjpeg-turbo/LICENSE.md` | same content/hash |
| `libwebp` | `1.4.0-r0` | `libwebp-doc 1.4.0-r0` | `usr/share/doc/libwebp/PATENTS` | `cc3273e0694ea5896145e0677699b53471b03ea43021ddc50e7923fbb9f5023c` |

The `libwebp` document above is a patent notice, not a copyright license. The current harvested `libwebp-doc` evidence does not include the upstream copyright license text.

## Installed runtime file correlation and disposition

### AOM

The runtime package owns only:

- `usr/lib/libaom.so.3`
- `usr/lib/libaom.so.3.11.0`

The exact-version `aom-doc` package provides a two-condition BSD-style `LICENSE` and a separate `PATENTS` grant. The patent notice is not a copyright license. The inventory's `LicenseRef-custom` remains unresolved, and the package's aggregate expression also contains `LicenseRef-AND`. The available evidence does not yet map every installed library component to the relevant license text or establish the scope of the patent grant.

**Disposition:** retain the exact license and patent documents in the notice bundle. Do not replace the original SPDX expression or conclude package-wide BSD licensing.

### libmd

The runtime package owns only:

- `usr/lib/libmd.so.0`
- `usr/lib/libmd.so.0.1.0`

The exact-version `COPYING` file contains multiple DEP-5-style file stanzas. The package inventory includes BSD-2-Clause, BSD-3-Clause, ISC, Beerware, and public-domain terms, represented partly by custom identifiers. The existence of one package-wide `COPYING` file does not establish which stanza covers the two installed library paths.

**Disposition:** preserve the original composite SPDX expression. A follow-up must correlate the installed library implementation files to the exact upstream source-file patterns before recording any narrower conclusion.

### libjpeg-turbo

The runtime package owns only:

- `usr/lib/libjpeg.so.8`
- `usr/lib/libjpeg.so.8.3.2`

The exact-version `LICENSE.md` describes IJG terms, a modified BSD-style three-condition license, and zlib terms, including attribution and notice conditions. The package inventory declares `BSD-3-Clause AND IJG AND Zlib`.

**Disposition:** the documentation is consistent with the package metadata, but file-to-component mapping for the installed shared library remains open. Keep the original SPDX expression unchanged.

### libwebp and libsharpyuv

The runtime packages own:

- `libwebp 1.4.0-r0`: `usr/lib/libwebp.so.7`, `usr/lib/libwebp.so.7.1.9`.
- `libsharpyuv 1.4.0-r0`: `usr/lib/libsharpyuv.so.0`, `usr/lib/libsharpyuv.so.0.1.0`.

The package inventory declares BSD-3-Clause for both. The exact-version documentation artifact currently exposes only `libwebp/PATENTS`, which is a patent notice and cannot substantiate the copyright-license expression. The source origin is shared (`libwebp`), but the installed shared-library paths still need to be correlated to the upstream source files and copyright notice.

**Disposition:** retain BSD-3-Clause as package metadata only. Do not treat the patent file as a copyright license or claim file-level confirmation until the exact source notice and mapping are recorded.

## Other exact-head findings

- `tzdata 2025b-r0`: the exact runtime inventory contains 603 paths, all under `usr/share/zoneinfo/`. The exact Alpine recipe evidence is recorded in `ALPINE_TZDATA_SOURCE_EVIDENCE.md`.
- `xz-libs 5.6.3-r1`: the runtime inventory contains only `usr/lib/liblzma.so.5` and `usr/lib/liblzma.so.5.6.3`. The 0BSD candidate is recorded in `ALPINE_XZ_LIBS_SOURCE_EVIDENCE.md`.
- Five NGINX packages use the external NGINX package repository, not Alpine aports. Their exact package-source evidence is recorded in `NGINX_PACKAGE_SOURCE_EVIDENCE.md`.

## Audit counts for this exact artifact

- Runtime packages: 68.
- Declared `NOASSERTION`: 0.
- Unresolved `LicenseRef` terms: 9.
- Packages without a usable license expression: 6.
- Manual-review flags: 41.
- Packages with direct installed-path notice matches: 5.
- Packages with shared-source notice candidates: 9.
- Packages without direct or shared-source notice matches: 54.
- Exact-version Alpine `-doc` sources indexed: 7.
- Files indexed from those documentation packages: 454.

These are inventory and review indicators, not counts of incompatible packages. Notice presence and package metadata do not prove legal compatibility or distribution clearance.

## Next work

1. Retrieve and preserve the exact upstream copyright/license file for libwebp 1.4.0, then correlate both libwebp shared libraries and libsharpyuv to source files.
2. Map AOM's two installed library paths to upstream source-file patterns and review the separate patent grant.
3. Map libmd's two installed library paths to the exact DEP-5 stanzas.
4. Map libjpeg-turbo's installed library paths to the exact upstream source components and conditions.
5. Keep all original SBOM expressions unchanged until each mapping is reviewed.

This is technical provenance evidence, not legal advice or release approval. The Dashboard image remains uncleared for proprietary commercial distribution pending the remaining source-to-binary, notice, and compatibility review.
