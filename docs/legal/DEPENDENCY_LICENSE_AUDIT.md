# ORVEX Third-Party Dependency License Audit

**Audit date:** 2026-12-10  
**Status:** Preliminary. Direct dependency review started; transitive dependency inventory is not yet complete.  
**Repository license:** ORVEX Proprietary License 1.0 applies only to material owned or controlled by the Copyright Holder. Third-party components remain under their own licenses.

## Executive result

No copyleft or source-disclosure license has been identified among the direct dependencies whose license metadata was checked during this preliminary review.

This is not a complete compliance clearance. The repository currently has no `Cargo.lock`, `apps/dashboard/package-lock.json`, or Gradle dependency lockfile. Cargo and npm use version ranges, and the Paper API uses a snapshot version. Without resolved dependency graphs, the complete transitive dependency set and the exact versions shipped in each artifact cannot be established.

Do not treat the absence of a detected copyleft license in this preliminary sample as proof that every dependency is compatible.

## Rust workspace

Declared direct dependencies are in the root workspace and these manifests:

- `apps/api/Cargo.toml`
- `apps/worker/Cargo.toml`
- `crates/application/Cargo.toml`
- `crates/domain/Cargo.toml`
- `crates/infrastructure-postgres/Cargo.toml`

### Direct packages with license metadata checked

| Package | Declared version range | Reported license | Review |
|---|---:|---|---|
| `argon2` | `0.5` | MIT OR Apache-2.0 | Permissive |
| `aes-gcm` | `0.10` | MIT OR Apache-2.0 | Permissive |
| `axum` | `0.8` | MIT | Permissive |
| `sqlx` | `0.8` | MIT OR Apache-2.0 | Permissive |
| `totp-rs` | `6` | MIT | Permissive |
| `tokio-tungstenite` | `0.26` | MIT | Permissive |

### Direct packages still requiring exact-version metadata verification

`base64`, `jsonwebtoken`, `hmac`, `rand_core`, `sha2`, `chrono`, `serde`, `serde_json`, `tokio`, `tracing`, `tracing-subscriber`, `tower-http`, `uuid`, `reqwest`, `url`, `async-trait`, `lettre`, and `futures-util`.

The version requirements in Cargo manifests are not exact resolved versions. Their licenses must be checked against the versions in the eventual `Cargo.lock`.

## Dashboard

Manifest: `apps/dashboard/package.json`.

| Package | Declared version | Reported license | Review |
|---|---:|---|---|
| `react` | `^19.2.0` | MIT | Permissive |
| `react-dom` | `^19.2.0` | MIT | Permissive |
| `@types/react` | `^19.2.0` | MIT | Permissive |
| `@types/react-dom` | `^19.2.0` | MIT | Permissive |
| `@vitejs/plugin-react` | `^5.1.1` | MIT | Permissive |

Still requiring exact-version and transitive verification: `typescript`, `vite`, `rollup`, `@rollup/rollup-linux-x64-gnu`, and all transitive npm packages.

The dashboard manifest has no committed npm lockfile. The dependency tree can change between installs while the version ranges remain unchanged.

## Paper plugin and build tooling

Manifest: `apps/paper-plugin/build.gradle.kts`.

| Component | Declared version | Reported license | Usage |
|---|---:|---|---|
| `com.gradleup.shadow` | `8.3.6` | Apache-2.0 | Build-time plugin |
| `io.papermc.paper:paper-api` | `1.21.4-R0.1-SNAPSHOT` | Exact artifact metadata not yet verified | `compileOnly` |
| `org.apache.logging.log4j:log4j-core` | `2.24.3` | Apache-2.0 | `compileOnly` |
| `com.google.code.gson:gson` | `2.11.0` | Apache-2.0 | `implementation`, included in plugin runtime dependency set |
| `net.kyori:adventure-text-serializer-plain` | `4.17.0` | MIT | `implementation`, included in plugin runtime dependency set |

The Shadow plugin's own runtime dependencies also require inventory. The Adventure serializer's transitive runtime dependencies must be checked because they are part of the plugin dependency graph. Paper API and Log4j are compile-only in this manifest and are expected from the server runtime, but their licenses and relevant API terms still need documentation.

No Gradle dependency lockfile is committed. The Paper API snapshot is mutable, so the exact resolved artifact must be pinned or recorded before release.

## Repository findings

- There is one root proprietary `LICENSE`; no third-party `NOTICE` or dependency-license inventory existed at the time of this audit.
- No vendored dependency directory was identified in the repository tree reviewed.
- Rust and npm dependency resolution is not reproducible from committed lockfiles because those lockfiles are absent.
- The plugin uses Shadow packaging. The final JAR must be scanned, not just the Gradle declarations, to establish which third-party classes and license texts are shipped.
- The dashboard production bundle must also be scanned after a deterministic install/build.
- The ORVEX proprietary license must not be applied to third-party code. Preserve the copyright and license notices required by each dependency.

## Required actions before release

1. Generate and commit `Cargo.lock` and `apps/dashboard/package-lock.json`.
2. Enable Gradle dependency locking and record the resolved Paper snapshot artifact.
3. Resolve every production and build-time dependency, including transitive dependencies.
4. Run license inventory tools against the resolved dependency graphs and final distributable artifacts.
5. Review any non-standard, source-available, copyleft, commercial, or custom-licensed component individually.
6. Add a generated `THIRD_PARTY_NOTICES.md` containing the exact versions, copyright notices, license texts or links, and required attribution for distributed components.
7. Repeat the inventory whenever dependencies or packaging configuration change.

## Sources checked in this preliminary pass

- [argon2 0.5.1, Docs.rs](https://docs.rs/crate/argon2/0.5.1)
- [aes-gcm, Docs.rs](https://docs.rs/aes-gcm/latest/aes_gcm/)
- [axum, Docs.rs](https://docs.rs/crate/axum/latest)
- [SQLx, Docs.rs](https://docs.rs/crate/sqlx/latest)
- [totp-rs 6.0.0, Docs.rs](https://docs.rs/crate/totp-rs/latest/source/LICENSE)
- [tokio-tungstenite, Docs.rs](https://docs.rs/crate/tokio-tungstenite/latest/source/Cargo.toml.orig)
- [React, npm](https://www.npmjs.com/package/react)
- [React DOM, npm](https://www.npmjs.com/package/react-dom)
- [@types/react, npm](https://www.npmjs.com/package/@types/react)
- [@types/react-dom, npm](https://www.npmjs.com/package/@types/react-dom)
- [@vitejs/plugin-react, npm](https://www.npmjs.com/package/@vitejs/plugin-react)
- [Gson 2.11.0, Maven Central](https://central.sonatype.com/artifact/com.google.code.gson/gson/2.11.0)
- [Adventure text serializer, Maven Central](https://central.sonatype.com/artifact/net.kyori/adventure-text-serializer-plain/4.17.0)
- [Log4j Core 2.24.3, Maven Central](https://central.sonatype.com/artifact/org.apache.logging.log4j/log4j-core/2.24.3)
- [Shadow Gradle Plugin 8.3.6, Maven Central](https://central.sonatype.com/artifact/com.gradleup.shadow/shadow-gradle-plugin/8.3.6)

This document records the state of the review, not legal advice or a final release clearance.

## CI and reproducibility review (2026-12-10)

The current CI configuration confirms that dependency resolution is not yet reproducible:

| Area | Current CI behavior | Finding |
|---|---|---|
| Rust | Runs `cargo clippy` and `cargo test` without `--locked` | CI does not enforce a committed resolution graph. No root `Cargo.lock` exists. |
| Dashboard | Runs `npm install --include=optional` | No `package-lock.json` exists, and CI does not use `npm ci`. |
| Paper plugin | Runs Gradle 8.10.2 and resolves dependencies during each build | No Gradle wrapper, dependency lock state, or dependency verification metadata is committed. |
| Container build | Builds API, Worker, and Dashboard images from the source tree | The build is not tied to a committed npm/Rust lockfile set. |

### Additional release-relevant observations

- The Paper API dependency remains `1.21.4-R0.1-SNAPSHOT`. The resolved timestamped build is `1.21.4-R0.1-20250925.065901-231`. Its JAR, .module, and POM are pinned in `apps/paper-plugin/gradle/paper-api-checksums.sha256`; CI refreshes the dependency, checks all three hashes, then builds offline. The exact module/version is a narrow Gradle trusted-artifact exception because the snapshot is changing. This pins content, not publisher identity.
- The Dashboard declares version ranges for React, React DOM, TypeScript, Vite, and the React Vite plugin. Exact resolution is absent until an npm lockfile is committed.
- The Gradle build shades Gson and Adventure Plain Serializer. Their complete transitive runtime dependency graph and the final shaded JAR must be inventoried.
- The Gradle Shadow plugin is build-time tooling. Its transitive dependencies still belong in the build-tooling inventory, even if they are not shipped in the plugin JAR.
- The root README currently invites focused pull requests. The contribution policy was explicitly deferred by the project owner. This is a documentation/policy mismatch to revisit when that decision is reopened; this audit does not change the contribution policy.

### Safe next steps

1. Generate lockfiles using the repository's actual toolchains, not hand-written or guessed dependency versions.
2. Commit the generated Rust and npm lockfiles, then change CI to `cargo --locked` and `npm ci`.
3. Enable Gradle dependency locking and generate lock state by resolving the actual configurations used by the plugin build.
4. Pin or record the exact Paper API snapshot artifact and checksum used for the release build.
5. Re-run all CI workflows and scan the exact distributable artifacts before marking the license audit complete.

No lockfiles were fabricated during this review. The audit remains preliminary until these steps have run against the actual dependency resolver and produced verifiable lock state.


## Dependency lock generation results (2026-12-10)

Draft PR #7: https://github.com/nazarmilkus1-ai/ORVEX/pull/7

Generated by the actual package managers and committed to the PR branch:

- `Cargo.lock`
- `apps/dashboard/package-lock.json`
- `apps/paper-plugin/gradle.lockfile`
- `apps/paper-plugin/gradle/verification-metadata.xml`

Verified in GitHub Actions run 48612571730:

- Rust formatting, Clippy, and workspace tests passed with `--locked`.
- Dashboard clean install via `npm ci`, typecheck, tests, and production build passed.
- Paper plugin Gradle build and shadow JAR generation passed.
- All four generated lock/verification files were present and committed to the PR branch.

A follow-up strict Gradle dependency-verification check in run 48613386080 failed specifically for the Paper API JAR and Gradle module metadata. The generated `verification-metadata.xml` does not contain checksum entries for this dependency. The declared dependency remains `io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT`, and Gradle reports it as a changing module. The Gradle lock state also warns that this dependency can change over time.

The Paper API SNAPSHOT is not covered by a normal Gradle checksum entry. A narrow `trusted-artifacts` rule applies only to `io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT`. Before each CI build, `verify-paper-api-checksums.sh` checks the cached JAR, .module, and POM against committed SHA-256 values. The subsequent build runs offline. If PaperMC changes the SNAPSHOT contents, the checksum guard fails and requires deliberate review. This is a content pin, not publisher authentication.

Paper Plugin CI run 48628114524 passed. It verified all three Paper API checksums, built the shaded JAR twice offline, compared it byte-for-byte, inspected it, and uploaded the final artifact. The reproducible JAR SHA-256 is `843c8033b0fb91266fae60b709ac20f0aae526f9d242d17f675bcc1eadf04a44`.

The latest distributable SBOM is runtime-only and contains 8 components. Seven JAR components have no machine-readable license expression; their licenses were manually reviewed and the full license texts are bundled in `META-INF/ORVEX-THIRD-PARTY-NOTICES.md`. The earlier full compile/runtime SBOM contained 54 component records: 31 Apache-2.0, 19 MIT, 1 EPL-1.0, and 3 without license metadata.

Dependency-lock workflow run 48628114472 passed: Rust locked checks, Dashboard `npm ci`/typecheck/tests/build, Paper API checksum guard, Gradle lock generation, and final artifact inspection. The separate Container Build workflow is still running its staging readiness checks at the time of this update.

PR #7 remains Draft and unmerged. No changes were made to `main`, and no production deployment was performed.


## Paper plugin SBOM and artifact inspection pipeline (2026-12-10)

Added CycloneDX Gradle plugin `org.cyclonedx.bom:3.6.1` to the Paper plugin build. The official plugin documentation states that it generates a CycloneDX SBOM from Gradle's resolved direct and transitive dependency graph. The Paper plugin Direct SBOM is configured to include `runtimeClasspath` and `compileClasspath`, while excluding test configurations and failing when dependencies cannot be resolved.

Added `apps/paper-plugin/scripts/verify-artifact.sh`. It checks the single shaded plugin JAR for:
- `plugin.yml` and the declared plugin main class;
- bundled Gson and Adventure plain serializer classes;
- absence of packaged Bukkit/Paper API classes;
- absence of stale dependency signature files;
- SHA-256 digest and an inventory of embedded LICENSE/NOTICE entries.

Updated Paper Plugin CI to build the shaded JAR, generate CycloneDX JSON SBOM files, inspect the final JAR, and upload the JAR, SBOMs, and inspection report as a 30-day workflow artifact.

The dependency-lock workflow successfully regenerated Gradle SHA-256 verification metadata for CycloneDX 3.6.1 after the first Paper CI attempt correctly rejected the plugin marker POM as not yet present in the verification metadata. The subsequent dependency-lock workflow run 48617552277 completed successfully. The metadata now contains checksums for CycloneDX plugin artifacts.

### Audit status

The pipeline is in place, but the final JAR and generated SBOM have not yet been inspected. Do not mark the transitive license audit complete until the Paper Plugin CI succeeds, its uploaded artifact is retrieved, and every SBOM component's declared license plus every bundled LICENSE/NOTICE file is reviewed. Missing or ambiguous license metadata must remain explicitly unresolved, not guessed.

The mutable Paper API SNAPSHOT limitation described above remains open.


## Final Paper plugin artifact audit (2026-12-10)

Added the detailed report at [`docs/legal/PAPER_PLUGIN_ARTIFACT_AUDIT.md`](PAPER_PLUGIN_ARTIFACT_AUDIT.md).

Paper Plugin CI run [48619764444](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48619764444) succeeded and uploaded the final shaded JAR, CycloneDX SBOMs, and inspection report as artifact `16439587891`.

Final JAR:
- `orvex-paper-plugin-0.1.0.jar`
- Size: 797,053 bytes
- SHA-256: `84b77cf66b093ecb1b7733e5e683a1e4a7db1ba83cc4241cb071849bbaddf3ce`

The inspection passed. It confirmed the required plugin and bundled library classes, no Paper/Bukkit API, Brigadier, or BungeeCord Chat classes in the JAR, no stale dependency signatures, and the bundled `META-INF/ORVEX-THIRD-PARTY-NOTICES.md`.

The CycloneDX SBOM contains 54 component records across compile and runtime classpaths: 31 Apache-2.0, 19 MIT, 1 EPL-1.0, and 3 without license metadata. The three missing metadata entries are Brigadier 1.3.10, Paper API 1.21.4-R0.1-SNAPSHOT, and BungeeCord Chat 1.20-R0.2-deprecated+build.19. Upstream source review identifies Brigadier as MIT and BungeeCord's parent project as Modified BSD 3-Clause; the exact deprecated Bungee artifact remains a provenance/metadata gap. Paper's 1.21.4 archive states a GPL-3.0 baseline with contributor-specific MIT exceptions. Paper API is compile-only and not bundled, but its use in a proprietary plugin requires legal review. Do not treat this as legal clearance.

The runtime libraries bundled in the JAR are covered by the full Apache-2.0 and MIT texts now included in the JAR's third-party notices.

Release gates still open:
1. Replace the mutable Paper API SNAPSHOT with an immutable, verifiable artifact.
2. Obtain legal review of the Paper API licensing and proprietary plugin distribution model.
3. Confirm exact provenance/license metadata for the deprecated Aikar BungeeCord Chat artifact, or replace it.
4. Re-run this audit against the exact release commit.

The detailed report distinguishes the full compile/runtime SBOM from the smaller set of components actually bundled in the shaded JAR.


## Reproducibility and staging verification update (2026-12-10)

The latest PR #7 head `0ee856ca8cd5e8a7d76ac767d0b972031d48504e32e7fcc8ea4f521707e398ce` passed all five relevant GitHub Actions workflows:

- [Rust CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48629787107): success. Formatting, Clippy, and workspace tests passed.
- [Dashboard CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48629787038): success. Clean `npm ci`, typecheck, tests, and production build passed.
- [Paper Plugin CI](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48629787255): success. Paper API checksums, two builds, byte-for-byte JAR comparison, SBOM generation, and artifact inspection passed.
- [Dependency lock generation](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48629787147): success. Cargo, npm, and Gradle lock state were generated/resolved and validated. All four lock/verification files exist on the PR branch.
- [Container Build and staging smoke test](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48629787360): success. All three service images built. A disposable staging stack started, API readiness and Dashboard were checked, database migrations were confirmed, and identity/server lifecycle smoke tests passed. The staging stack was stopped and its temporary environment removed.

### Paper API content verification

The mutable coordinate remains `io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT`, resolving in this run to `1.21.4-R0.1-20250925.065901-231`.

Before the build, CI verifies SHA-256 for all three resolved metadata artifacts:

- JAR: `3feb8489c6a603f5b7bb9f623cf67dae42b893827f8b5fedb2c2b69648c168a0`
- Gradle module metadata: `b2c1b3d6be7eb56e87a33ea7c9c9b72c4c07c4e4a2a836aea7be177e5781c073`
- POM: `b0e008e1d7252c084e74653667bdf23beb9e3a4f2a98927b636c4400a55f386d`

The trusted-artifact exception is narrow to this Paper API coordinate. A separate script checks the actual cached files against the committed hashes before the build, and the build then runs offline. This provides content pinning for the resolved files; it does not authenticate the publisher or remove the mutable SNAPSHOT coordinate. Replacing the SNAPSHOT with an immutable release artifact remains a release gate.

### Latest distributable artifact

The uploaded artifact for Paper Plugin CI run 48629787255 was downloaded and inspected independently.

- JAR: `orvex-paper-plugin-0.1.0.jar`
- SHA-256: `843c8033b0fb91266fae60b709ac20f0aae526f9d242d17f675bcc1eadf04a44`
- The first and second build outputs were byte-identical.
- Required plugin metadata and main class were present.
- Gson, Error Prone annotations, and Adventure serializer classes were present.
- No Bukkit or Paper API classes were bundled.
- No stale dependency signature metadata was found.
- `META-INF/ORVEX-THIRD-PARTY-NOTICES.md` is bundled.

The runtime CycloneDX SBOM contains 8 component records, including the Adventure BOM platform component. Seven actual third-party library components are bundled in the shaded JAR: Gson 2.11.0 and Error Prone Annotations 2.27.0 under Apache-2.0; Adventure API, Adventure Key, Adventure Text Serializer Plain 4.17.0, Examination API and Examination String 1.3.0 under MIT. The bundled notice contains the relevant Apache-2.0 and MIT license texts.

This runtime SBOM does not replace the separate review of compile-only server APIs or build-time Gradle plugin dependencies. In particular, Paper API's licensing and proprietary plugin distribution model still require legal review. The exact provenance of other compile-only components and the broader build-tooling license inventory remain separate audit tasks.

### Current status

Dependency resolution, reproducible Paper JAR build, CI, container image builds, and disposable staging smoke tests are verified on the current PR head. The dependency license audit is still preliminary and is not a legal clearance.

PR #7 remains Draft and unmerged. No changes were made to `main`; no production deployment was performed.


## Resolved Rust and npm license metadata inventory (2026-12-10)

CI now generates `docs/legal/DEPENDENCY_LICENSE_INVENTORY.md` from `cargo metadata --locked`, the committed npm package lock, and the Paper runtime CycloneDX SBOM.

Latest inventory results:

- Cargo: 315 third-party package/version records; 5 local ORVEX workspace packages excluded; 0 entries without declared license metadata.
- Dashboard npm: 119 resolved package records; 0 entries without declared license metadata.
- Paper runtime SBOM: 8 component records; 0 entries without declared license metadata. This includes the Adventure BOM platform record; seven library components are actually bundled in the shaded plugin JAR.

The metadata inventory is a discovery report, not a compatibility approval. Cargo metadata covers the resolved graph across dependency kinds, not a final list of libraries shipped in a single runtime artifact. npm lock metadata includes build tooling as well as packages that may not be present in the final browser bundle. Gradle's current SBOM is intentionally scoped to the shaded plugin runtime graph; Gradle build-time plugins and compile-only server APIs remain separate.

### License expressions requiring manual review

The resolved Cargo graph includes the following non-uniform license expressions or license families:

- Unicode-3.0 metadata on ICU and related Unicode packages, including `icu_collections`, `icu_locale_core`, `icu_normalizer`, `icu_properties`, `litemap`, `potential_utf`, `tinystr`, `writeable`, `yoke`, `zerofrom`, `zerotrie`, and `zerovec`.
- `webpki-roots` 0.26.11 and 1.0.12 report CDLA-Permissive-2.0.
- `ring` 0.17.14 reports Apache-2.0 AND ISC, so both license conditions need review.
- `matchit` 0.8.4 reports MIT AND BSD-3-Clause.
- `r-efi` 5.3.0 and 7.2.0 report MIT OR Apache-2.0 OR LGPL-2.1-or-later. The SPDX OR expression indicates alternatives in metadata, but the selected license path and bundled notice still need confirmation from the exact crate sources.
- Some packages report BSL-1.0, Zlib, 0BSD, BSD-3-Clause, or combined expressions.

The npm graph includes `caniuse-lite` 1.0.30001832 under CC-BY-4.0 and `source-map-js` 1.3.0 under BSD-3-Clause. Confirm whether these packages' data or code are present in the distributed Dashboard artifact and preserve any required attribution.

No missing license metadata was found in these three generated inventories. That does not prove that the reported metadata is correct, that every license text has been collected, or that the ORVEX proprietary distribution model is compatible with every dependency.

### Required follow-up

1. Inspect exact source package license files for Unicode-3.0, CDLA-Permissive-2.0, CC-BY-4.0, and combined license expressions.
2. Determine which Cargo and npm dependencies are actually included in API/Worker container images and the final Dashboard bundle.
3. Generate and inspect notices for the distributed API, Worker, Dashboard, and Paper plugin artifacts.
4. Review Gradle build-time plugins and compile-only Paper/Log4j dependencies separately.
5. Obtain legal review for any license whose conditions interact with the proprietary distribution model.

The metadata inventory is generated and committed in the PR branch. The broader third-party compliance review remains open.


## Manual triage of non-standard license metadata (2026-12-10)

This is a preliminary interpretation of the SPDX metadata and upstream license descriptions. It does not replace checking the exact source archive for every resolved version.

### Unicode-3.0

The Unicode License v3 is an OSI-approved permissive license. Its notice requires the copyright and permission notice to accompany copies of the relevant data/software or appear in associated documentation. Include the exact upstream notice for the ICU/Unicode packages where their code or data is distributed.

Sources:
- [OSI: Unicode License v3](https://opensource.org/license/unicode-3.0)
- [Unicode Consortium licensing FAQ](https://www.unicode.org/faq/unicode_license.html)

### CDLA-Permissive-2.0

The two resolved `webpki-roots` versions report CDLA-Permissive-2.0. Upstream describes the package as containing trusted CA root data derived from CCADB. Section 2.1 of CDLA-Permissive-2.0 requires the agreement text to be made available when sharing the data. The CDLA FAQ explains that version 2.0 deliberately does not impose the old version 1.0 attribution-notice requirement. Keep the complete agreement text in the applicable third-party notices if the data is distributed.

Sources:
- [webpki-roots upstream repository](https://github.com/rustls/webpki-roots)
- [CDLA-Permissive-2.0 FAQ](https://cdla.dev/faq-resources/faq/)
- [SPDX: CDLA-Permissive-2.0](https://spdx.org/licenses/CDLA-Permissive-2.0.html)

### CC-BY-4.0 in the Dashboard lockfile

`caniuse-lite@1.0.30001832` reports CC-BY-4.0 and is marked `dev: true` in `package-lock.json`. The license requires appropriate credit, a link to the license, and an indication of changes when licensed material is shared. The lockfile classification indicates a development dependency; it does not prove whether any of its data is copied into the production bundle. Check the actual Dashboard build output before deciding whether its attribution belongs in the shipped notices.

Sources:
- [caniuse-lite upstream LICENSE](https://github.com/browserslist/caniuse-lite/blob/main/LICENSE)
- [Creative Commons Attribution 4.0 legal code](https://creativecommons.org/licenses/by/4.0/legalcode.en)

### Combined and alternative expressions

- `ring@0.17.14` reports `Apache-2.0 AND ISC`. Its upstream source tree contains separate license files for Apache-derived code and ISC-licensed code, including `LICENSE`, `LICENSE-BoringSSL`, and `LICENSE-other-bits`. Preserve the applicable notices from the exact crate archive.
- `matchit@0.8.4` reports `MIT AND BSD-3-Clause`. Preserve both applicable license notices.
- `r-efi@5.3.0` and `r-efi@7.2.0` report `MIT OR Apache-2.0 OR LGPL-2.1-or-later`. The `OR` expression describes alternatives, so the LGPL option does not by itself establish that the project must distribute under LGPL. Verify that the exact crate archives provide the MIT and/or Apache alternatives and select one explicitly in the notices/compliance record.
- `source-map-js@1.3.0` and `caniuse-lite@1.0.30001832` are both marked `dev: true` in the npm lockfile. Their inclusion in a distributable artifact must be determined from the final build output, not from the lockfile alone.

Sources:
- [ring 0.17.14 license files](https://docs.rs/crate/ring/0.17.14/source/LICENSE)
- [SPDX: MIT](https://spdx.org/licenses/MIT.html)
- [SPDX: BSD-3-Clause](https://spdx.org/licenses/BSD-3-Clause)
- [SPDX: ISC](https://spdx.org/licenses/ISC)

### Triage result

No immediate copyleft blocker is established by these metadata expressions alone. The remaining work is to inspect the exact source archives, identify which components are shipped in each API/Worker/Dashboard artifact, and generate notices containing the required license texts and copyright statements. Do not treat this triage as legal approval of the proprietary distribution model.


## Distribution notice generation (2026-12-10)

The dependency-lock workflow now generates docs/legal/THIRD_PARTY_NOTICES.md from resolved source trees:
- API and Worker: Cargo normal,build dependency edges for each release package. Dev-only dependencies are excluded.
- Dashboard: the production graph from npm ls --omit=dev --all.
- License and notice files are copied from the exact Cargo registry and npm package directories present in the locked build.
- Identical legal text is deduplicated within each artifact section and retains package/version associations.
- Packages with no discoverable packaged license/notice text are explicitly marked MANUAL REVIEW REQUIRED. Metadata alone does not count as a fulfilled notice.

The API and Worker container images install the generated notice at /usr/share/doc/orvex/THIRD_PARTY_NOTICES.md. The Dashboard image serves it as /THIRD_PARTY_NOTICES.md. The Paper plugin retains its separately embedded META-INF/ORVEX-THIRD-PARTY-NOTICES.md.

Container base-image and operating-system packages remain outside this application-dependency notice. Debian/Alpine packages, nginx, ca-certificates, curl, and the Rust/Node build toolchains still need a separate image SBOM and license review. The generated notices are a distribution aid, not a legal clearance.


### Target-specific r-efi packages

r-efi@5.3.0 and r-efi@7.2.0 remain in Cargo.lock and therefore appear in the metadata inventory. They do not appear in the API or Worker production dependency graphs resolved for the Linux CI runner, so they are not included in the current Linux artifact notices. This is a target-scoped result, not a conclusion that their licenses were reviewed for every platform. If ORVEX adds Windows, UEFI, or another target that resolves these packages, generate that target's dependency graph and include the exact archive notices before distributing it.

### crc-catalog 2.5.0 notice files

crc-catalog@2.5.0 declares MIT OR Apache-2.0. Its packaged license files use SPDX names under LICENSES/ (Apache-2.0.txt and MIT.txt), rather than the common LICENSE-* naming convention. The notice generator now recognizes these SPDX-named files and includes both in the generated API/Worker notices. The package's upstream source is https://github.com/akhilles/crc-catalog. The generated report records the package/version association for each included text.


## Runtime container image audit (2026-12-11)

Added [CONTAINER_IMAGE_LICENSE_AUDIT.md](CONTAINER_IMAGE_LICENSE_AUDIT.md) from the final-image SBOM artifacts generated by Container Build workflow [48797636702](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48797636702).

| Image | Runtime package records | No usable license expression | Unresolved LicenseRef terms | Manual-review flags |
|---|---:|---:|---:|---:|
| API, Debian 12 | 106 | 21 | 79 | 103 |
| Worker, Debian 12 | 91 | 15 | 68 | 89 |
| Dashboard, Alpine 3.21.3 | 68 | 6 | 9 | 41 |

The scanner extracted 105, 90, and 5 runtime legal-text files respectively. It flagged package metadata containing GPL/LGPL and custom LicenseRef expressions. These are review signals, not a conclusion that each listed license applies to every binary file in the package. The exact Debian/Alpine copyright files and installed binary scope still require manual review. No container image is cleared for proprietary commercial distribution by this report.

The current Dockerfiles also use mutable base-image tags (`debian:bookworm-slim`, `node:22-bookworm-slim`, and `nginx:1.27-alpine`). Pin verified image digests and platforms before a reproducible release.

## Paper API immutable-version assessment (2026-12-11)

The official Paper 1.21.4 archive's plugin-developer instructions still declare `io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT` as the compile-only dependency: https://github.com/PaperMC/Paper-archive/blob/ver/1.21.4/README.md. No immutable 1.21.4 release coordinate was established during this review. Do not invent a release version or switch to an unverified mirror.

The PR retains the exact resolved timestamped build `1.21.4-R0.1-20250925.065901-231` and verifies SHA-256 for its JAR, Gradle module metadata, and POM before the offline build. This pins reviewed bytes, but it does not make the declared SNAPSHOT coordinate immutable or authenticate the publisher. This finding applies only to the superseded 1.21.4 target. The current Paper 26.3 target uses the stable coordinate documented below.


## Current Paper plugin compatibility update (2026-12-16)

The plugin build has been moved from Paper 1.21.4 / Java 21 to the deployed Paper 26.3 build 277 / Java 25 runtime. The compile-only dependency is pinned to `io.papermc.paper:paper-api:26.3.build.277-stable`; its JAR, Gradle module metadata, and POM are checked against committed SHA-256 values before the strict dependency-verification build. Gradle 9.9.4, Shadow 9.6.1, and the existing CycloneDX 3.6.1 plugin are used in CI.

The plugin no longer shades Adventure classes. Paper 26.3 supplies Adventure 5.2.0, including the plain-text serializer used by command feedback. The plugin artifact verifier now rejects bundled Bukkit, Paper, or Adventure API classes. Gson remains bundled as a plugin runtime dependency. The CycloneDX runtime SBOM was regenerated by Paper Plugin CI for this update. The reviewed runtime graph contains Gson 2.11.0 and Error Prone Annotations 2.27.0, both Apache-2.0. `DEPENDENCY_LICENSE_INVENTORY.md` now reflects those two runtime components and records the SBOM digest. Paper API and server distribution licensing still require separate legal review.

Paper's `plugin.yml` documentation currently lists API compatibility levels through `26.2`; the descriptor uses `26.2` while the compile-time API is pinned to the exact 26.3 server build. This metadata value is not a claim that the plugin was built against Paper 26.2. The Paper API and server distribution licensing still requires review before commercial distribution.
