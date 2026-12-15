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

# `NativeBridge` is implemented by Rust through JNI (`checkNotifications` in `friends/background.rs`;
# `wantsFrame` and `deliverFrame` in `recognize/live.rs`): the names of the class and of each method
# cannot change.
-keep class com.estigio.tapete.extra.NativeBridge { *; }
# WorkManager stores the worker's class name with the periodic job and creates it by reflection.
# Those in `proxybuilder` are the names 4.1 and 4.2 stored (`LegacyWorkers.kt`): their job runs until
# the updated app is first opened.
-keep class com.estigio.tapete.extra.FriendNotificationsWorker { *; }
-keep class com.estigio.proxybuilder.extra.FriendNotificationsWorker { *; }
-keep class com.estigio.proxybuilder.extra.AvisosAmigos { *; }

# WorkManager keeps its queue in a Room database and creates it by reflection
# (`WorkDatabase_Impl()`) when the process starts (`androidx.startup.InitializationProvider`).
# Room only asks for `-keep class * extends RoomDatabase`, which in R8 full mode (the AGP 9 one)
# no longer keeps the constructor: release 4.0.0 closed as soon as it opened. It has to be kept.
-keep class * extends androidx.room.RoomDatabase { <init>(); }
