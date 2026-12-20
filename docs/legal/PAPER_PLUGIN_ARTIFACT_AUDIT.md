# Paper plugin dependency and artifact audit

Audit date: 2026-12-10  
Source branch: `chore/reproducible-dependency-locks`  
Paper Plugin CI run: [48628114524](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48628114524)  
Workflow artifact ID: `16446610558`  
Artifact archive SHA-256: `e1a4a83323c7dcf563d7de3020b6bd1501e74fef948bdb7c77e08c74d5164e4b`

## 1. Final shaded JAR

Artifact: `orvex-paper-plugin-0.1.0.jar`  
Size: 797,053 bytes  
SHA-256: `843c8033b0fb91266fae60b709ac20f0aae526f9d242d17f675bcc1eadf04a44`

The final artifact inspection passed:

- `plugin.yml` is present.
- `dev/orvex/paper/OrvexPlugin.class` is present.
- Gson and Adventure plain serializer classes are present.
- `META-INF/ORVEX-THIRD-PARTY-NOTICES.md` is present.
- No `org/bukkit`, Brigadier, or BungeeCord Chat classes are packaged.
- No dependency signature metadata (`.SF`, `.RSA`, `.DSA`, `.EC`) remains in the shaded JAR.
- The plugin JAR contains 591 class files: 333 under `net/kyori`, 250 under `com/google`, 7 under `dev/orvex`, and one Java module descriptor.

The artifact is a shaded plugin JAR. Paper/Bukkit, Brigadier, and BungeeCord Chat are compile-only dependencies and were not found in the distributable.

## 2. Bundled runtime components

The final JAR contains these third-party runtime libraries:

| Component | Version | License |
|---|---:|---|
| Gson | 2.11.0 | Apache-2.0 |
| Error Prone Annotations | 2.27.0 | Apache-2.0 |
| Adventure API | 4.17.0 | MIT |
| Adventure Key | 4.17.0 | MIT |
| Adventure Text Serializer Plain | 4.17.0 | MIT |
| Examination API | 1.3.0 | MIT |
| Examination String | 1.3.0 | MIT |

The JAR now contains the full Apache-2.0 and MIT license texts and copyright notices for these bundled components in `META-INF/ORVEX-THIRD-PARTY-NOTICES.md`.

## 3. Resolved dependency graph

The full compile/runtime graph was inventoried in earlier CI run [48619063476](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48619063476). It contains 54 component records. Some artifacts appear at different versions in compile and runtime classpaths, so this count is not a count of unique JARs shipped in the final plugin.

The final distributable SBOM from run [48628114524](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48628114524) is scoped to `runtimeClasspath` and contains 8 components, including the Adventure BOM POM. Seven JAR components have no machine-readable license expression in the SBOM. Their upstream licenses were manually reviewed and are listed in Section 2. The full license texts and copyright notices are bundled in the plugin JAR.

License metadata reported by the SBOM:

- Apache-2.0: 31 component records.
- MIT: 19 component records.
- EPL-1.0: 1 component record.
- No license metadata in the resolved POM/module metadata: 3 component records.

### Apache-2.0 components

- `com.google.auto.service:auto-service-annotations:1.1.1`
- `com.google.code.findbugs:jsr305:3.0.2`
- `com.google.code.gson:gson:2.11.0`
- `com.google.errorprone:error_prone_annotations:2.27.0`
- `com.google.errorprone:error_prone_annotations:2.28.0`
- `com.google.guava:failureaccess:1.0.2`
- `com.google.guava:guava:33.3.1-jre`
- `com.google.guava:listenablefuture:9999.0-empty-to-avoid-conflict-with-guava`
- `com.google.j2objc:j2objc-annotations:3.0.0`
- `com.googlecode.json-simple:json-simple:1.1.1`
- `it.unimi.dsi:fastutil:8.5.15`
- `javax.inject:javax.inject:1`
- `org.apache.commons:commons-lang3:3.12.0`
- `org.apache.logging.log4j:log4j-api:2.24.3`
- `org.apache.logging.log4j:log4j-core:2.24.3`
- `org.apache.maven.resolver:maven-resolver-api:1.9.18`
- `org.apache.maven.resolver:maven-resolver-impl:1.9.18`
- `org.apache.maven.resolver:maven-resolver-named-locks:1.9.18`
- `org.apache.maven.resolver:maven-resolver-spi:1.9.18`
- `org.apache.maven.resolver:maven-resolver-util:1.9.18`
- `org.apache.maven:maven-artifact:3.9.6`
- `org.apache.maven:maven-builder-support:3.9.6`
- `org.apache.maven:maven-model-builder:3.9.6`
- `org.apache.maven:maven-model:3.9.6`
- `org.apache.maven:maven-repository-metadata:3.9.6`
- `org.apache.maven:maven-resolver-provider:3.9.6`
- `org.codehaus.plexus:plexus-interpolation:1.26`
- `org.codehaus.plexus:plexus-utils:3.5.1`
- `org.jetbrains:annotations:26.0.2`
- `org.jspecify:jspecify:1.0.0`
- `org.yaml:snakeyaml:2.2`

### MIT components

- `net.kyori:adventure-api:4.17.0`
- `net.kyori:adventure-api:4.20.0`
- `net.kyori:adventure-bom:4.17.0`
- `net.kyori:adventure-bom:4.20.0`
- `net.kyori:adventure-key:4.17.0`
- `net.kyori:adventure-key:4.20.0`
- `net.kyori:adventure-text-logger-slf4j:4.20.0`
- `net.kyori:adventure-text-minimessage:4.20.0`
- `net.kyori:adventure-text-serializer-gson:4.20.0`
- `net.kyori:adventure-text-serializer-json:4.20.0`
- `net.kyori:adventure-text-serializer-legacy:4.20.0`
- `net.kyori:adventure-text-serializer-plain:4.17.0`
- `net.kyori:adventure-text-serializer-plain:4.20.0`
- `net.kyori:examination-api:1.3.0`
- `net.kyori:examination-string:1.3.0`
- `net.kyori:option:1.1.0`
- `org.checkerframework:checker-qual:3.43.0`
- `org.joml:joml:1.10.8`
- `org.slf4j:slf4j-api:2.0.9`

### EPL-1.0 component

- `org.eclipse.sisu:org.eclipse.sisu.inject:0.9.0.M2`

This component is part of the compile dependency graph and was not found in the shaded JAR.

## 4. Components without license metadata

The SBOM reports no license expression for these three compile-time components:

| Component | Upstream review | Packaging status |
|---|---|---|
| `com.mojang:brigadier:1.3.10` | Mojang's upstream repository identifies Brigadier as MIT licensed. | Compile-only; no Brigadier classes in JAR. |
| `net.md-5:bungeecord-chat:1.20-R0.2-deprecated+build.19` | SpigotMC's BungeeCord parent POM identifies the upstream project license as Modified BSD 3-Clause. The exact deprecated Aikar build has no license declaration in the SBOM, so its precise provenance remains a metadata gap. | Compile-only; no BungeeCord Chat classes in JAR. |
| `io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT` | Paper-archive states Paper inherits GPL-3.0 from upstream projects, with specified contributors' work under MIT. The API POM itself does not provide a machine-readable license declaration. | Compile-only; no Bukkit/Paper API classes in JAR. |

The Paper API licensing position requires legal review before proprietary commercial distribution. The project-level GPL statement and contributor exceptions do not, by themselves, establish the exact license status of every class in the resolved API artifact or settle whether a plugin linking against it has additional obligations. No legal conclusion is made here.

The Paper API remains a mutable SNAPSHOT coordinate. Its resolved timestamped build is `1.21.4-R0.1-20250925.065901-231`. Gradle's built-in verification has a narrow trusted-artifact rule for this exact module version. Before any offline build, CI refreshes the dependency and checks the actual cached JAR, Gradle module metadata, and POM against `apps/paper-plugin/gradle/paper-api-checksums.sha256`. The three expected SHA-256 values are recorded there. If any file changes, the guard fails. This pins the reviewed bytes; it does not authenticate the publisher or make the SNAPSHOT coordinate immutable.

## 5. Sources reviewed

- Gson 2.11.0 license: https://github.com/google/gson/blob/gson-parent-2.11.0/LICENSE
- Error Prone upstream license and source headers: https://github.com/google/error-prone
- Adventure license: https://github.com/PaperMC/adventure/blob/main/5/license.txt
- Examination license: https://github.com/KyoriPowered/examination/blob/main/license.txt
- Brigadier repository and MIT license: https://github.com/Mojang/brigadier
- Paper 1.21.4 archive license statement: https://github.com/PaperMC/Paper-archive/blob/ver/1.21.4/LICENSE.md
- Paper GPL license text: https://github.com/PaperMC/Paper-archive/blob/ver/1.21.4/licenses/GPL.md
- BungeeCord parent POM and Modified BSD 3-Clause license: https://github.com/SpigotMC/BungeeCord/blob/master/pom.xml and https://github.com/SpigotMC/BungeeCord/blob/master/LICENSE

## 6. Result and remaining release gates

The final shaded JAR passed structural inspection and now carries the license notices for the runtime libraries that it actually bundles. CI built it twice in offline mode and compared the files byte-for-byte. Both builds produced SHA-256 `843c8033b0fb91266fae60b709ac20f0aae526f9d242d17f675bcc1eadf04a44`.

The full compile/runtime inventory is recorded from the earlier 54-component SBOM. The latest distributable SBOM covers the 8 runtime components; its seven missing machine-readable license expressions are resolved by the manual upstream review and bundled notices.

This is a technical packaging and dependency audit, not a legal clearance. Before a commercial release:
1. Replace the Paper API SNAPSHOT with an immutable published artifact if PaperMC provides one. Until then, keep the exact three-file SHA-256 guard and require a deliberate review for any checksum update.
2. Obtain a legal review of the Paper API licensing and the proprietary plugin distribution model.
3. Confirm the exact provenance/license declaration for the deprecated Aikar BungeeCord Chat artifact, or replace it with a current artifact whose metadata is complete.
4. Improve machine-readable license metadata for the seven runtime SBOM components.
5. Regenerate and inspect the SBOM and JAR for the exact release commit.

At the time of this audit, PR #7 was Draft and unmerged. PR #7 was later merged into `main` on 2026-12-19. No production deployment was performed.


## 7. Reproducible build and Paper API checksum guard

Paper Plugin CI run [48628114524](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48628114524) completed successfully. It:
- refreshed and verified the Paper API JAR, Gradle module metadata, and POM against the committed SHA-256 baseline;
- built the plugin twice using cached dependencies in offline mode;
- compared the two shaded JARs byte-for-byte;
- inspected the final JAR and uploaded the JAR, runtime SBOMs, and inspection report.

Verified Paper API checksums:
- JAR: `3feb8489c6a603f5b7bb9f623cf67dae42b893827f8b5fedb2c2b69648c168a0`
- Module metadata: `b2c1b3d6be7eb56e87a33ea7c9c9b72c4c07c4e4a2a836aea7be177e5781c073`
- POM: `b0e008e1d7252c084e74653667bdf23beb9e3a4f2a98927b636c4400a55f386d`

The exact trusted-artifact rule is documented in `apps/paper-plugin/gradle/verification-metadata.xml`. Gradle's trusted-artifact rule bypasses its own verification for the matched component, so the custom checksum guard is mandatory and runs before the offline build. It is intentionally scoped to the exact Paper API group, name, and SNAPSHOT version. It is not a general trust rule.

The lock-generation workflow [48628114472](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48628114472) also passed, including Rust locked checks, Paper API checksum guard, Gradle lock generation, and artifact inspection.


## Latest PR #7 artifact revalidation (2026-12-11)

Paper Plugin CI run [48797636692](https://github.com/nazarmilkus1-ai/ORVEX/actions/runs/48797636692) passed on source commit `f46660195fd7aefdca79d01674280cdee4b770adba08b35a5944f45c614a1244`.

The uploaded artifact is `orvex-paper-plugin-audit-b99655dd8a1447e5a322b61d00f5409303a698e9c003c1cc6ac156049ba10aaf` (artifact ID `16527249407`). The shaded JAR remains 797,053 bytes with SHA-256 `843c8033b0fb91266fae60b709ac20f0aae526f9d242d17f675bcc1eadf04a44`. The current CycloneDX runtime SBOM again contains 8 component records: 2 Apache-2.0 and 6 MIT. The seven library components packaged in the JAR remain covered by the embedded full Apache-2.0 and MIT notices; the eighth record is the Adventure BOM platform component.

The artifact revalidation does not clear the compile-only Paper API licensing question. The Paper API coordinate remains a mutable SNAPSHOT, content-pinned to timestamped build `1.21.4-R0.1-20250925.065901-231` by the separate three-file SHA-256 guard. Immutable dependency replacement and legal review remain open release gates.
