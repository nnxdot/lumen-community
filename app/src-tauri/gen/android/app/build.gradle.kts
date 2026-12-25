import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

android {
    compileSdk = 37
    namespace = "fyi.nnx.lumen.next"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        // PREVIEW.md: the Preview pane loads its forward at http://127.0.0.1; only there is plain http taken.
        manifestPlaceholders["networkConfig"] = "@xml/network_security_config"
        applicationId = "fyi.nnx.lumen.community"
        // Android 8.
        minSdk = 26
        targetSdk = 37
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            manifestPlaceholders["networkConfig"] = "@xml/network_security_debug"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
        // A push build's four Firebase values are resValues (below); newer Android Gradle plugins have them off by default.
        resValues = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    // Round 13 (10): a foldable's fold, for book mode and tabletop (Hinge.kt).
    implementation("androidx.window:window:1.3.0")
    implementation("androidx.window:window-java:1.3.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

// Push (docs/PUSH.md): off by default, and then this build has no Firebase and no push receiver. A build with push:
//   -PlumenPush=fcm -PlumenFcmAppId=<1:…:android:…> -PlumenFcmApiKey=<AIza…> -PlumenFcmSenderId=<number> -PlumenFcmProjectId=<id>
// from the owner's Firebase project (Project settings, the Android app). No google-services.json and no Google services
// plugin: these four become the string resources Firebase reads at start, which is all that plugin makes.
val pushFcm = (findProperty("lumenPush") as String?) == "fcm"
fun fcmValue(name: String): String =
    (findProperty(name) as String?) ?: throw GradleException("-PlumenPush=fcm needs -P$name (docs/PUSH.md)")

android {
    sourceSets {
        getByName("main").java.srcDir(if (pushFcm) "src/fcm/java" else "src/nofcm/java")
        if (pushFcm) {
            getByName("debug").manifest.srcFile("src/fcm/AndroidManifest.xml")
            getByName("release").manifest.srcFile("src/fcm/AndroidManifest.xml")
        }
    }
    defaultConfig {
        if (pushFcm) {
            resValue("string", "google_app_id", fcmValue("lumenFcmAppId"))
            resValue("string", "google_api_key", fcmValue("lumenFcmApiKey"))
            resValue("string", "gcm_defaultSenderId", fcmValue("lumenFcmSenderId"))
            resValue("string", "project_id", fcmValue("lumenFcmProjectId"))
        }
    }
}

dependencies {
    if (pushFcm) implementation("com.google.firebase:firebase-messaging:24.1.2")
}

apply(from = file("tauri.build.gradle.kts"))
