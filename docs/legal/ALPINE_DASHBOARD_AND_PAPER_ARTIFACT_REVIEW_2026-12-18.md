# Alpine Dashboard runtime and Paper plugin artifact review · 2026-12-18

## Evidence scope

Reviewed artifacts produced by successful CI for PR #15 exact head `c6a99de6fa56fea74b449ee665fffba561533cea1b640ebead790316750ea45a`.

- Dashboard runtime audit: Container Build run [50260132313](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50260132313), artifact `orvex-container-audit-dashboard` (ID `17209572873`).
- Paper plugin artifact: Paper Plugin CI run [50260132428](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/50260132428), artifact ID `17210441199`.
- Dashboard runtime is Alpine Linux 3.21.3, x86_64.
- Paper plugin artifact is `orvex-paper-plugin-0.1.0.jar`.

This is a technical artifact and notice review, not legal advice, license clearance, or release approval.

## Dashboard Alpine runtime inventory

The exact CI artifact reports:

| Metric | Result |
|---|---:|
| Runtime APK packages | 68 |
| SPDX package records | 69, including 1 image subject |
| Packages flagged for manual review | 41 |
| Packages without usable license expression | 6 |
| Runtime legal-text files extracted | 9 |
| Direct installed-path notice matches | 5 |
| Shared-source notice candidates | 10 |
| Packages without direct/shared notice match | 54 |
| APK packages with exact aports recipe commits | 63 of 68 |
| Distinct aports recipe commits | 47 |
| Files indexed from exact-version `-doc` packages | 454 |

The 6 packages without a usable license expression are five Nginx-related packages and tzdata. This is a scanner/evidence gap, not a finding that these packages are unlicensed.

### Nginx and modules

Packages:

- `nginx 1.27.5-r1`
- `nginx-module-geoip 1.27.5-r1`
- `nginx-module-image-filter 1.27.5-r1`
- `nginx-module-njs 1.27.5.0.8.10-r1`
- `nginx-module-xslt 1.27.5-r1`

All five have direct package-path matches to installed `COPYRIGHT` files. The four non-njs files are byte-identical, 1,377 bytes, SHA-256:

`4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a`

The njs module COPYRIGHT file is 1,485 bytes, SHA-256:

`bf0746e75035cc2b9c3346feb08fd7aa414c088719c00e76734c6d7fe9c0647d`

The Nginx COPYRIGHT text contains a 2-condition BSD-style redistribution grant and disclaimer. The exact source recipe commit is absent from the APK installed metadata for these five packages, and the SBOM parser emits custom LicenseRef terms. Thus the notice is present, but source/build mapping and normalized license conclusions remain open.

The njs module also has separately bundled source-notice candidates:
- NGINX njs 0.8.10 license, SHA-256 `26192c1e96c52677ae18b31c6c4b8a86c88ae9f1845da31684f769585f71822b`.
- QuickJS 2024.07.24 MIT license, SHA-256 `598fd7fc928e4350abce36e337ba5a1346923c5c692f5be92c3d8e29ddd7c18d`.

The njs and QuickJS notices are mapped to the njs module as verified source-notice candidates by the audit. Confirm exact vendored/source composition and preserve both notices. Do not infer that the Nginx core license alone covers the njs or QuickJS components.

### Other Alpine notice candidates

The runtime contains an aggregated notice file at `/usr/share/licenses/ORVEX/NOTICE-ALPINE-OS-PACKAGES.txt`, 80,734 bytes, SHA-256:

`af5804e6e91a0f9d7b5d3800f8f5e5c369f91c9a116ba42b289affb09a8e19e1`

It includes exact-version -doc package material and records original paths and hashes. Important distinctions:

- `aom-libs 3.11.0-r0`: AOM LICENSE is a BSD-2-Clause-style notice, plus a separate Alliance for Open Media Patent License 1.0 file. The patent file is not a copyright license substitute. Preserve both. Hashes: LICENSE `4764a286d8b2faeaf42f4418e7d7a28d58fc8fd4d00a3d0a7f44b0a4099de7f2`; PATENTS `661fb8e504744e95587b556b94a58343448300606a41bea8c7a9b97125696e61`.
- `libgd 2.3.3-r9`: COPYING includes multiple contributors and permission for commercial use subject to notice retention. It also references separately attributed JPEG/GIF/WBMP components. Hash `005f4b6b0141d1bd11d371bbf7d4f67947f85a4906b7f5465f942204cf918ba3`. Do not reduce the entire package to one simple SPDX identifier without component mapping.
- `libjpeg-turbo 3.0.4-r0`: exact-version LICENSE.md was extracted from its -doc package. Hash `e548c96c0c09397c94b5c5531836c02ff2c403f1f2b130cad8e3ec9439b5a7cc`. Its declared expression is BSD-3-Clause AND IJG AND Zlib; retain the full notice and verify source file coverage.
- `libmd 1.1.0-r0`: COPYING notice was extracted. Hash `4365ef6255ad553fce69dd4bc0e093472c5d0e41b8ea493a545cc926ce171aa6`. The source notice contains multiple license and public-domain components; retain file-level distinctions.
- `libwebp 1.4.0-r0` and `libsharpyuv 1.4.0-r0`: the mapped item is a PATENTS file only, hash `cc3273e0694ea5896145e0677699b53471b03ea43021ddc50e7923fbb9f5023c`. This does not satisfy copyright-license notice coverage. Find and include the applicable libwebp copyright/license text in a future change.
- `libx11 1.8.10-r0`: COPYING notice hash `2e7012a140f000735a7172674a2d314398d79622444fba65d108b029b29ab283`.
- `libxau 1.0.11-r4`: COPYING notice hash `56abe29bb1d9806a9e04fa9f80fed2c0f18027594df3f098148d814aef6bddfa`.
- `brotli-libs 1.1.0-r2`: a direct verified source-notice candidate exists at `/usr/share/licenses/ORVEX/brotli-1.1.0/LICENSE`, SHA-256 `3d180008e36922a4e8daec11c34c7af264fed5962d07924aea928c38e8663c94`. The notice is MIT-style.

### tzdata

`tzdata 2025b-r0` has no usable expression in the audit output and no mapped direct notice. Its aports source recipe commit is recorded, but that alone does not establish the license of the installed timezone database. Locate the exact source package's license/public-domain notice and map it to the runtime data before concluding.

### Source-origin mapping caveat

63 of 68 APK package records include exact aports recipe commit IDs. These pin source recipe snapshots, not source tarballs or the license of every installed file. Five Nginx-related package rows have no source commit in the installed metadata. The -doc notice harvesting covers seven source origins and 454 indexed legal-named files, but a candidate match is not a full binary-to-source file proof.

## Paper plugin artifact inspection

The Paper Plugin CI produced `orvex-paper-plugin-0.1.0.jar`.

- SHA-256: `ab55270a03908b49b048f5b6bcc7f714018a330ed84651224587e15bfda5f3a8`.
- CI built the plugin twice and verified byte-for-byte reproducibility.
- Paper API checksums were verified.
- Required `plugin.yml`, plugin entry class, Gson class, Adventure plain-text serializer class, and `META-INF/ORVEX-THIRD-PARTY-NOTICES.md` are present.
- No `org/bukkit` or `io/papermc/paper` server API classes are bundled into the plugin JAR.
- Dependency signature metadata check passed.
- The shaded JAR contains Gson 2.11.0 and Error Prone Annotations 2.27.0 under Apache-2.0, plus Adventure API/Key/Plain serializer 4.17.0 and Examination API/String 1.3.0 under MIT. The bundled notice includes the Apache-2.0 and MIT texts.

The artifact inspection report marks all required entries and packaging checks OK. This validates packaging and included third-party notice presence for the inspected dependency set; it is not a legal audit of all upstream files.

## Follow-up actions

1. Resolve exact source origin and license mapping for the five Nginx-related packages.
2. Add the libwebp copyright/license text. The existing PATENTS file is supplemental only.
3. Locate and map the exact tzdata 2025b license/public-domain notice.
4. Verify whether AOM's patent notice distribution requirements are satisfied for the shipped image and product documentation.
5. Reconcile the custom SPDX LicenseRef expressions against exact Alpine APKBUILD metadata and source archives before changing conclusions.
6. Keep the Paper plugin's generated third-party notice synchronized with the actual shaded dependency inventory.
7. Do not mark any package legally cleared based only on notice presence or scanner output.

## Conclusion

The current Dashboard image includes a broad Alpine notice bundle and exact source-origin metadata for most packages. Remaining evidence gaps are concentrated in Nginx source mapping, libwebp copyright-license coverage, and tzdata notice mapping. The Paper plugin JAR passed reproducibility, packaging, server-API exclusion and third-party notice checks. No SPDX conclusions were changed by this report.


## Addendum · libwebp metadata distinction

A closer check of the exact artifact's `package-inventory.csv` and `package-source-map.csv` refines the libwebp finding:

- `libwebp 1.4.0-r0` and `libsharpyuv 1.4.0-r0` both declare `BSD-3-Clause` in the APK-derived SBOM metadata.
- Both map to the exact Alpine aports source origin `libwebp` at commit `9e9632efda29b66bba6f82b0010a94660831760e`.
- The extracted -doc notice map contains only the libwebp PATENTS file for these two runtime packages. It does not contain the copyright/license text.
- The official Alpine v3.21 package index independently reports `libwebp 1.4.0-r0` with `BSD-3-Clause` metadata and identifies the same aports commit. See [Alpine package metadata](https://pkgs.alpinelinux.org/package/v3.21/main/x86/libwebp).

Therefore the license declaration is known from package metadata, but runtime notice coverage remains incomplete in the extracted artifact. The patent notice is supplemental and must not be treated as the BSD-3-Clause copyright notice. Keep both package rows under review until the exact license text is included and its source-to-runtime relationship is documented.


## Addendum · libwebp COPYING notice mapped to runtime packages

The exact Alpine aports recipe at commit `9e9632efda29b66bba6f82b0010a94660831760e` identifies source origin `libwebp`, version `1.4.0-r0`, and `BSD-3-Clause`. Its `package()` function installs the upstream `PATENTS` and `README.md` files but does not install the upstream `COPYING` file into the runtime package. The recipe defines `libsharpyuv` as a subpackage from the same source.

The upstream libwebp v1.4.0 source tag resolves to commit `845d5476a866141ba35ac133f856fa62f0b7445f`. The authoritative license text is the source-tree `COPYING` file. Its SHA-256 is `74f2f210f57ec2ccd823d0d0cbcd39d8e11fb939c71df447ededd5f9790d8a3d` (1,495 bytes).

PR #15 now:
- Adds the exact upstream `COPYING` text at `docs/legal/licenses/LIBWEBP-1.4.0-COPYING`.
- Copies it into the final Dashboard image under `/usr/share/licenses/ORVEX/libwebp-1.4.0/COPYING`.
- Publishes a copy under the Dashboard's `/licenses/` path.
- Maps both `libwebp 1.4.0-r0` and `libsharpyuv 1.4.0-r0` to this source notice through an external notice manifest pinned to the upstream tag commit and exact Alpine recipe commit.
- Extends parser tests to require exact package/version, source and recipe commits, path, license kind, and byte hash.

The existing PATENTS file remains separately preserved. It is not substituted for the BSD-3-Clause copyright notice. This closes the identified notice-file gap for these two source packages in the reviewed image configuration, subject to successful rebuild and artifact verification.


## Addendum · tzdata 2025b runtime notice mapping

The exact Alpine recipe at commit `c4a545b4457088daf2edfe933fecbaa8eeb774a4` builds `tzdata 2025b-r0` from IANA's `tzcode2025b` and `tzdata2025b` source archives. The recipe declares `Public-Domain`; its source archive checksums are pinned in the recipe.

The upstream `eggert/tz` tag `2025b` resolves to commit `7e1145bfdb9630c127841dc8ce808a937a300938`. The upstream `LICENSE` states that tz code and data are public domain, with specific BSD-derived exceptions for `date.c`, `newstrftime.3`, and `strftime.c`.

The Alpine package installs `zic`, `zdump`, and timezone data. The upstream Makefile defines `zdump` with `zdump.o localtime.o strftime.o`, so the installed `zdump` executable incorporates `strftime.c`. The package recipe does not install the `date` command or the `newstrftime.3` manual page. Therefore the Dashboard image now carries both:
- The upstream public-domain `LICENSE` notice for tz code/data.
- The complete BSD-3-Clause copyright and disclaimer header from the exact `strftime.c` source used in `zdump`.

PR #15 copies both texts into the final image and the public Dashboard license path. The external notice manifest maps both notices to the exact `tzdata 2025b-r0` binary package, pinned upstream tag commit, and Alpine recipe commit. Parser tests verify both notices, package version, source and recipe commits, and exact file hashes.

This closes the previously identified tzdata notice-mapping gap for the inspected Alpine package build. It does not establish general legal clearance for the full container image.



## Addendum · NGINX 1.27.5 source and module notice provenance

This addendum records a source-level review of the five NGINX-related packages in the Dashboard Alpine runtime. It supplements the package-path evidence above. It does not normalize the scanner's custom SPDX expressions or constitute legal clearance.

### Pinned upstream references

- NGINX source release tag: `nginx/nginx`, `release-1.27.5`, resolves to commit `6ac8b69f06bc10d5503f636da888fa70095b151c`.
- NGINX packaging/module build repository: `nginx/pkg-oss`, tag `1.27.5-1`, resolves to commit `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`.
- njs source: `nginx/njs`, tag `0.8.10`, resolves to commit `9d3e71ca656b920e3e63b0e647aca8e91669d29a`.
- QuickJS source: `bellard/quickjs`, tag `2024.07.24`, resolves to commit `6e2e68fd0896957f92eb6c242a2e048c1ef3cae0`.

The exact pkg-oss tag contains the Alpine module build definitions and copyright notice source files. The `nginx.copyright`, `nginx-module-geoip.copyright`, `nginx-module-image-filter.copyright`, and `nginx-module-xslt.copyright` files contain the same NGINX 2-condition BSD-style grant and disclaimer. The NGINX source release's `LICENSE` contains the corresponding source-level grant. These are custom-formatted BSD-style terms. Keep the original notice text; do not silently rewrite the SBOM's custom `LicenseRef` values as a standard SPDX identifier based only on textual similarity.

### Module composition

The pinned pkg-oss Alpine definitions establish the following build inputs:

| Runtime package | NGINX module | Build dependency / source |
|---|---|---|
| `nginx-module-geoip` | HTTP and stream GeoIP modules | `geoip-dev` |
| `nginx-module-image-filter` | HTTP image filter module | `gd-dev` |
| `nginx-module-xslt` | HTTP XSLT filter module | `libxslt-dev` |
| `nginx-module-njs` | HTTP and stream JavaScript modules | njs 0.8.10 and QuickJS 2024.07.24 |

The GeoIP, GD, and libxslt development packages are build dependencies in the pinned definitions. Their corresponding runtime libraries are separately packaged dependencies, with their own package metadata and notices. Do not attribute those libraries' licenses to the NGINX module source or use the module COPYRIGHT file as a substitute for dependency notices.

The njs package is different: its build definition explicitly fetches and builds njs and QuickJS source archives. The runtime image already contains separately pinned njs and QuickJS license texts, mapped to the njs binary package. Preserve both notices.

### Runtime notice evidence and remaining work

The five installed NGINX packages already have direct package-path matches to COPYRIGHT files in the final Dashboard image. The core and GeoIP/image-filter/XSlt package notice texts match the NGINX notice described above; njs has its own corresponding COPYRIGHT text plus the separately bundled njs and QuickJS LICENSE texts.

The source review narrows the earlier uncertainty: the package/module notice source is now identified and pinned to the upstream release and packaging tag. It does not resolve the scanner's six-package "no usable license expression" result. The five NGINX packages still carry custom unresolved `LicenseRef` expressions in the SBOM. The installed APK metadata does not expose an Alpine aports recipe commit for these official NGINX packages, so the pkg-oss tag is packaging/build provenance, not proof of the exact binary build inputs or a complete reproducible-build chain.

Before changing SPDX metadata, the next review must:
1. Capture the exact package metadata and dependency closure from the built image, including the linked runtime libraries for each dynamic module.
2. Compare the installed COPYRIGHT files byte-for-byte with the pinned pkg-oss notice sources and record their hashes in the audit artifact.
3. Trace the official NGINX package source archive and build recipe used for the actual Alpine architecture, rather than assuming the GitHub release tag alone proves binary provenance.
4. Decide whether the scanner should model the NGINX notice as an extracted custom license text, while retaining the original SBOM declarations and an explicit evidence trail.

No license expression was rewritten in this addendum.

### Current PR validation snapshot

This addendum was prepared against PR #15 head `680df4da6d7638c8cd5b08fb5dd61b8289392740af151ea35f080eb73d635f93`. The four workflows associated with that exact commit completed successfully: Paper Plugin CI, Dashboard CI, Rust CI, and Container Build. The Container Build staging job also completed on that commit. These results apply only to that SHA; any subsequent commit requires a fresh validation run.



## Addendum · byte-for-byte NGINX runtime notice verification

The Dashboard artifact from Container Build run `50284541323` was inspected after the image build. The five NGINX package notice files in the final runtime image were hashed and compared with the exact files from `nginx/pkg-oss` tag `1.27.5-1` (commit `45a3cf7729d8fd7bc52c81e4c73b1a5abc5260fa`). All five match byte-for-byte:

| Runtime image path | Upstream pkg-oss file | Bytes | SHA-256 |
|---|---|---:|---|
| `usr/share/licenses/nginx/COPYRIGHT` | `docs/nginx.copyright` | 1,377 | `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a` |
| `usr/share/licenses/nginx-module-geoip/COPYRIGHT` | `docs/nginx-module-geoip.copyright` | 1,377 | `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a` |
| `usr/share/licenses/nginx-module-image-filter/COPYRIGHT` | `docs/nginx-module-image-filter.copyright` | 1,377 | `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a` |
| `usr/share/licenses/nginx-module-xslt/COPYRIGHT` | `docs/nginx-module-xslt.copyright` | 1,377 | `4f72e2bccf0bcd839dd447ab6f359336f428caa1987a9afec2bc9ade5711658a` |
| `usr/share/licenses/nginx-module-njs/COPYRIGHT` | `docs/nginx-module-njs.copyright` | 1,485 | `bf0746e75035cc2b9c3346feb08fd7aa414c088719c00e76734c6d7fe9c0647d` |

This closes the byte-level provenance check for these five COPYRIGHT files against the pinned pkg-oss release tag. It does not prove that the official NGINX APK binaries were built from this Git tag, and it does not resolve the five custom NGINX `LicenseRef` expressions in the SBOM. Keep those metadata records flagged until the exact official APK source/build provenance and a defensible extracted-license representation are established.

The same Dashboard artifact confirms the separate libwebp, njs, QuickJS, and tzdata notice files remain present with their previously recorded hashes. The audit still reports 6 packages without usable license expressions (five NGINX packages plus tzdata), 9 unresolved LicenseRef terms, and 41 packages flagged for manual review.



## Exact-head Dashboard audit refresh · 2026-12-18

The Dashboard runtime audit bundle from Container Build run `50292345831` was downloaded and inspected. It belongs to PR #15 exact head `471058bcd41940c78ec4dcdf225ce492f39bf973c1829e2bbeba99695bbafb0c`. Artifact: `orvex-container-audit-dashboard`, ID `17224817033`.

| Metric | Latest artifact |
|---|---:|
| Runtime APK packages | 68 |
| SPDX package records | 69, including image subject |
| Packages with declared license expression | 68 |
| Unresolved LicenseRef terms | 9 |
| Packages without usable license expression | 6 |
| Packages flagged for manual review | 41 |
| Runtime legal-text files extracted | 12 |
| Direct installed-path notice matches | 5 |
| Shared-source notice candidates | 11 |
| Packages without direct/shared notice match | 53 |
| Packages mapped to license/copying texts | 11 |
| Packages mapped to patent notices | 1 |
| Packages mapped to copyright notices | 5 |
| APK packages with exact aports recipe commits | 63 of 68 |

The 12 extracted runtime legal-text files include the libwebp COPYING notice, njs 0.8.10 LICENSE, QuickJS 2024.07.24 LICENSE, tzdata public-domain LICENSE, tzdata's strftime BSD notice, and all five NGINX COPYRIGHT files. The exact hashes in the artifact match the current external notice manifest for the njs, QuickJS, libwebp and tzdata entries.

The six packages without a usable expression remain the five NGINX package records and tzdata. The five NGINX records still use the custom unresolved expression `LicenseRef-2-clause AND LicenseRef-BSD-like AND LicenseRef-license`. The tzdata record still uses `LicenseRef-Public-Domain`, despite the public-domain and strftime notice files now being present. The notice additions improve delivery evidence; they do not automatically normalize SPDX declarations or establish legal clearance.

The latest artifact reduces packages without direct/shared-source notice candidates from 54 to 53 and increases extracted legal-text files to 12. The broader manual-review count remains 41. No package was marked cleared, and no SPDX expression was rewritten.

All four CI workflows and the staging stack passed on this exact head. This audit snapshot is evidence for the current image build only. The container-image distribution review remains open, including NGINX source/build provenance, dependency/file scope, and manual review of mixed-license packages. This is a technical evidence record, not legal advice or release approval.
