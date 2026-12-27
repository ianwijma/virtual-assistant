# The generated UniFFI bindings call the Rust library through JNA, which finds
# native methods, callbacks and structure fields by name at run time.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class uniffi.** { *; }

# Rust calls MainActivity.openAppSettings through JNI by name (app_settings.rs).
-keepclassmembers class app.heem.client.MainActivity {
    public void openAppSettings();
}

# And MainActivity.openDoNotDisturbSettings the same way.
-keepclassmembers class app.heem.client.MainActivity {
    public void openDoNotDisturbSettings();
}

# And MainActivity.restartApp the same way (reset/mod.rs).
-keepclassmembers class app.heem.client.MainActivity {
    public void restartApp();
}

# And MainActivity.leaveKiosk (kiosk_exit.rs).
-keepclassmembers class app.heem.client.MainActivity {
    public void leaveKiosk();
}

# And the server search (discovery/android.rs).
-keepclassmembers class app.heem.client.MainActivity {
    public void updateServerSearch();
}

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