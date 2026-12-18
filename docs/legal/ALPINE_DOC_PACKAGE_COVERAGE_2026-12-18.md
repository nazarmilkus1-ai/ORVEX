# Alpine documentation-package coverage review

Date: 2026-12-18

## Evidence set

- PR #15 head: `bb9d7c902ae18b63ba53634303bdbe5d62bfcd9d156c74d6d9b6bf670759c5d7`.
- Container Build run: `50231810693`.
- Dashboard audit artifact: `17197567614`.
- Image: `orvex-dashboard:ci`, Alpine 3.21.3.

## Exact audit totals

The final-image audit reports:
- 68 runtime package records.
- 9 extracted legal-text files.
- 5 direct installed-path notice matches.
- 10 shared-source notice candidates.
- 54 packages without direct or shared-source notice matches.
- 63 package rows with exact aports recipe commits, representing 47 distinct commits.
- 454 files indexed from exact-version Alpine `-doc` packages, across 16 source-package origins.

These are inventory and matching results. They are not a legal compatibility determination.

## What the 454-file index contains

The indexed files are concentrated in:
- fontconfig: 229 files.
- libx11: 145 files.
- libunistring: 26 files.
- libxt: 22 files.
- libjpeg-turbo: 10 files.
- libxext: 5 files.
- aom: 3 files.
- libice, libsm, libwebp, libxcb, util-linux: 2 files each.
- gd, libmd, libxau, libxdmcp: 1 file each.

Only 9 source files were classified as license/copyright/patent notice candidates and entered into `apk-doc-notice-map.tsv`. Those 9 rows represent 7 source origins: aom, gd, libjpeg-turbo, libmd, libwebp, libx11, and libxau. The two libjpeg-turbo paths contain identical bytes (same SHA-256), so the map has 9 path rows but 8 unique content hashes.

The remaining 445 indexed files are classified as other documentation. They should not be treated as notices merely because they were included in a `-doc` package.

## Consequence for the previous libpng/TIFF/tzdata review

The exact Dashboard artifact still shows no matching `-doc` notice for:
- `libpng 1.6.47-r0`
- `tiff 4.7.0-r0`
- `tzdata 2025b-r0`

The 454-file index does not include a `libpng-doc`, `tiff-doc`, or `tzdata-doc` source origin. Their final-image installed paths remain:
- libpng: 2 shared-library paths.
- TIFF: 2 shared-library paths.
- tzdata: 603 paths, all under `usr/share/zoneinfo/`.

Do not infer that a notice exists from the general presence of Alpine documentation files. Continue with exact source archive and installed-file evidence for these packages.

## Next review priorities

1. Determine why the 54 no-match packages have no direct/shared-source candidate, grouping by source package and package family.
2. Inspect exact recipe and source provenance for packages with custom LicenseRef expressions, beginning with nginx and its modules, then BusyBox and other runtime components.
3. Keep the libpng, TIFF, and tzdata source archive verification task open. The APKBUILD SHA-512 values are pinned references, not independently recomputed archive hashes.
4. Expand the parser only when a reproducible source-to-notice mapping is supported by package metadata, exact source revision, and byte-level hash checks.

## Release boundary

The Dashboard image remains uncleared for proprietary commercial distribution. This review records evidence gaps and priorities; it is not legal advice or release approval.
