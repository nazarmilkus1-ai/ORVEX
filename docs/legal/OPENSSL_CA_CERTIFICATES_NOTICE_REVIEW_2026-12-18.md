# Alpine OpenSSL and CA Certificates Runtime Notice Review

Date: 2026-12-18

Scope: Dashboard runtime image from the Container Build audit artifact associated with PR #15, head `f21d8afbbb3515c9efae42901989bcb9f461380b4477495770495e9829b55b1d`.

Status: **Unresolved. No legal clearance is claimed.**

## Evidence boundary

This review combines the exact package inventory from the CI audit artifact with the Alpine aports recipes pinned below. The source archives were not independently downloaded and verified against their recipe SHA-512 values during this review. A source repository LICENSE file or recipe metadata alone does not prove that the corresponding notice is present in the shipped runtime image.

No SPDX expressions, scanner output, or generated SBOM fields were changed.

## OpenSSL

Affected runtime packages:

- `libcrypto3 3.3.3-r0`
- `libssl3 3.3.3-r0`

Alpine recipe:

- Repository: `alpinelinux/aports`
- Recipe commit: `ddbf4a43b534e1e2da4ccb72bdc4ffcd9b85ce03`
- Recipe path: `main/openssl/APKBUILD`
- Upstream version: `3.3.3`
- Declared license: `Apache-2.0`
- Source archive: `https://github.com/openssl/openssl/releases/download/openssl-3.3.3/openssl-3.3.3.tar.gz`
- Recipe SHA-512: `4f53d963c258305f0e926d2e56fc73359c3d62adb25bfce06889eef3278652d073b9e2a4100a884c0d8ee90cb924ba258a5de4e7be6d2c7c49765167e95430d7`

The upstream OpenSSL 3.3.3 source tree contains `LICENSE.txt`, which states Apache License 2.0. The Alpine recipe's package function runs upstream installation and removes `c_rehash`. Its `_libcrypto` and `_libssl` subpackage functions move runtime libraries, engines/modules, and configuration. The recipe does not explicitly copy `LICENSE.txt` into either runtime subpackage.

The CI runtime inventory did not identify a direct package-owned license/notice file for these two package rows. The recipe and upstream source evidence identify the declared license family, but do not establish notice delivery in the final image.

Required follow-up:

1. Independently download the exact source archive and verify its SHA-512 against the recipe.
2. Inspect the archive's complete license and notice files.
3. Inspect the built APK contents and final image paths for any package-provided or separately aggregated notice.
4. Record the exact evidence-to-runtime mapping before considering the rows resolved.

Both OpenSSL rows remain unresolved.

## CA certificates

Affected runtime packages:

- `ca-certificates 20241121-r1`
- `ca-certificates-bundle 20241121-r1`

Alpine recipe:

- Repository: `alpinelinux/aports`
- Recipe commit: `707ff77afebd8ef5bd60f3a5dd1b08f8c480f531`
- Recipe path: `main/ca-certificates/APKBUILD`
- Upstream version: `20241121`
- Declared license: `MPL-2.0 AND MIT`
- Source archive: `https://gitlab.alpinelinux.org/alpine/ca-certificates/-/archive/20241121/ca-certificates-20241121.tar.bz2`
- Recipe SHA-512: `b24fba0f1f30933c9a27f1b2232ce3fcfddc6ad4de9f6bf42b5517ddc20268604823ed6e57821fe08ab9a5da7f2a4926ba0ecb08e095380eccc5c33cbe63df75`

The recipe explicitly states that a GPL-2.0-or-later script exists in the source but is not shipped. The package function installs certificate material, generates `/etc/ca-certificates.conf` and the combined `/etc/ssl/certs/ca-certificates.crt` bundle, and creates helper configuration. The `bundle` subpackage moves the generated combined bundle into its own package. The recipe does not explicitly copy a LICENSE file into the runtime package or bundle subpackage.

The runtime inventory includes Mozilla certificate data under `usr/share/ca-certificates/mozilla/` and the generated CA bundle under `etc/ssl/certs/`. The license treatment of the source project and the individual certificate data must be traced to their actual upstream notices. The recipe's aggregate `MPL-2.0 AND MIT` expression is not, by itself, proof that every certificate file has been mapped to its applicable notice in the distributed image.

Required follow-up:

1. Independently download the exact source archive and verify its SHA-512 against the recipe.
2. Inventory all license/notice files and source metadata in that archive.
3. Map the installed certificate data to its upstream source and applicable notices.
4. Inspect both built APKs and the final image for the delivered notices.
5. Preserve the recipe's note about the non-shipped GPL script; do not attribute that script to the runtime image without contrary package evidence.

Both CA certificate rows remain unresolved.

## Decision

- OpenSSL: unresolved, notice delivery not yet demonstrated.
- CA certificates: unresolved, certificate-data notice mapping and runtime notice delivery not yet demonstrated.
- No legal clearance or redistribution conclusion is made.
- No scanner SPDX expression was modified.
