# Alpine xz-libs 5.6.3-r1 source evidence

Audit target: Dashboard runtime image, Alpine 3.21.3 x86_64.
Installed binary package: `xz-libs 5.6.3-r1`.
APK source package: `xz`.
Exact Alpine aports commit from the installed APK database: `0e019d9722d6d8e51ef4658074b2bc736f60b4dc`.
Source recipe: [main/xz/APKBUILD at the exact commit](https://github.com/alpinelinux/aports/blob/0e019d9722d6d8e51ef4658074b2bc736f60b4dc/main/xz/APKBUILD).
Upstream source tag: [Tukaani XZ Utils v5.6.3](https://github.com/tukaani-project/xz/tree/v5.6.3).

## Exact source and installed-file evidence

The pinned Alpine APKBUILD declares:

- `pkgname=xz`, `pkgver=5.6.3`, `pkgrel=1`.
- Aggregate source-package expression: `GPL-2.0-or-later AND 0BSD AND Public-Domain AND LGPL-2.1-or-later`.
- Upstream source archive: `xz-5.6.3.tar.gz`.
- SHA-512: `0f814f4282c87cb74a8383199c1e55ec1bf49519daaf07f7b376cb644770b75cc9257c809b661405fcfd6cda28c54d799c67eb9e169665c35b1b87529468085e`.
- The recipe splits the runtime library into `xz-libs`.

The exact runtime `package-files.csv` maps `xz-libs 5.6.3-r1` to only:

- `usr/lib/liblzma.so.5`
- `usr/lib/liblzma.so.5.6.3`

The upstream v5.6.3 `COPYING` file explicitly states that **liblzma is under the BSD Zero Clause License (0BSD)**. The same file distinguishes the command-line utilities, optional GNU getopt_long, scripts, documentation, build system, and extra directory under other terms. Those aggregate source-package terms do not all apply to the two installed liblzma shared-library paths.

## Disposition

Record 0BSD as an evidence-backed license candidate for the exact `xz-libs 5.6.3-r1` runtime files. Keep the original scanner expression and `NOASSERTION` unchanged; it describes the aggregate source package and is not rewritten by this evidence note. The source-to-binary correlation is based on the exact APK source origin, package version, installed-file ownership list, and upstream tag's file-scope statement.

This is technical provenance evidence, not legal advice or release approval.
