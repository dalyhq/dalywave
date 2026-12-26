// Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.
package rest.daly.wave.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable

/** Цвета сайта: тёмная «Полночь» и светлая. */
object Ink {
    val brand1 @Composable @ReadOnlyComposable get() = ink(0xFF4B21FF, 0xFF4B21FF)
    val brand2 @Composable @ReadOnlyComposable get() = ink(0xFFB01CF0, 0xFFB01CF0)
    val brand3 @Composable @ReadOnlyComposable get() = ink(0xFFFF3D7A, 0xFFFF3D7A)
    val brand4 @Composable @ReadOnlyComposable get() = ink(0xFFFF9A3C, 0xFFFF9A3C)
    val ink0 @Composable @ReadOnlyComposable get() = ink(0xFF040507, 0xFFF2F3F5)
    val ink1 @Composable @ReadOnlyComposable get() = ink(0xFF08090C, 0xFFFFFFFF)
    val ink2 @Composable @ReadOnlyComposable get() = ink(0xFF0E1015, 0xFFFFFFFF)
    val ink3 @Composable @ReadOnlyComposable get() = ink(0xFF14171D, 0xFFEEF0F3)
    val ink4 @Composable @ReadOnlyComposable get() = ink(0xFF1B1F27, 0xFFFFFFFF)
    val glass @Composable @ReadOnlyComposable get() = ink(0xB30D0F14, 0xB8FFFFFF)
    val glassStrong @Composable @ReadOnlyComposable get() = ink(0xDB181B23, 0xE0FFFFFF)
    val glassBar @Composable @ReadOnlyComposable get() = ink(0xD10A0B0F, 0xD6FAFAFC)
    val hair @Composable @ReadOnlyComposable get() = ink(0x0FFFFFFF, 0x12101218)
    val line @Composable @ReadOnlyComposable get() = ink(0x17FFFFFF, 0x1A101218)
    val lineStrong @Composable @ReadOnlyComposable get() = ink(0x29FFFFFF, 0x2E101218)
    val fill1 @Composable @ReadOnlyComposable get() = ink(0x0AFFFFFF, 0x0A101218)
    val fill2 @Composable @ReadOnlyComposable get() = ink(0x13FFFFFF, 0x11101218)
    val fill3 @Composable @ReadOnlyComposable get() = ink(0x1FFFFFFF, 0x1A101218)
    val scrim @Composable @ReadOnlyComposable get() = ink(0xB8040507, 0x52101218)
    val text1 @Composable @ReadOnlyComposable get() = ink(0xFFF3F5F9, 0xFF101218)
    val text2 @Composable @ReadOnlyComposable get() = ink(0xADE8ECF4, 0xB3101218)
    val text3 @Composable @ReadOnlyComposable get() = ink(0x8FE8ECF4, 0x99101218)
    val text4 @Composable @ReadOnlyComposable get() = ink(0x52E8ECF4, 0x5C101218)
    val onLight @Composable @ReadOnlyComposable get() = ink(0xFF08090C, 0xFFFFFFFF)
    val success @Composable @ReadOnlyComposable get() = ink(0xFF7FDCAE, 0xFF1D7F52)
    val warning @Composable @ReadOnlyComposable get() = ink(0xFFF2C46D, 0xFF9A5D00)
    val danger @Composable @ReadOnlyComposable get() = ink(0xFFFF8080, 0xFFCC2F36)
    val moodEnergetic1 @Composable @ReadOnlyComposable get() = ink(0xFF7A2208, 0xFF7A2208)
    val moodEnergetic2 @Composable @ReadOnlyComposable get() = ink(0xFFFF6A1A, 0xFFFF6A1A)
    val moodEnergetic3 @Composable @ReadOnlyComposable get() = ink(0xFFFFD27A, 0xFFFFD27A)
    val moodHappy1 @Composable @ReadOnlyComposable get() = ink(0xFF5C0F5E, 0xFF5C0F5E)
    val moodHappy2 @Composable @ReadOnlyComposable get() = ink(0xFFFF4FA8, 0xFFFF4FA8)
    val moodHappy3 @Composable @ReadOnlyComposable get() = ink(0xFFFFE9A8, 0xFFFFE9A8)
    val moodCalm1 @Composable @ReadOnlyComposable get() = ink(0xFF0A2A52, 0xFF0A2A52)
    val moodCalm2 @Composable @ReadOnlyComposable get() = ink(0xFF1D8CBC, 0xFF1D8CBC)
    val moodCalm3 @Composable @ReadOnlyComposable get() = ink(0xFFAEF0FF, 0xFFAEF0FF)
    val moodSad1 @Composable @ReadOnlyComposable get() = ink(0xFF1C1946, 0xFF1C1946)
    val moodSad2 @Composable @ReadOnlyComposable get() = ink(0xFF5B50C4, 0xFF5B50C4)
    val moodSad3 @Composable @ReadOnlyComposable get() = ink(0xFFD3CCFF, 0xFFD3CCFF)
    val veil @Composable @ReadOnlyComposable get() = ink(0x8C080A0E, 0x6B101218)
    val scrollThumb @Composable @ReadOnlyComposable get() = ink(0x29FFFFFF, 0x2E101218)
    val scrollThumbHover @Composable @ReadOnlyComposable get() = ink(0x4DFFFFFF, 0x5C101218)
    val scrollOverlay @Composable @ReadOnlyComposable get() = ink(0x42FFFFFF, 0x3D101218)
    val scrollOverlayHover @Composable @ReadOnlyComposable get() = ink(0x75FFFFFF, 0x70101218)
    val overlay @Composable @ReadOnlyComposable get() = ink(0x80000000, 0x47101218)
    val sheet @Composable @ReadOnlyComposable get() = ink(0xEB181B23, 0xF0FAFAFC)
    val sheetSolid @Composable @ReadOnlyComposable get() = ink(0xFF181B23, 0xFFFAFAFC)
    val sheet2 @Composable @ReadOnlyComposable get() = ink(0xEB1E212A, 0xF5FFFFFF)
    val float @Composable @ReadOnlyComposable get() = ink(0xCC181B23, 0xDBFFFFFF)
    val floatBar @Composable @ReadOnlyComposable get() = ink(0xB816181F, 0xCCFFFFFF)
    val floatRing @Composable @ReadOnlyComposable get() = ink(0x12FFFFFF, 0x14101218)
    val floatDrop @Composable @ReadOnlyComposable get() = ink(0xE6000000, 0x33101218)
    val knob @Composable @ReadOnlyComposable get() = ink(0xFFFFFFFF, 0xFFFFFFFF)
    val glassBtn @Composable @ReadOnlyComposable get() = ink(0x73080A0E, 0xB8FFFFFF)
    val glassBtnHover @Composable @ReadOnlyComposable get() = ink(0x991C1F28, 0xE6FFFFFF)
    val stage @Composable @ReadOnlyComposable get() = ink(0xFF020509, 0xFFFBFAFC)
    val cardGlass @Composable @ReadOnlyComposable get() = ink(0x990A0C10, 0xB8FFFFFF)
    val sideBg @Composable @ReadOnlyComposable get() = ink(0xFF08090C, 0xFFF3F3F5)
    val sideEdge @Composable @ReadOnlyComposable get() = ink(0x0FFFFFFF, 0x00000000)
    val sideHover @Composable @ReadOnlyComposable get() = ink(0x0AFFFFFF, 0x0D101218)
    val sideActive @Composable @ReadOnlyComposable get() = ink(0x13FFFFFF, 0x14101218)
    val chart1 @Composable @ReadOnlyComposable get() = ink(0xFFFF4F8B, 0xFFE0306F)
    val chart2 @Composable @ReadOnlyComposable get() = ink(0xFF8ED8F5, 0xFF1E8FC0)
    val chart3 @Composable @ReadOnlyComposable get() = ink(0xFFB6ABFF, 0xFF6F5FE0)
    val chart4 @Composable @ReadOnlyComposable get() = ink(0xFFFFB26B, 0xFFD9740F)
    val chart5 @Composable @ReadOnlyComposable get() = ink(0xFF7FDCAE, 0xFF1F9A63)
    val chart6 @Composable @ReadOnlyComposable get() = ink(0xFFFF8FD6, 0xFFC93A9A)
}

/** Цвет настроения волны: акцент (тёмная тема, светлая) и спектр линии. */
object MoodPalette {
    val accent = mapOf(
        "any" to longArrayOf(0xFFFF7EB3, 0xFFD0245E),
        "energetic" to longArrayOf(0xFFFFB26B, 0xFFB54D00),
        "happy" to longArrayOf(0xFFFF8FD6, 0xFFB8237F),
        "calm" to longArrayOf(0xFF8ED8F5, 0xFF0A73A0),
        "sad" to longArrayOf(0xFFB6ABFF, 0xFF5B4CCC),
    )
    val spectrum = mapOf(
        "any" to longArrayOf(0xFF4B21FF, 0xFFB01CF0, 0xFFFF3D7A, 0xFFFF9A3C),
        "energetic" to longArrayOf(0xFF7A2208, 0xFFFF6A1A, 0xFFFFD27A, 0xFFFF6A1A),
        "happy" to longArrayOf(0xFF5C0F5E, 0xFFFF4FA8, 0xFFFFE9A8, 0xFFFF4FA8),
        "calm" to longArrayOf(0xFF0A2A52, 0xFF1D8CBC, 0xFFAEF0FF, 0xFF1D8CBC),
        "sad" to longArrayOf(0xFF1C1946, 0xFF5B50C4, 0xFFD3CCFF, 0xFF5B50C4),
    )
}
