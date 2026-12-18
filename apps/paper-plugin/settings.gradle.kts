pluginManagement {
    repositories {
        // Resolve plugin marker artifacts from their canonical portal first.
        gradlePluginPortal()
        // Fallback for plugin transitives hosted on Maven Central during rate limits.
        maven("https://maven-central.storage-download.googleapis.com/maven2/")
    }
}

rootProject.name = "orvex-paper-plugin"
