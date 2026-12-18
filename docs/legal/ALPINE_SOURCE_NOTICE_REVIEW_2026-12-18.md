# Alpine runtime source and notice review

Date: 2026-12-18

## Scope

This review uses the Dashboard runtime audit artifact from Container Build run `50178954484`, exact image build commit `de9100c93c84c231d0eef44f8f9cd1ad2bb973122e0285dd611eeb517e909dc2`, artifact `17173377854`.

The artifact reports Alpine 3.21.3 and package versions:
- `libpng 1.6.47-r0`
- `tiff 4.7.0-r0`
- `tzdata 2025b-r0`

The audit ZIP's `package-files.csv` provides the installed-file evidence below. Alpine APKBUILD files provide exact package recipe commits and upstream source URLs/checksums. Upstream license files were inspected at the exact source revisions cited below. The source archives themselves were not downloaded and re-hashed in this review, so the source archive checksum values below are recorded from the pinned APKBUILD, not independently recomputed.

## Installed-file evidence

| Package | Installed paths in final image | Count | Result |
|---|---|---:|---|
| `libpng 1.6.47-r0` | `usr/lib/libpng16.so.16`, `usr/lib/libpng16.so.16.47.0` | 2 | Runtime library only. No package-owned license text was found in the image. |
| `tiff 4.7.0-r0` | `usr/lib/libtiff.so.6`, `usr/lib/libtiff.so.6.1.0` | 2 | Runtime library only. No package-owned license text was found in the image. |
| `tzdata 2025b-r0` | 603 paths, all under `usr/share/zoneinfo/` | 603 | Runtime package contains timezone data files only. No package-owned license text was found in the image. |

### Important tzdata packaging correction

The exact APKBUILD defines a `utils()` subpackage that moves `usr/bin` and `usr/sbin` out of the main `tzdata` package. Its main `package()` function installs zoneinfo data, tables, and leap-second data. The final-image package file list confirms that the installed `tzdata` package contains only paths under `usr/share/zoneinfo/`.

Therefore, do not attribute the `zic`, `zdump`, or `posixtz` executables to the main `tzdata 2025b-r0` runtime package. The tzcode and POSIXTZ archives are build inputs; the utilities are assigned to the separate `tzdata-utils` subpackage. This corrects the earlier broad reading of the APKBUILD's `package()` function.

## Exact Alpine recipe evidence

### libpng

- APKBUILD: [Alpine aports commit b7f398fb35c0533ad2b0d3b693c09dcb08eb5974](https://github.com/alpinelinux/aports/blob/b7f398fb35c0533ad2b0d3b693c09dcb08eb5974/main/libpng/APKBUILD)
- Package metadata: `pkgname=libpng`, `pkgver=1.6.47`, `pkgrel=0`, `license=Libpng`.
- Source archive: `https://downloads.sourceforge.net/libpng/libpng-1.6.47.tar.gz`
- APKBUILD SHA-512: `c3de2fa8c4de46bcd9aed559ba85239ceb14e2e84f93001bac3a9e393990a848066b4f06896805e1c202aa077a60150ec3bb077412a4542fc1535bd5065ba462`
- The recipe creates `libpng-doc`, but the final image has only the shared library files listed above.
- Upstream license source: [pnggroup/libpng commit 872555f4ba910252783af1507f9e7fe1653be252, LICENSE](https://github.com/pnggroup/libpng/blob/872555f4ba910252783af1507f9e7fe1653be252/LICENSE).
- The upstream file identifies PNG Reference Library License version 2 for modern libpng releases and preserves historical license text for older releases.
- Candidate notice: the complete upstream `LICENSE` file is the appropriate source notice candidate for this exact upstream release. Do not rewrite the SBOM's `Libpng` expression based on this finding alone.

### TIFF

- APKBUILD: [Alpine aports commit cb62264d3973d8a6ffb6b9b97ddf44705183bd54](https://github.com/alpinelinux/aports/blob/cb62264d3973d8a6ffb6b9b97ddf44705183bd54/main/tiff/APKBUILD)
- Package metadata: `pkgname=tiff`, `pkgver=4.7.0`, `pkgrel=0`, `license=libtiff`.
- Source archive: `https://download.osgeo.org/libtiff/tiff-4.7.0.tar.gz`
- APKBUILD SHA-512: `a77a050d1d8777c6d86077c3c26e8d35f98717fe14bb3c049e2b82fbfbb374e96f83a0c1ff67ffb21591a9a7abf0d3e18c3d7695c96939326cc19a9712dd2492`
- The recipe creates `tiff-doc`; the final image contains only the two libtiff shared-library paths listed above.
- Upstream license source inspected: [libsdl-org/libtiff commit 9dff73bebc5661f2dace6f16e14cf9e857172f4e, LICENSE.md](https://github.com/libsdl-org/libtiff/blob/9dff73bebc5661f2dace6f16e14cf9e857172f4e/LICENSE.md).
- The file contains the LibTIFF license and its required copyright/permission notice.
- The cited GitHub repository is a source mirror. Before treating this as a fully verified source-to-binary mapping, compare its license bytes with the exact OSGeo source archive identified by the APKBUILD and checksum.

### tzdata

- APKBUILD: [Alpine aports commit c4a545b4457088daf2edfe933fecbaa8eeb774a4](https://github.com/alpinelinux/aports/blob/c4a545b4457088daf2edfe933fecbaa8eeb774a4/main/tzdata/APKBUILD)
- Package metadata: `pkgname=tzdata`, `pkgver=2025b`, `pkgrel=0`, `license=Public-Domain`.
- Main runtime data archive: `https://www.iana.org/time-zones/repository/releases/tzdata2025b.tar.gz`
- APKBUILD SHA-512: `7d83741f3cae81fac8131994b43c55b6da7328df18b706e5ee40e9b3212bc506e6f8fc90988b18da424ed59eff69bce593f2783b7b5f18eb483a17aeb94258d6`
- The same recipe also downloads tzcode and POSIXTZ sources to build the utilities subpackage. The main runtime package's installed paths show only zoneinfo data, not those utilities.
- Upstream timezone license source: [eggert/tz commit 7e1145bfdb9630c127841dc8ce808a937a300938, LICENSE](https://github.com/eggert/tz/blob/7e1145bfdb9630c127841dc8ce808a937a300938/LICENSE).
- The upstream notice says that, unless otherwise specified, tz code and data are public domain. It identifies BSD-licensed exceptions for `date.c`, `newstrftime.3`, and `strftime.c`. These are not listed as installed paths in the main tzdata runtime package.
- Candidate conclusion: the upstream public-domain statement is consistent with the main package's zoneinfo-data-only file inventory. Preserve the source notice as provenance, but keep the SBOM's `LicenseRef-Public-Domain` unchanged until the exact source archive and included data files are reconciled.

## Remaining work

1. Compare the exact libpng source archive against the pinned APKBUILD SHA-512 and verify the root `LICENSE` bytes from that archive.
2. Compare the exact OSGeo TIFF source archive against its pinned SHA-512; verify `LICENSE.md` from that archive rather than relying only on a mirror.
3. Compare the exact tzdata 2025b source archive against its pinned SHA-512 and verify the data-file license scope. Keep the tzcode/POSIXTZ utility source review separate from the main runtime package.
4. Add the verified license texts to the Dashboard runtime notice directory and audit the resulting image paths. Do not claim a complete package-level license conclusion until the exact archive and file mapping are confirmed.
5. Keep the Dashboard image uncleared for proprietary commercial distribution while other unresolved packages and notice gaps remain.

## Evidence boundaries

- APKBUILD recipe commits pin package build instructions, not installed binary bytes.
- The SHA-512 values above are copied from the exact APKBUILD source declarations; this review did not independently hash the source archives.
- Installed path lists prove which files belong to each package in the audited image, not which exact source files generated every binary.
- Scanner review flags are investigation markers, not findings of license incompatibility.
- This is a technical evidence record, not legal advice or release approval.
