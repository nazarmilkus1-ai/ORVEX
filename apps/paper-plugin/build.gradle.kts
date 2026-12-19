plugins {
    java
    id("com.gradleup.shadow") version "9.6.1"
    id("org.cyclonedx.bom") version "3.6.1"
}

group = "dev.orvex"
version = "0.1.0"

repositories {
    // Google-hosted Maven Central mirror is a fallback for Central rate limits.
    maven("https://maven-central.storage-download.googleapis.com/maven2/")
    mavenCentral()
    maven("https://repo.papermc.io/repository/maven-public/")
}

dependencies {
    // Pin the exact stable API build used by the deployed Paper 26.3 server.
    compileOnly("io.papermc.paper:paper-api:26.3.build.277-stable")
    compileOnly("org.apache.logging.log4j:log4j-core:2.26.0")
    implementation("com.google.code.gson:gson:2.11.0")
}

java {
    toolchain {
        languageVersion.set(JavaLanguageVersion.of(25))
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
