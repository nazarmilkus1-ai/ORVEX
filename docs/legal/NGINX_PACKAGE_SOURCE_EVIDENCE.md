# NGINX Alpine package source evidence

Date: 2026-12-19

## Finding

The Dashboard image uses the official NGINX image base pinned in `apps/dashboard/Dockerfile`:

- Base reference: `nginx:1.27-alpine`
- Pinned image-index digest: `sha256:65645c7bb6a0661892a8b03b89d0743208a18dd2f3f17a54ef4b76fb8e2f2a10`
- The corresponding official image is `nginx:1.27.5-alpine3.21`.

The five packages in the runtime SBOM are NGINX's own Alpine packages, not Alpine aports packages. The official image installs them from the NGINX mainline repository at `https://nginx.org/packages/mainline/alpine/v3.21/main`. Its package-install layer pins the package set to NGINX 1.27.5 release 1 and njs 0.8.10 release 1. This explains why the installed package versions do not match Alpine v3.21.3's `main/nginx/APKBUILD`: that aports recipe is not the source of these binaries.

## Exact packaging-source revision

- Source repository: [nginx/pkg-oss](https://github.com/nginx/pkg-oss)
- Release tag: [1.27.5-1](https://github.com/nginx/pkg-oss/tree/1.27.5-1)
- Tag resolves to commit: `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`
- Alpine packaging entry point: [alpine/Makefile](https://github.com/nginx/pkg-oss/blob/1.27.5-1/alpine/Makefile)
- Package source archive: `1.27.5-1.tar.gz`
- The official image build records SHA-512 `c773d98b567bd585c17f55702bf3e4c7d82b676bfbde395270e90a704dca3c758dfe0380b3f01770542b4fd9bed1f1149af4ce28bfc54a27a96df6b700ac1745` for that archive.

The official NGINX Linux package documentation identifies `nginx/pkg-oss` as the packaging-source repository and states that its packaging sources use the same two-clause BSD-like license as NGINX.

## Copyright-document correlation

The exact tag contains these source documents:

| Runtime APK | Runtime notice path | Source document in `nginx/pkg-oss` |
|---|---|---|
| `nginx 1.27.5-r1` | `usr/share/licenses/nginx/COPYRIGHT` | `docs/nginx.copyright` |
| `nginx-module-geoip 1.27.5-r1` | `usr/share/licenses/nginx-module-geoip/COPYRIGHT` | `docs/nginx-module-geoip.copyright` |
| `nginx-module-image-filter 1.27.5-r1` | `usr/share/licenses/nginx-module-image-filter/COPYRIGHT` | `docs/nginx-module-image-filter.copyright` |
| `nginx-module-njs 1.27.5.0.8.10-r1` | `usr/share/licenses/nginx-module-njs/COPYRIGHT` | `docs/nginx-module-njs.copyright` |
| `nginx-module-xslt 1.27.5-r1` | `usr/share/licenses/nginx-module-xslt/COPYRIGHT` | `docs/nginx-module-xslt.copyright` |

The source documents were compared with the extracted runtime documents. The four non-njs documents are 1,377 bytes each and carry the same two-condition redistribution text. The njs document is 1,485 bytes and carries its own two-condition copyright text. The corresponding runtime SHA-256 values are recorded in the Dashboard audit artifact.

## Disposition and limits

- The five missing Alpine-a​​ports commit values are explained by a different package publisher and repository. Do not invent or backfill Alpine aports commits for these packages.
- Record this evidence as an external package-source mapping, separate from `package-source-map.csv`, whose contract remains exact Alpine aports commit metadata from the installed APK database.
- The copyright documents establish the package notices present in the runtime image and their matching packaging-source documents. They do not establish that every linked or bundled upstream component in each binary is covered by the same terms.
- The SBOM's unresolved `LicenseRef` expression remains unchanged. No package-wide SPDX conclusion or commercial distribution clearance is claimed.
- Remaining source-component review must account for NGINX upstream source, njs source, and any additional bundled components independently.

Sources:
- [Official NGINX Alpine package repository](https://nginx.org/packages/mainline/alpine/v3.21/main/x86_64/)
- [Official NGINX Linux package instructions and source-repository description](https://nginx.org/en/linux_packages.html)
- [Official NGINX 1.27.5 Alpine image layer details](https://hub.docker.com/layers/library/nginx/1.27.5-alpine3.21/images/sha256-297103a3c691cdcf92468fe0a3000e14399530c42a3d6a9ec4b4fc0b2442a4bb)
- [nginx/pkg-oss exact source tag](https://github.com/nginx/pkg-oss/tree/1.27.5-1)
