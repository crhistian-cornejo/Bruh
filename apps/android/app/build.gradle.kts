plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}
val out = providers.gradleProperty("bruhOut").getOrElse(System.getProperty("user.home") + "/Library/Caches/bruh-build/android")

android {
    namespace = "pe.corx.bruh"
    // Android 17, with the second minor release of the platform.
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    // Named so AGP strips the Rust with the NDK that built it, instead of fetching another.
    ndkVersion = "30.0.16248370"
    defaultConfig {
        applicationId = "pe.corx.bruh.movil"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "0.0.1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    sourceSets["main"].jniLibs.directories.add("$out/jniLibs")
    sourceSets["main"].assets.directories.add("$out/assets")
    buildFeatures { compose = true }
    // A text without its Spanish or its Chinese stops the release build.
    lint { fatal += "MissingTranslation" }
    buildTypes {
        release {
            // Signed with the key of the computer that builds it, so that it can be installed as it is. `build.sh unsigned` leaves it without.
            if (!providers.gradleProperty("bruhUnsigned").isPresent) signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    val compose = platform("androidx.compose:compose-bom:2026.12.00")
    implementation(compose)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.core:core-ktx:1.20.0")
    val camera = "1.7.0"
    implementation("androidx.camera:camera-camera2:$camera")
    implementation("androidx.camera:camera-lifecycle:$camera")
    implementation("androidx.camera:camera-view:$camera")
    // Reads the QR in the phone itself, with no Google Play.
    implementation("com.google.zxing:core:3.6.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    val mark = "0.33.0"
    implementation("org.commonmark:commonmark:$mark")
    implementation("org.commonmark:commonmark-ext-gfm-tables:$mark")
    implementation("org.commonmark:commonmark-ext-gfm-strikethrough:$mark")
    implementation("org.commonmark:commonmark-ext-task-list-items:$mark")
    implementation("org.commonmark:commonmark-ext-autolink:$mark")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
