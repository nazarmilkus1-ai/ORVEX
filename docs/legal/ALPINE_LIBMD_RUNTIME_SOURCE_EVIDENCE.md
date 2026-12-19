# Alpine libmd Runtime Source Evidence

## Scope

This note records source and package evidence for the Dashboard runtime image entry `libmd 1.1.0-r0`. It is a provenance and notice-correlation record, not legal advice, an independent legal opinion, or a complete binary-to-source reproducibility analysis.

## Exact runtime inventory

The exact-head Dashboard image audit artifact records these files for `libmd 1.1.0-r0`:

- `usr/lib/libmd.so.0`
- `usr/lib/libmd.so.0.1.0`

The runtime image's package inventory records the package as `libmd 1.1.0-r0`. Its package notice map associates the package with the `libmd-doc` notice package. The installed notice file is `/usr/share/licenses/libmd/COPYING`; its SHA-256 in the artifact is:

`4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6`

## Alpine source package provenance

Alpine aports 3.21-stable recipe:

- Path: `main/libmd/APKBUILD`
- Package: `libmd`
- Version/release: `1.1.0-r0`
- Declared package expression: `BSD-3-Clause AND BSD-2-Clause AND ISC AND Beerware AND Public Domain`
- Source archive: `https://archive.hadrons.org/software/libmd/libmd-1.1.0.tar.xz`
- Pinned SHA-512: `5d0da3337038e474fae7377bbc646d17214e72dc848a7aadc157f49333ce7b5ac1456e45d13674bd410ea08477c6115fc4282fed6c8e6a0bf63537a418c0df96`

The recipe installs the source `COPYING` document into `/usr/share/licenses/libmd` and splits development and documentation subpackages.

## Shared-library build source set

The upstream 1.1.0 `src/Makefile.am` defines `libmd.la` from:

- `md2.c`
- `md4.c`
- `md5.c`
- `rmd160.c`
- `sha1.c`
- `sha2.c`
- generated helper wrappers: `md2hl.c`, `md4hl.c`, `md5hl.c`, `rmd160hl.c`, `sha1hl.c`, `sha224hl.c`, `sha256hl.c`, `sha384hl.c`, `sha512hl.c`, and `sha512_256hl.c`.

Each generated helper wrapper is produced from `src/helper.c` by substituting the relevant header and algorithm identifiers. The build file lists these wrappers in `libmd_la_SOURCES`, so the helper source contributes to the shared library build.

## Source-level notice mapping

The source `COPYING` file is DEP-5 formatted. Its stanzas map the shared-library source set as follows:

| Source files | Notice/license in COPYING |
| --- | --- |
| `src/md2.c` | NetBSD two-clause BSD variant |
| `src/md4.c` | Public domain |
| `src/md5.c` | Public domain |
| `src/rmd160.c` | BSD-2-Clause |
| `src/sha1.c` | Public domain |
| `src/sha2.c` | BSD-3-Clause variant, Aaron D. Gifford |
| `src/helper.c` and generated helper wrappers | Beerware |

The wildcard stanza applies BSD-3-Clause to files not covered by a more specific stanza. The generated wrappers are derived from `src/helper.c`; their source provenance therefore includes the Beerware notice. The separate ISC stanza covers manual pages (`man/rmd160.3`, `man/sha1.3`, and `man/sha2.3`), not the shared-library source list above.

This mapping explains why the Alpine package-level expression includes more than one license family. The package expression also covers the split documentation/development package contents and must not be narrowed based only on the runtime library file list.

## Limits and disposition

- The package inventory proves the two installed shared-library paths and package version.
- Alpine's pinned source archive checksum establishes the package's declared source archive identity.
- The build manifest identifies the upstream source files used for the shared library.
- DEP-5 stanzas identify notices for those source files.
- No ELF section/symbol-to-object provenance report or independent rebuild comparison was produced. This record therefore does not claim bit-for-bit binary provenance or legal clearance.
- Preserve the original SBOM package-level license expression and all generated `NOASSERTION` / LicenseRef values. Do not replace them with a narrower inferred expression.
- Keep the complete installed `COPYING` notice available in the final image's legal notices.

## References

- Alpine aports 3.21-stable: `https://github.com/alpinelinux/aports/blob/3.21-stable/main/libmd/APKBUILD`
- Upstream source archive: `https://archive.hadrons.org/software/libmd/libmd-1.1.0.tar.xz`
- Upstream source mirror, release 1.1.0: `https://github.com/pexip/os-libmd/tree/f57886b480d5b311fd6acb20983c09b8966490a4`
- Source build manifest: `https://github.com/pexip/os-libmd/blob/f57886b480d5b311fd6acb20983c09b8966490a4/src/Makefile.am`
