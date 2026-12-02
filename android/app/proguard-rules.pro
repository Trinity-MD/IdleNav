# R8 / ProGuard rules for IdleNav Android

# Keep GeckoView & Gecko engine bindings intact
-keep class org.mozilla.geckoview.** { *; }
-dontwarn org.mozilla.geckoview.**
-keep class org.mozilla.gecko.** { *; }
-dontwarn org.mozilla.gecko.**
-keep class org.yaml.snakeyaml.** { *; }

# Keep IdleNav model/application entry points
-keep class br.com.trinityds.idlenav.** { *; }

# Kotlin / Coroutines
-dontwarn kotlinx.coroutines.**
