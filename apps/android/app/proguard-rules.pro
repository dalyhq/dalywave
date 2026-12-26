# Ядро зовёт эти методы по именам
-keep class rest.daly.wave.core.Native { *; }
-keep interface rest.daly.wave.core.NativeHost { *; }
-keep class * implements rest.daly.wave.core.NativeHost { *; }
