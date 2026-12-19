# Alpine libbz2 runtime source evidence

## Scope

This note records source and notice evidence for the exact Dashboard runtime package `libbz2 1.0.8-r6` found in the final image audit artifact for PR #7 HEAD `9eefe83f29ae81dff96fc80de97eaf0a1f86502bcc112dea7ce7f42bea0e4fe6`.

This is package/source correlation evidence. It is not a complete binary-to-source provenance analysis, legal opinion, or distribution clearance.

## Exact installed runtime files

The Dashboard artifact `17305415815` contains these package-owned paths:

- `usr/lib/libbz2.so.1`
- `usr/lib/libbz2.so.1.0.8`

The inventory identifies package `libbz2`, version `1.0.8-r6`, source package `bzip2`. No CLI executable is listed as owned by this runtime subpackage in the package file inventory.

## Alpine source recipe

- Alpine aports repository: `alpinelinux/aports`
- Exact recipe commit: `33283848034c9885d984c8e8697c645c57324938`
- Recipe path: `main/bzip2/APKBUILD`
- Recipe URL: https://github.com/alpinelinux/aports/blob/33283848034c9885d984c8e8697c645c57324938/main/bzip2/APKBUILD
- Package version/release: `1.0.8-r6`
- Declared license token: `bzip2-1.0.6`
- Upstream source: `https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz`
- Pinned source archive SHA-512: `083f5e675d73f3233c7930ebe20425a533feedeaaa9d8cc86831312a6581cefbe6ed0d08d2fa89be81082f2a5abdabca8b3c080bf97218a1bd59dc118a30b9f3`

The APKBUILD defines a separate `libbz2` subpackage. Its function moves the versioned shared objects from the main package into the runtime subpackage. The recipe builds both the shared-library target (`Makefile-libbz2_so`) and the regular package build. It also applies the listed Alpine patches before building. The installed-file inventory confirms only the two shared-library paths above for this subpackage.

## Upstream license and notice

The upstream bzip2 1.0.8 manual identifies the program, associated `libbzip2` library, and documentation as copyright © 1996–2019 Julian Seward. It gives the bzip2/libbzip2 license terms, including source-notice retention, accurate origin attribution, marking altered source versions, and restrictions on using the author's name for endorsement.

- Versioned upstream manual: https://www.sourceware.org/bzip2/manual/manual.html
- Upstream release page: https://www.sourceware.org/bzip2/downloads.html
- Version 1.0.8 license text is also published in the upstream release source tree.

The Alpine recipe's `bzip2-1.0.6` license token is the package metadata identifier for these bzip2/libbzip2 terms; do not silently replace it with a different SPDX identifier.

## Remaining limitations

- The package recipe and installed package file list correlate the runtime subpackage with the upstream bzip2 1.0.8 source archive, but do not prove the exact source-file composition of the final ELF shared object.
- The APKBUILD applies several patches. This note records their pinned hashes from the recipe but does not reconstruct every patch hunk's effect on the shared-library object.
- No ELF build-id/source-object mapping or independent reproducible binary comparison was performed.
- The exact runtime file list does not establish that every upstream source file or notice is present in the image's redistributed notice set.

## SBOM handling

Keep the original SBOM values unchanged:

- `license_declared=bzip2-1.0.6`
- `license_concluded=NOASSERTION`
- `review=MANUAL REVIEW`

Do not promote the candidate license mapping to a legal conclusion based only on this note.
