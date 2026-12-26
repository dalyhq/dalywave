package rest.daly.wave.ui

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import rest.daly.wave.R
import rest.daly.wave.api.WaveMood
import rest.daly.wave.app.Prefs
import rest.daly.wave.app.ThemeChoice
import rest.daly.wave.app.app

val LocalLight = staticCompositionLocalOf { false }
/** Широкое окно: разделы слева вместо панели внизу. */
val LocalWide = staticCompositionLocalOf { false }
/** Сколько внизу занимают панель и мини-плеер: списки прокручиваются из-под них. */
val LocalBottom = compositionLocalOf { 0.dp }

@Composable @ReadOnlyComposable fun ink(dark: Long, light: Long) = Color(if (LocalLight.current) light else dark)
/** Акцент зависит от настроения волны — как на сайте. */
@Composable @ReadOnlyComposable fun accent(mood: WaveMood? = app.player.now.wave.settings.mood): Color = MoodPalette.accent.let { it[mood?.raw ?: "any"] ?: it.getValue("any") }.let { ink(it[0], it[1]) }

val Onest = FontFamily(Font(R.font.onest_regular), Font(R.font.onest_medium, FontWeight.Medium), Font(R.font.onest_semibold, FontWeight.SemiBold), Font(R.font.onest_bold, FontWeight.Bold))
val Medium = FontWeight.Medium
val SemiBold = FontWeight.SemiBold
val Bold = FontWeight.Bold

/** Поля: телефон — 16, шире — 32, а окна снизу ставят свои. */
val LocalPad = compositionLocalOf<Dp?> { null }
val pad: Dp @Composable @ReadOnlyComposable get() = LocalPad.current ?: if (LocalWide.current) 32.dp else 16.dp

@Composable fun DalyTheme(light: Boolean = when (Prefs.theme) { ThemeChoice.light -> true; ThemeChoice.dark -> false; ThemeChoice.system -> !isSystemInDarkTheme() }, content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalLight provides light) {
        val base = if (light) lightColorScheme() else darkColorScheme()
        val colors = base.copy(
            primary = accent(), onPrimary = Ink.onLight, background = Ink.ink1, onBackground = Ink.text1, surface = Ink.ink1, onSurface = Ink.text1, onSurfaceVariant = Ink.text2,
            surfaceContainer = Ink.sheetSolid, surfaceContainerLow = Ink.sheetSolid, surfaceContainerHigh = Ink.sheetSolid, surfaceContainerHighest = Ink.ink3,
            outline = Ink.text3, outlineVariant = Ink.line, secondaryContainer = accent().copy(alpha = 0.2f), onSecondaryContainer = Ink.text1, error = Ink.danger,
        )
        val plain = TextStyle(fontFamily = Onest)
        MaterialTheme(colors, typography = Typography().run { copy(bodyLarge = bodyLarge.merge(plain), bodyMedium = bodyMedium.merge(plain), labelLarge = labelLarge.merge(plain), titleLarge = titleLarge.merge(plain)) }, content = content)
    }
}

/** Текст приложения: размер, жирность, цвет. Растёт вместе с системной настройкой. */
@Composable fun Label(
    text: CharSequence, size: Number = 15, weight: FontWeight = FontWeight.Normal, color: Color = Ink.text1, modifier: Modifier = Modifier,
    lines: Int = 1, align: TextAlign? = null, tight: Boolean = size.toFloat() >= 20, height: TextUnit = if (lines == 1) 1.25.em else 1.35.em,
) {
    val style = TextStyle(color, size.toFloat().sp, weight, fontFamily = Onest, letterSpacing = if (tight) (-0.025).em else 0.em, lineHeight = height, textAlign = align ?: TextAlign.Unspecified, lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None))
    if (text is androidx.compose.ui.text.AnnotatedString) Text(text, modifier, style = style, maxLines = lines, overflow = TextOverflow.Ellipsis)
    else Text(text.toString(), modifier, style = style, maxLines = lines, overflow = TextOverflow.Ellipsis)
}
@Composable fun Note(text: CharSequence, modifier: Modifier = Modifier, color: Color = Ink.text3, lines: Int = 1, align: TextAlign? = null) = Label(text, 13, color = color, modifier = modifier, lines = lines, align = align)

@Composable fun Glyph(icon: Ph, size: Dp = 24.dp, tint: Color = Ink.text1, label: String? = null, modifier: Modifier = Modifier) = Icon(icon.vector, label, modifier.size(size), tint)

/** Нажатие со стандартным откликом Android и подписью для TalkBack. */
fun Modifier.tap(label: String? = null, role: Role = Role.Button, shape: Shape? = null, enabled: Boolean = true, onLong: (() -> Unit)? = null, onClick: () -> Unit): Modifier = composed {
    val view = LocalView.current
    (if (shape != null) clip(shape) else this).combinedClickable(
        null, ripple(color = Ink.text1), enabled, onClickLabel = label, role = role,
        onLongClick = onLong?.let { { view.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS); it() } }, hapticFeedbackEnabled = false, onClick = onClick,
    )
}

/** Кнопка-иконка; место для пальца — 48, на экране занимает `box`. */
@Composable fun IconButton(icon: Ph, label: String, size: Dp = 24.dp, box: Dp = 48.dp, tint: Color = Ink.text1, modifier: Modifier = Modifier, enabled: Boolean = true, onClick: () -> Unit) {
    Box(modifier.size(box).clip(CircleShape).tap(enabled = enabled, onClick = onClick).semantics { contentDescription = label }.alpha(if (enabled) 1f else 0.35f), Alignment.Center) { Glyph(icon, size, tint) }
}

/** Главная кнопка: белая на тёмном, чёрная на светлом. */
@Composable fun SolidButton(text: String, modifier: Modifier = Modifier, icon: Ph? = null, busy: Boolean = false, enabled: Boolean = true, wide: Boolean = true, onClick: () -> Unit) =
    ButtonShape(modifier.then(if (wide) Modifier.fillMaxWidth() else Modifier), Ink.text1, 52.dp, enabled && !busy, onClick) {
        if (busy) CircularProgressIndicator(Modifier.size(22.dp), Ink.onLight, 2.5.dp)
        else { icon?.let { Glyph(it, 18.dp, Ink.onLight, modifier = Modifier.padding(end = 0.dp)) }; Label(text, 16, SemiBold, Ink.onLight, Modifier.padding(start = if (icon == null) 0.dp else 8.dp)) }
    }
/** Второстепенная — серая капсула. */
@Composable fun SoftButton(text: String, modifier: Modifier = Modifier, icon: Ph? = null, enabled: Boolean = true, tint: Color = Ink.text1, height: Dp = 40.dp, onClick: () -> Unit) =
    ButtonShape(modifier, Ink.fill3, height, enabled, onClick) { icon?.let { Glyph(it, 17.dp, tint, modifier = Modifier.padding(end = 0.dp)) }; Label(text, 14, Medium, tint, Modifier.padding(start = if (icon == null) 0.dp else 8.dp)) }
@Composable private fun ButtonShape(modifier: Modifier, fill: Color, height: Dp, enabled: Boolean, onClick: () -> Unit, content: @Composable RowScope.() -> Unit) =
    Row(modifier.alpha(if (enabled) 1f else 0.45f).clip(CircleShape).background(fill).tap(enabled = enabled, onClick = onClick).heightIn(height).padding(horizontal = 16.dp, vertical = 6.dp), androidx.compose.foundation.layout.Arrangement.Center, Alignment.CenterVertically, content = content)
/** Просто слово, на которое можно нажать. */
@Composable fun TextButton(text: String, modifier: Modifier = Modifier, color: Color = Ink.text2, enabled: Boolean = true, onClick: () -> Unit) =
    Box(modifier.clip(CircleShape).tap(enabled = enabled, onClick = onClick).defaultMinSize(minHeight = 48.dp).padding(horizontal = 12.dp), Alignment.Center) { Label(text, 15, Medium, if (enabled) color else Ink.text4) }

/** Круглая со скруглением кнопка «играть» по макету: 64 × 64, угол 22. */
@Composable fun PlayButton(playing: Boolean, loading: Boolean = false, modifier: Modifier = Modifier, width: Dp = 64.dp, height: Dp = 64.dp, radius: Dp = 22.dp, icon: Dp = 28.dp, label: String? = null, onClick: () -> Unit) {
    val shape = RoundedCornerShape(radius)
    val say = label ?: rest.daly.wave.core.t(if (playing) "common.pause" else "common.play")
    Box(modifier.size(width, height).clip(shape).background(Ink.text1).tap(onClick = onClick).semantics { contentDescription = say }, Alignment.Center) {
        if (loading) CircularProgressIndicator(Modifier.size(icon), Ink.onLight, 2.5.dp) else Glyph(if (playing) Ph.PauseFill else Ph.PlayFill, icon, Ink.onLight)
    }
}

fun Modifier.silent() = clearAndSetSemantics {}
fun Modifier.header() = semantics { heading() }
fun inset(top: Dp = 0.dp, bottom: Dp = 0.dp, side: Dp = 0.dp) = PaddingValues(side, top, side, bottom)
