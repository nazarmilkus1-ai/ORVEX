pluginManagement {
    repositories {
        // Google-hosted Maven Central mirror reduces CI failures caused by Central rate limits.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
        gradlePluginPortal()
    }
}

rootProject.name = "orvex-paper-plugin"
