# Debian GCC runtime notice review · 2026-12-18

## Scope and evidence

Reviewed the exact-head Container Build audit artifacts from PR #15 head `1f44a144553305af0d5cfc045b5dd2e8a576b554c94e53ed74e1695190a81010`, run [50248941409](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50248941409).

The API image artifact is `17205386320`. The Worker image artifact is `17204514932`. Both are Debian 12 (bookworm) runtime images and contain the same GCC runtime package versions:

- `gcc-12-base 12.2.0-14+deb12u1`
- `libgcc-s1 12.2.0-14+deb12u1`
- `libstdc++6 12.2.0-14+deb12u1`

The audit reports these package rows with `NOASSERTION` declared license and the same unresolved `LicenseRef-da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3` conclusion. Do not treat that scanner output as a legal conclusion.

## Runtime notice evidence

Both image artifacts contain the extracted runtime file:

`/usr/share/doc/gcc-12-base/copyright`

SHA-256 of the exact extracted file from API artifact `17205386320`:

`da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3`

The file is 68,194 bytes. It is the direct installed-path notice match for `gcc-12-base`. The audit maps `libgcc-s1` and `libstdc++6` to the same notice as `SHARED_SOURCE_PACKAGE_CANDIDATE`, not as direct package-path matches.

The notice identifies the Debian source package as `gcc-12` and describes the split between compiler, base, and runtime-library packages. Its runtime-library section explicitly lists `libgcc` and `libstdc++-v3` under GPL version 3 or later with GCC Runtime Library Exception 3.1. The same file also contains separate license texts and notices for other GCC source components. Do not collapse the complete file to one license expression.

Runtime paths recorded by the image inventory include:

- `libgcc-s1`: `lib` and `usr/share/doc/libgcc-s1`.
- `libstdc++6`: `usr/lib/x86_64-linux-gnu/libstdc++.so.6`, `usr/lib/x86_64-linux-gnu/libstdc++.so.6.0.30`, `usr/share/doc/libstdc++6`, and GCC GDB helper files.

## Upstream package identity

Debian's Bookworm package records identify both `libgcc-s1` and `libstdc++6` as built from source package `gcc-12`, version `12.2.0-14+deb12u1`. The Debian package pages describe `libgcc-s1` as the GCC support library and `libstdc++6` as the GNU C++ runtime library:

- [Debian libgcc-s1 package](https://packages.debian.org/bookworm/libgcc-s1)
- [Debian libstdc++6 package](https://packages.debian.org/bookworm/libstdc%2B%2B6)

A public Debian Bookworm image inventory independently lists the source-package download metadata:

- `gcc-12_12.2.0-14+deb12u1.dsc`, SHA-256 `3aed0b189189c744dc9f4b74798a51d3e512ea85e492568db788a927c88e20ba`.
- `gcc-12_12.2.0.orig.tar.gz`, size 87,090,343 bytes, SHA-256 `b8298be16aeeb96a889c6afed0a8e2241b47452e89cc81fe65ea849d5c740fcb`.
- `gcc-12_12.2.0-14+deb12u1.debian.tar.xz`, SHA-256 `59f7f7763a0c355e3f27ff9e7ac80d06382b29939361a87e7b139226bfe7402e`.

Reference: [docker-library/repo-info Debian Bookworm slim inventory](https://github.com/docker-library/repo-info/blob/master/repos/debian/local/bookworm-slim.md). These are published source-package metadata values, not an independent verification of downloaded archive bytes.

## Limitations and decision

- The exact source archive and Debian packaging archive were not downloaded and independently hashed in this environment. The attempted download of the `.dsc` failed.
- The extracted runtime copyright file is verified by its SHA-256 and exact image path. This establishes notice presence in the image, not complete file-level license coverage for every binary and helper file.
- The two shared-source mappings for `libgcc-s1` and `libstdc++6` remain candidates. The package-specific source-to-binary file mapping still needs confirmation from the exact Debian source packaging rules.
- The GCC copyright file includes multiple license families and exceptions. Preserve the complete notice; do not simplify SPDX expressions from the copyright file alone.
- No SBOM or SPDX fields were changed. No legal clearance or release approval is claimed.

Status: `gcc-12-base` has a verified direct notice file in both runtime images. `libgcc-s1` and `libstdc++6` have shared-source notice candidates. All three package rows remain under review pending source archive verification and package-specific mapping.


## Exact-head refresh · PR #15 head 8d55f80 · 2026-12-18

The latest Container Build run `50302559836` produced fresh API and Worker audit bundles for head `8d55f80c89b07b53e1c527c403a1abebed1bd2efba6f05c4fe1a0c4db95c1b49`.

The current `package-inventory.csv` in both bundles confirms the same three package rows and exact versions:

| Package | Version | Declared license | Concluded license |
|---|---|---|---|
| `gcc-12-base` | `12.2.0-14+deb12u1` | `NOASSERTION` | `LicenseRef-da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3` |
| `libgcc-s1` | `12.2.0-14+deb12u1` | `NOASSERTION` | same unresolved LicenseRef |
| `libstdc++6` | `12.2.0-14+deb12u1` | `NOASSERTION` | same unresolved LicenseRef |

Both current artifacts still contain the 68,194-byte `/usr/share/doc/gcc-12-base/copyright` file. The package inventory does not show a license conclusion improvement. Existing source-to-binary mapping limits therefore remain active.

### Current source identity corroboration

Debian's current Bookworm package page identifies `gcc-12 12.2.0-14+deb12u1` and exposes the matching source-package set: the `.dsc`, upstream source archive and Debian packaging archive. Debian Sources independently indexes the exact source version in Bookworm. The public Debian Bookworm slim inventory records these published checksums:

- `.dsc`: `3aed0b189189c744dc9f4b74798a51d3e512ea85e492568db788a927c88e20ba`
- upstream archive: `b8298be16aeeb96a889c6afed0a8e2241b47452e89cc81fe65ea849d5c740fcb`
- Debian packaging archive: `59f7f7763a0c355e3f27ff9e7ac80d06382b29939361a87e7b139226bfe7402e`

References:
- Debian package identity and source archive list: https://packages.debian.org/bookworm/gcc-12
- Exact Debian Sources version directory: https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1
- Published archive checksums: https://github.com/docker-library/repo-info/blob/master/repos/debian/local/bookworm-slim.md

This is corroboration of source identity and published archive metadata only. The source archives were not downloaded and locally hash-verified during this refresh. The installed copyright file's notice scope and each runtime package's binary-to-source-file mapping remain unresolved. Keep the three SPDX rows unchanged.

### Current decision

The GCC runtime evidence is stronger on source-package identity, but the audit status remains unresolved. No SPDX normalization, notice-map promotion, legal clearance or release approval is justified by this evidence alone.


## Exact-head refresh · PR #15 head 6b193f4 · 2026-12-18

The latest Container Build run `50305050953` produced fresh runtime audit bundles for exact head `6b193f42f77b1e1a7f89d99bbb111d578bd26a0a08469d53d6025fd17131612a`:

- API artifact `17231120217`.
- Worker artifact `17229938321`.
- Dashboard artifact `17229693725`.

The API and Worker package inventories still report the same GCC runtime versions and unresolved conclusion:

- `gcc-12-base 12.2.0-14+deb12u1`.
- `libgcc-s1 12.2.0-14+deb12u1`.
- `libstdc++6 12.2.0-14+deb12u1`.
- All three remain `NOASSERTION` with `LicenseRef-da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3`.

Both current artifacts contain the 68,194-byte `/usr/share/doc/gcc-12-base/copyright` notice with SHA-256 `da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3`. The notice map classifies `gcc-12-base` as `DIRECT_PACKAGE_PATH_MATCH`; `libgcc-s1` and `libstdc++6` remain `SHARED_SOURCE_PACKAGE_CANDIDATE` mappings. No package-specific binary-to-source mapping was established by this refresh.

Current image-level audit totals:

| Image | Runtime packages | Unresolved LicenseRef terms | Without usable expression | Direct notice matches | Shared-source candidates | No direct/shared notice match |
|---|---:|---:|---:|---:|---:|---:|
| API | 106 | 79 | 21 | 104 | 2 | 0 |
| Worker | 91 | 68 | 15 | 89 | 2 | 0 |
| Dashboard | 68 | 9 | 6 | 5 | 11 | 53 |

These are audit-tool counts, not legal conclusions. The fresh artifacts confirm that the GCC rows did not change. Keep all three SPDX conclusions unresolved, retain the complete copyright notice, and do not claim legal clearance or release approval.


## Exact-head refresh · PR #15 head f0d76c4 · 2026-12-18

Fresh API artifact `17243042413` from Container Build run `50334199153` was downloaded and inspected for exact head `f0d76c4163ffabb9bbd78c551a1e7be767f2cd1e0294e2f5cd05bf48cb35d01f`.

### Current artifact observations

- API runtime inventory: 106 Debian packages.
- GCC package rows remain exactly `gcc-12-base`, `libgcc-s1`, and `libstdc++6`, each version `12.2.0-14+deb12u1`.
- All three still report `NOASSERTION` and the same unresolved LicenseRef hash. No SPDX conclusion was changed.
- The 68,194-byte `/usr/share/doc/gcc-12-base/copyright` notice remains in the image with SHA-256 `da8191658b3452ce9caf31638ba61dab31a38c619fa39df119812e050f592fd3`.
- The package notice map still shows a direct path match for `gcc-12-base`, and shared-source-package candidates for `libgcc-s1` and `libstdc++6`.
- `package-source-map.csv` remains empty. No source-to-binary mapping is claimed by the audit.

### New official Debian package identity evidence

The official Debian Bookworm package pages independently identify the exact binary package versions as built from source package `gcc-12`:

- `gcc-12-base 12.2.0-14+deb12u1`: https://packages.debian.org/bookworm/gcc-12-base
- `libgcc-s1 12.2.0-14+deb12u1`: https://packages.debian.org/bookworm/libgcc-s1
- `libstdc++6 12.2.0-14+deb12u1`: https://packages.debian.org/bookworm/libstdc%2B%2B6

The `libgcc-s1` page describes it as the GCC support library and shows an exact-version dependency on `gcc-12-base`. The `libstdc++6` page identifies the GNU Standard C++ Library v3 runtime and also shows the exact-version dependency on `gcc-12-base`. Debian Sources indexes the matching source package version and its `debian/copyright` file: https://sources.debian.org/src/gcc-12/12.2.0-14%2Bdeb12u1/debian/copyright

The extracted Debian copyright notice explicitly names `libgcc` and `libstdc++-v3` among GCC runtime libraries under GPL-3.0-or-later with GCC Runtime Library Exception 3.1. This aligns the source package's documented runtime-library scope with the two binary package descriptions. It does not establish a file-by-file mapping for every installed binary.

### Decision

The official Debian records now corroborate the exact source-package identity for all three package rows, and the Debian copyright notice documents the relevant runtime-library families. Keep `libgcc-s1` and `libstdc++6` as shared-source notice candidates pending exact source-package archive and binary-file mapping verification. Keep all three SPDX conclusions unchanged. Do not mark legal clearance or release approval.
