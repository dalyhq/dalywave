# Сохраняем классы и методы моста JNI и фонового сервиса воспроизведения при минификации R8
-keep class rest.daly.wave.DalyWaveBridge { *; }
-keep class rest.daly.wave.DalyWaveBridge$* { *; }
-keep class rest.daly.wave.PlaybackService { *; }
-keep class rest.daly.wave.MainActivity$InsetsBridge { *; }
-keepclassmembers class * {
    native <methods>;
}
