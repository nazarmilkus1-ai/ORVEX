plugins {
    java
    id("com.gradleup.shadow") version "8.3.6"
    id("org.cyclonedx.bom") version "3.6.1"
}

group = "dev.orvex"
version = "0.1.0"

repositories {
    // Prefer the Google-hosted Central mirror; keep canonical Central as fallback.
    maven("https://maven-central.storage-download.googleapis.com/maven2/")
    mavenCentral()
    maven("https://repo.papermc.io/repository/maven-public/")
}

dependencies {
    // The changing SNAPSHOT is checked against exact cached artifact hashes before offline builds.
    compileOnly("io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT")
    compileOnly("org.apache.logging.log4j:log4j-core:2.24.3")
    implementation("com.google.code.gson:gson:2.11.0")
    implementation("net.kyori:adventure-text-serializer-plain:4.17.0")
}

java {
    toolchain {
        languageVersion.set(JavaLanguageVersion.of(21))
    }
}

tasks.processResources {
    filteringCharset = "UTF-8"
    filesMatching("plugin.yml") {
        expand("version" to project.version)
    }
}


tasks.jar {
    archiveClassifier.set("plain")
}

tasks.shadowJar {
    archiveClassifier.set("")
}

dependencyLocking {
    lockAllConfigurations()
}


// The distributable SBOM covers the shaded runtime graph. Compile-only server APIs
// are documented separately because they are provided by the Paper server, not bundled.
tasks.cyclonedxDirectBom {
    includeConfigs = listOf("runtimeClasspath")
    skipConfigs = listOf("(?i).*test.*")
    failOnUnresolvedDependencies = true
}


// Make archive bytes independent of the runner's filesystem timestamps.
tasks.withType<org.gradle.api.tasks.bundling.AbstractArchiveTask>().configureEach {
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}


// Resolve both compile-time APIs and shaded runtime libraries before offline builds.
tasks.register("resolveBuildClasspathArtifacts") {
    doLast {
        listOf(configurations.compileClasspath.get(), configurations.runtimeClasspath.get()).forEach { configuration ->
            configuration.files.sortedBy { it.name }.forEach {
                println("Resolved ${configuration.name} artifact: ${it.name}")
            }
        }
    }
}
