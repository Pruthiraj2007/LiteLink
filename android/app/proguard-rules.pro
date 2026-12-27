# ProGuard / R8 rules for LiteLink Release APK
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod

# Keep OkHttp / Okio reflection safely
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn javax.annotation.**
-dontwarn org.conscrypt.**

# Keep ZXing barcode scanner classes
-keep class com.journeyapps.barcodescanner.** { *; }
-keep class com.google.zxing.** { *; }

# Keep LiteLink services & activities
-keep class dev.litelink.android.** { *; }
