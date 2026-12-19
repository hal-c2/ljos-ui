plugins {
    id("com.android.application")
}

android {
    namespace = "@APPLICATION_ID@"
    compileSdk = 36

    defaultConfig {
        applicationId = "@APPLICATION_ID@"
        minSdk = 26
        targetSdk = 36
        versionCode = @VERSION_CODE@
        versionName = "@VERSION_NAME@"
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    // A release is signed with the key the environment names, read as
    // Gradle runs so no password is written into the project; without one
    // it is signed with the debug key, a package to try, not to publish.
    val keystore = System.getenv("LJOS_ANDROID_KEYSTORE")
    if (keystore != null) {
        signingConfigs.create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("LJOS_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("LJOS_ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("LJOS_ANDROID_KEY_PASSWORD")
        }
    }

    buildTypes {
        getByName("release") {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName(if (keystore != null) "release" else "debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // cargo-ndk puts the application's library here, one directory an ABI.
    sourceSets["main"].jniLibs.srcDirs("src/main/jniLibs")
}

dependencies {
    // android-activity 0.6.1 is written against GameActivity 4.4.0.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core:1.17.0")
    // A page's start runs before its own scripts (LjosWebView.startEarly).
    implementation("androidx.webkit:webkit:1.14.0")
@OWN_DEPENDENCY@
}
