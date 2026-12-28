plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "dev.clipcraft.clipcraft"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "dev.clipcraft.clipcraft"
        minSdk = 29 // Android 10
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        externalNativeBuild {
            cmake {
                // Only what engine/android.sh has built.
                abiFilters += file("src/main/jniLibs").list().orEmpty().toList()
            }
        }
    }

    // The engine and FFmpeg come from engine/android.sh, through src/main/jniLibs.
    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
        }
    }

    // Unpacked at installation: the engine starts libclipcraft-reader.so, a program, for each media file.
    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }

    // The key of published versions: see "Signing" in README.md.
    val key = System.getenv("CLIPCRAFT_KEYSTORE")
    if (!key.isNullOrEmpty()) {
        signingConfigs.create("release") {
            storeFile = file(key)
            storePassword = System.getenv("CLIPCRAFT_KEYSTORE_PASSWORD")?.trim()
            keyAlias = "clipcraft"
            keyPassword = System.getenv("CLIPCRAFT_KEYSTORE_PASSWORD")?.trim()
        }
    }

    buildTypes {
        release {
            // Without that key, this machine's debug key.
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
