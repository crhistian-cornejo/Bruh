plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.5.0" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.5.0" apply false
}
// Everything built goes to the cache: this repository lives in a synced folder.
val out = providers.gradleProperty("bruhOut").getOrElse(System.getProperty("user.home") + "/Library/Caches/bruh-build/android")
allprojects { layout.buildDirectory = file("$out/build/$name") }
