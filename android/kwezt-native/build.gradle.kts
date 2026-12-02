plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

val godotVersion = "4.7.2.stable"

android {
    namespace = "io.github.triplestandart.kwezt.android"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }

    // Name the outputs kwezt-native-debug.aar / kwezt-native-release.aar
    libraryVariants.all {
        outputs.all {
            (this as com.android.build.gradle.internal.api.LibraryVariantOutputImpl).outputFileName =
                "kwezt-native-${name}.aar"
        }
    }
}

dependencies {
    // Provided by the Godot app at runtime; only needed to compile the plugin class.
    compileOnly("org.godotengine:godot:$godotVersion")
}

// Copies the AARs into the Godot project's addon folder: ./gradlew copyToGodot
tasks.register<Copy>("copyToGodot") {
    dependsOn("assembleDebug", "assembleRelease")
    from(layout.buildDirectory.dir("outputs/aar"))
    include("*.aar")
    into(rootProject.layout.projectDirectory.dir("../app/addons/kwezt_native/bin"))
}
