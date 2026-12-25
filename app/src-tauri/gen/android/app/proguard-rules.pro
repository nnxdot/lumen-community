# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile
# The barcode scanner (tauri-plugin-barcode-scanner): ML Kit and the plugin reach classes by reflection, and the
# release build's shrinking broke them (a NullPointerException inside ML Kit as soon as the camera ran).
-keep class app.tauri.barcodescanner.** { *; }
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_barcode.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_common.** { *; }
-keep class com.google.android.gms.internal.mlkit_vision_barcode_bundled.** { *; }
# Round 13: Jetpack WindowManager (Hinge.kt, a foldable's fold) reaches the phone maker's window extensions by
# reflection and implements their interfaces; the release build's shrinking must leave both as they are.
-keep class androidx.window.** { *; }
-dontwarn androidx.window.extensions.**
-dontwarn androidx.window.sidecar.**
