# Alpine tzdata 2025b-r0 source evidence

Audit target: Dashboard runtime image, Alpine 3.21.3 x86_64.
Installed binary package: `tzdata 2025b-r0`.
APK source package: `tzdata`.
Exact Alpine aports commit from the installed APK database: `c4a545b4457088daf2edfe933fecbaa8eeb774a4`.
Source recipe: [main/tzdata/APKBUILD at the exact commit](https://github.com/alpinelinux/aports/blob/c4a545b4457088daf2edfe933fecbaa8eeb774a4/main/tzdata/APKBUILD).

## Exact recipe evidence

The pinned APKBUILD declares:

- `pkgname=tzdata`
- `pkgver=2025b`
- `pkgrel=0`
- `license="Public-Domain"`
- `arch="all"`
- upstream URL `https://www.iana.org/time-zones`

The recipe downloads these upstream inputs:

| Input | SHA-512 recorded in the exact APKBUILD |
|---|---|
| `tzcode2025b.tar.gz` | `19826b12968c10fc4db7e4b07ba782bfb8590eeebaec6f719d74b92a2e642ab817bd72bceff0015ce52a838edfdb00753b3cd87dd84b35abf2606e5bee445f76` |
| `tzdata2025b.tar.gz` | `7d83741f3cae81fac8131994b43c55b6da7328df18b706e5ee40e9b3212bc506e6f8fc90988b18da424ed59eff69bce593f2783b7b5f18eb483a17aeb94258d6` |
| `posixtz-0.5.tar.xz` | `68dbaab9f4aef166ac2f2d40b49366527b840bebe17a47599fe38345835e4adb8a767910745ece9c384b57af815a871243c3e261a29f41d71f8054df3061b3fd` |

The APKBUILD compiles the timezone utilities from `tzcode`, installs zoneinfo generated from the timezone data, and also builds `posixtz` from the separate archive. The recipe splits `tzdata-right`, `tzdata-doc`, and `tzdata-utils` into subpackages.

## License evidence and limits

- Alpine's exact binary package metadata and exact source recipe both declare `Public-Domain`.
- IANA's timezone documentation describes the tz database as public domain: [IANA time-zone database description](https://www.iana.org/time-zones/tz-link).
- The source recipe is pinned to the same exact commit recorded in the runtime APK database. This is stronger than using a current package page for a different package revision.
- The current runtime audit did not extract a package-owned copyright/license file for `tzdata`. The `tzdata-doc` subpackage was not represented in the harvested notice bundle.
- The recipe also builds `posixtz-0.5` from a separate source archive. The package-level Alpine metadata declares Public-Domain, but this audit has not independently reviewed that archive's own licensing statement or mapped every installed runtime file to the upstream source inputs.

## Disposition

Record `Public-Domain` as an evidence-backed Alpine package metadata candidate for `tzdata 2025b-r0`, not as independent legal clearance. Keep the original SPDX `LicenseRef-Public-Domain` and `NOASSERTION` unchanged. Before closing the package-level review, preserve the exact `posixtz-0.5` source license evidence and correlate installed files with the three exact source inputs.

This is technical provenance evidence, not legal advice or release approval.
