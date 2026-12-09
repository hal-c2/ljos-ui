// The application's own Java, manifest entries and resources, from the
// directory its package's [package.metadata.ljos.android] dir names: a
// library the application depends on, so Gradle merges its manifest into
// the template's. Written only for a package that names one.
plugins {
    id("com.android.library")
}

android {
    namespace = "@OWN_NAMESPACE@"
    compileSdk = 36

    defaultConfig {
        minSdk = 26
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets["main"].apply {
@OWN_SOURCES@
    }
}

dependencies {
@OWN_DEPENDENCIES@
}
