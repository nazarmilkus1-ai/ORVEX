plugins {
    java
    id("com.gradleup.shadow") version "8.3.6"
    id("org.cyclonedx.bom") version "3.6.1"
}

group = "dev.orvex"
version = "0.1.0"

repositories {
    mavenCentral()
    maven("https://repo.papermc.io/repository/maven-public/")
}

dependencies {
    // Keep the Maven SNAPSHOT coordinate; verification-metadata.xml pins the resolved timestamped artifact by SHA-256.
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


// Include both runtime-shaded libraries and server-provided compile-time APIs.
// Test-only dependencies are excluded from the distributable component inventory.
tasks.cyclonedxDirectBom {
    includeConfigs = listOf("runtimeClasspath", "compileClasspath")
    skipConfigs = listOf("(?i).*test.*")
    failOnUnresolvedDependencies = true
}


// Make archive bytes independent of the runner's filesystem timestamps.
tasks.withType<org.gradle.api.tasks.bundling.AbstractArchiveTask>().configureEach {
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}
