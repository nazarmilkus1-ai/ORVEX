pluginManagement {
    repositories {
        // Google-hosted Maven Central mirror is a fallback for Central rate limits.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        gradlePluginPortal()
    }
}

rootProject.name = "orvex-paper-plugin"
