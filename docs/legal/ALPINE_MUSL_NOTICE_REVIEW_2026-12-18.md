# Alpine musl runtime notice review

**Review date:** 2026-12-18  
**Runtime image:** `orvex-dashboard:ci`, Alpine 3.21.3  
**Exact runtime artifact:** Container Build run `50240390009`, artifact `17199647245`  
**Exact PR head reviewed:** `86ea5aad939e027dc9afd19990e2999bba314307d2d0aab70c16832780a2af28`

## Scope and exact runtime rows

The exact-head Dashboard artifact reports two package rows without direct installed-path notice matches:

| Binary package | Version | Source origin | Declared package license |
|---|---|---|---|
| `musl` | `1.2.5-r9` | `musl` | `MIT` |
| `musl-utils` | `1.2.5-r9` | `musl` | `MIT AND BSD-2-Clause AND GPL-2.0-or-later` |

Installed paths recorded by the artifact:

- `musl`: `lib/ld-musl-x86_64.so.1`, `lib/libc.musl-x86_64.so.1`.
- `musl-utils`: `sbin/ldconfig`, `usr/bin/getconf`, `usr/bin/getent`, `usr/bin/iconv`, `usr/bin/ldd`.

Both package rows remain `NO_DIRECT_MATCH`. The audit's exact-version `-doc` inventory does not contain a musl-origin legal notice.

## Pinned Alpine recipe

The installed APK database maps both binary packages to Alpine aports recipe commit:

`efd4d5df7be0ea48d98512671f676fc5ceb14899`

Pinned recipe: [main/musl/APKBUILD](https://github.com/alpinelinux/aports/blob/efd4d5df7be0ea48d98512671f676fc5ceb14899/main/musl/APKBUILD)

Recipe facts:
- Source version: musl 1.2.5.
- Upstream source archive: `https://musl.libc.org/releases/musl-1.2.5.tar.gz`.
- Pinned SHA-512: `7bb7f7833923cd69c7a1a9b8a5f1784bfd5289663eb6061dcd43d583e45987df8a68a1be05d75cc1c88a3f5b610653d1a70f4a9cff4d8f7fd41ae73ee058c17c`.
- Main package declares `MIT`.
- `utils()` subpackage overrides its license to `MIT AND BSD-2-Clause AND GPL-2.0-or-later`.
- `package()` invokes upstream `make install`; the recipe does not explicitly install the upstream `COPYRIGHT` file.
- The subpackage moves the generated `usr/bin` directory and installs Alpine-provided `getconf.c`, `getent.c`, `iconv.c`, and `ldconfig`.

The source archive was not independently downloaded and hashed in this review. The pinned checksum is recorded as recipe evidence, not as an independently verified archive digest.

## Upstream musl notice

The upstream musl 1.2.5 source tree mirror has a `COPYRIGHT` file at tag `v1.2.5`:

[ifduyue/musl v1.2.5 COPYRIGHT](https://github.com/ifduyue/musl/blob/v1.2.5/COPYRIGHT)

It states that musl as a whole is under the standard MIT license and records additional third-party code/license details, including:
- TRE regular-expression implementation under a 2-clause BSD license.
- Math-library contributions with individual source-file notices and permissive terms.
- Android/Bionic-derived ARM memcpy under a 2-clause BSD license.
- Other specifically attributed implementations and their terms.

This is direct evidence of the upstream source-tree notice text at the tag. It does not independently prove that the Alpine-pinned source archive bytes are identical to the mirror tag, or that the exact archive was used without source changes.

## musl-utils file-level review

The exact pinned Alpine recipe's auxiliary source files were inspected:

- `getconf.c`: carries NetBSD Foundation copyright and a 2-clause BSD redistribution notice. Binary redistribution requires reproducing the notice and disclaimer in documentation and/or other distribution materials.
- `getent.c`: carries NetBSD Foundation copyright and the same 2-clause BSD redistribution conditions, including binary notice reproduction.
- `iconv.c`: identifies copyright © 2011 Rich Felker and GPL version 2 or later.
- `ldconfig`: shell script with no explicit license header in the pinned recipe file.
- `ldd`: generated in the package function from a short shell heredoc; no separate notice is declared in the recipe.

The recipe's aggregate `musl-utils` license expression aligns with the distinct MIT/BSD/GPL license families declared or visible in the source material. Do not reduce this to a single MIT license.

## Installation and notice-delivery finding

The upstream musl 1.2.5 Makefile's `install` target depends on `install-libs`, `install-headers`, and `install-tools`; it does not list `COPYRIGHT` as an installed target. Alpine's pinned `package()` function does not add a separate copy of `COPYRIGHT`. The exact runtime file inventory and doc-package notice map show no direct or shared notice path for either `musl` or `musl-utils`.

For `musl-utils`, the NetBSD-derived utility sources explicitly require the binary redistribution notice in accompanying materials. This is a concrete notice-delivery candidate that needs to be incorporated into the product's third-party notice bundle with attribution and disclaimer preserved. The GPLv2-or-later notice for `iconv` also needs its corresponding complete license text in the distribution materials.

For the main `musl` package, the upstream `COPYRIGHT` is the source-tree notice candidate. Verify the exact source archive and decide how the complete upstream notice, including third-party attributions, is included in the Dashboard distribution.

## Decision

- Keep both runtime rows unresolved for release review.
- Do not alter scanner SPDX expressions based only on this review.
- Do not mark the packages cleared based on a mirror tag alone.
- Before clearance, independently retrieve the exact `musl-1.2.5.tar.gz`, verify the recipe SHA-512, and compare the archive's `COPYRIGHT` to the pinned upstream tag.
- Preserve the NetBSD BSD-2-Clause notices for `getconf` and `getent`, the GPL-2.0-or-later notice for `iconv`, and review the generated `ldd` and `ldconfig` scripts' provenance.
- Map each notice to the specific binary package(s) and include the complete applicable notice text in the shipped third-party notices. A package-level source origin alone is not sufficient evidence for release clearance.

This is a technical source/notice trace, not legal advice or a release approval.
