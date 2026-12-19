# Alpine AOM runtime source evidence

## Scope

This record correlates the AOM package in the Dashboard runtime image with its version-pinned Alpine and upstream source evidence. It is evidence for review, not a legal opinion or a complete binary-to-source provenance analysis.

## Exact runtime image evidence

- Workflow: Container Build, run `50474393855`.
- Audited commit: `a36c28c0daedf58aa2bfdef41dbb14c1c63ad30b54bb02e26dc2a2f7d8b3f20e`.
- Artifact: `orvex-container-audit-dashboard`, artifact ID `17303728651`.
- Artifact digest: `sha256:0c4f866095c8efad565d5d14af4fe82a141a06f4e567c7ed445dc7f888c9c8c3`.
- Runtime package: `aom-libs 3.11.0-r0`, Alpine 3.21.3, x86_64.
- Installed runtime files in `package-files.csv`: `usr/lib/libaom.so.3` and `usr/lib/libaom.so.3.11.0`.
- The package notice map associates `aom-libs 3.11.0-r0` with the shared source package `aom` and the bundled `NOTICE-ALPINE-OS-PACKAGES.txt`, with separate `LICENSE_TEXT` and `PATENT_NOTICE` entries.
- The inventory preserves the package's declared expression as `LicenseRef-AND AND BSD-2-Clause AND LicenseRef-custom`; conclusion remains `NOASSERTION`. Unresolved references remain `LicenseRef-AND` and `LicenseRef-custom`.

The exact runtime package file set contains only the two shared-library paths above. The separate `aom-doc` package supplies the source documentation used for review; its files are not runtime library files.

## Version-pinned Alpine source recipe

- Alpine aports recipe: `main/aom/APKBUILD`.
- Exact recipe commit: `566a03ffbe0922833d0cc76ee4f93a44df5dfb93`.
- Recipe version: `3.11.0-r0`.
- Declared Alpine license expression: `BSD-2-Clause AND custom`.
- Upstream archive: `libaom-3.11.0.tar.gz`.
- SHA-512: `1e0554f4e540ba4e2370377875a80e54073e0f54b78ea4586a66cbbe825331f8319eb36886a404514add80ba812feddebde36481d190a6139a46db0969180cdf`.

## Version-pinned upstream legal evidence

- Upstream tag: `v3.11.0`.
- Tag commit: `d6f30ae474dd6c358f26de0a0fc26a0d7340a84c`.
- The exact tag's root `LICENSE` contains a two-condition BSD license.
- The exact tag's root `PATENTS` contains the Alliance for Open Media Patent License 1.0, a separate patent grant with defensive termination terms.
- Upstream source headers identify BSD 2-Clause terms together with the AOM Patent License. The patent license contains redistribution notice requirements; the package's bundled notice map has a distinct patent-notice entry.

## Assessment and remaining work

The version-pinned recipe, archive hash, upstream tag, runtime package file inventory, and separate copyright/patent notice mapping are correlated. This supports treating BSD-2-Clause and the separate AOM patent grant as relevant candidate evidence for the runtime package.

It does not establish which individual upstream source objects were compiled into the two installed ELF files, nor does it resolve Alpine's `custom` token or the scanner's `LicenseRef-AND` token. The generic AOMedia legal page has broader scope and is not substituted for the exact version-pinned source evidence.

Do not change the generated SBOM expression, replace unresolved identifiers, or mark the package legally cleared on the basis of this document alone. A complete binary-object/source-file mapping and review of the exact Alpine packaging convention for `custom` remain open.
