package rest.daly.wave.ui

import android.app.Activity
import android.view.accessibility.AccessibilityManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight.Companion.Bold
import androidx.compose.ui.text.font.FontWeight.Companion.Medium
import androidx.compose.ui.text.font.FontWeight.Companion.SemiBold
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.t

private const val K = "pages.party."

/** Вечеринка — сцена для телевизора и проектора: читается с дивана, поэтому кегль — от высоты экрана, а не от настроек шрифта. */
@Composable fun PartyScreen() {
    val view = LocalView.current
    val context = LocalContext.current
    DisposableEffect(view) {
        val bars = (view.context as? Activity)?.window?.let { WindowCompat.getInsetsController(it, view) }
        view.keepScreenOn = true
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { view.keepScreenOn = false; bars?.show(WindowInsetsCompat.Type.systemBars()) }
    }
    // Сцена открыта — вечеринка идёт
    LaunchedEffect(Unit) { app.party.load(); if (!app.party.active) app.party.update("active" to true) else app.jam.load() }
    var touched by remember { mutableIntStateOf(0) }
    var awake by remember { mutableStateOf(true) }
    var settings by remember { mutableStateOf(false) }
    // Кто слышит экран, а не видит, спрятанных кнопок не найдёт
    val spoken = remember { context.getSystemService(AccessibilityManager::class.java).isTouchExplorationEnabled }
    LaunchedEffect(touched, settings) { awake = true; if (!settings && !spoken) { delay(3500); awake = false } }

    CompositionLocalProvider(LocalLight provides false, LocalPad provides 18.dp) {
        BoxWithConstraints(Modifier.fillMaxSize().background(Color(0xFF05060A)).pointerInput(Unit) { awaitEachGesture { awaitFirstDown(false, PointerEventPass.Initial); touched++ } }) {
            val tall = maxHeight > maxWidth
            WaveView(if (tall) WaveLayout.StagePhone else WaveLayout.Stage, Modifier.fillMaxSize().alpha(0.75f))
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, 1f)) { Stage(maxHeight * if (tall) 0.006f else 0.01f, tall) }
            // Первое касание только будит: иначе перемоталась бы строка текста под пальцем
            if (!awake) Box(Modifier.fillMaxSize().pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } })
            AnimatedVisibility(awake, Modifier.fillMaxWidth(), fadeIn(), fadeOut()) { Controls(settings) { settings = !settings } }
            AnimatedVisibility(settings, Modifier.align(Alignment.TopEnd).windowInsetsPadding(WindowInsets.displayCutout).padding(top = 72.dp, end = 16.dp), fadeIn(), fadeOut()) { Settings() }
        }
    }
}

@Composable private fun BoxScope.Stage(u: Dp, tall: Boolean) {
    val track = app.player.track
    val side = if (tall) 24.dp else u * 7
    Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout).padding(horizontal = side).padding(top = if (tall) 72.dp else u * 9, bottom = u * 5), Arrangement.spacedBy(u * 3)) {
        Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) {
            if (track == null) Column(Modifier, Arrangement.spacedBy(u * 2), Alignment.CenterHorizontally) {
                Text(t(K + "silenceTitle"), u * 7.4f, Bold, align = TextAlign.Center); Text(t(K + "silenceHint"), u * 3.6f, color = Ink.text2, lines = 2, align = TextAlign.Center)
            } else {
                val words = remote<TrackLyrics>("/api/tracks/${track.id}/lyrics").value
                val sing = !tall && words != null && (words.kind == LyricsKind.Synced && words.lines.isNotEmpty() || words.kind == LyricsKind.Plain && !words.plain.isNullOrBlank())
                val by = app.jam.addedBy(track.id)
                val art = @Composable { size: Dp -> Cover(track.album?.image, Modifier.shadow(u * 3, RoundedCornerShape(u * 1.6f)), size, u * 1.6f) }
                val name = @Composable { title: Dp, artist: Dp, align: TextAlign ->
                    Column(Modifier, Arrangement.spacedBy(u * 1.4f), if (align == TextAlign.Center) Alignment.CenterHorizontally else Alignment.Start) {
                        Text(track.title, title, Bold, lines = 3, align = align); Text(track.artistLine, artist, Medium, Ink.text2, align = align)
                        if (by != null) Row(Modifier, Arrangement.spacedBy(u * 0.8f), Alignment.CenterVertically) { Glyph(Ph.UserPlus, u * 2.8f, accent()); Text(t(K + "addedBy", "name" to by), u * 2.4f, color = Ink.text2) }
                    }
                }
                if (tall) Column(Modifier, Arrangement.spacedBy(u * 4), Alignment.CenterHorizontally) { art(u * 46); name(u * 7.4f, u * 3.6f, TextAlign.Center) }
                else if (!sing) Row(Modifier, Arrangement.spacedBy(u * 5), Alignment.CenterVertically) { art(u * 46); Box(Modifier.widthIn(max = u * 90)) { name(u * 7.4f, u * 3.6f, TextAlign.Start) } }
                else Row(Modifier.fillMaxSize(), Arrangement.spacedBy(u * 7), Alignment.CenterVertically) {
                    Column(Modifier.width(u * 52), Arrangement.spacedBy(u * 3)) { art(u * 40); name(u * 5, u * 3, TextAlign.Start) }
                    Box(Modifier.weight(1f).fillMaxHeight()) { LyricsView(0.dp, (u.value * 5.4f).toInt().coerceAtLeast(20)) }
                }
            }
        }
        if (tall) { Next(u, Modifier.fillMaxWidth()); Join(u, true) }
        else Row(Modifier.fillMaxWidth().heightIn(u * 17), Arrangement.spacedBy(u * 4), Alignment.Bottom) { Next(u, Modifier.weight(1f)); Join(u, false) }
    }
}
@Composable private fun Text(text: CharSequence, size: Dp, weight: androidx.compose.ui.text.font.FontWeight = androidx.compose.ui.text.font.FontWeight.Normal, color: Color = Ink.text1, lines: Int = 1, align: TextAlign? = null) =
    Label(text, size.value.coerceAtLeast(12f), weight, color, lines = lines, align = align, height = androidx.compose.ui.unit.TextUnit(1.12f, androidx.compose.ui.unit.TextUnitType.Em))

@Composable private fun Next(u: Dp, modifier: Modifier) = Column(modifier, Arrangement.spacedBy(u * 1.2f)) {
    val next = (app.player.queue.manual.firstOrNull() ?: app.player.queue.upcoming.firstOrNull())?.track ?: return@Column
    Text(t(K + "next"), u * 2.1f, SemiBold, Ink.text3)
    Row(Modifier, Arrangement.spacedBy(u * 1.8f), Alignment.CenterVertically) {
        Cover(next.album?.image, size = (u * 7.5f).coerceAtLeast(36.dp), radius = u * 0.8f)
        Column { Text(next.title, u * 2.7f, SemiBold); Text(listOfNotNull(next.artistLine, app.jam.addedBy(next.id)?.let { t(K + "addedBy", "name" to it) }).joinToString(" · "), u * 2.1f, color = Ink.text2) }
    }
}
/** QR «Слушать вместе» и имена гостей: кто сейчас со своим телефоном — ярче. */
@Composable private fun Join(u: Dp, tall: Boolean) {
    val jam = app.jam.jam ?: return
    val far = Ink.text3
    val near = Ink.text1
    val guests = jam.guests.sortedByDescending { it.online }
    val names = buildAnnotatedString {
        guests.take(8).forEachIndexed { i, g -> if (i > 0) withStyle(SpanStyle(far)) { append(" · ") }; withStyle(SpanStyle(if (g.online) near else far)) { append(g.name) } }
        if (guests.size > 8) withStyle(SpanStyle(far)) { append(" +${guests.size - 8}") }
    }
    val text = @Composable { modifier: Modifier, align: TextAlign ->
        Column(modifier, Arrangement.spacedBy(u * 0.4f), if (align == TextAlign.End) Alignment.End else Alignment.Start) {
            Text(t(K + "addTrack"), u * 2.7f, Bold); Text(jam.url.substringAfter("://"), u * 1.8f, color = far, align = align)
            if (guests.isNotEmpty()) Text(names, u * 2.1f, SemiBold, lines = 2, align = align)
        }
    }
    val code = @Composable { QrCode(jam.url, (u * 17).coerceAtLeast(84.dp), t(K + "addTrack")) }
    Row(if (tall) Modifier.fillMaxWidth() else Modifier.widthIn(max = u * 84), Arrangement.spacedBy(u * 2), Alignment.CenterVertically) {
        if (tall) { code(); text(Modifier.weight(1f), TextAlign.Start) } else { text(Modifier.weight(1f, false), TextAlign.End); code() }
    }
}

@Composable private fun Controls(open: Boolean, toggle: () -> Unit) = Row(Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.displayCutout).padding(16.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
    val player = app.player
    Glass(Ph.ArrowLeft, t(K + "back")) { app.router.back() }
    Spacer(Modifier.weight(1f))
    if (player.now.device.mirrored) SoftButton(t(K + "playHere"), icon = Ph.SpeakerHigh) { player.playHere() }
    if (player.track != null) {
        Glass(if (player.isPlaying) Ph.PauseFill else Ph.PlayFill, t(if (player.isPlaying) "common.pause" else "common.play")) { player.toggle() }
        Glass(Ph.SkipForwardFill, t("player.next")) { player.next() }
    }
    Glass(Ph.SlidersHorizontal, t(K + "settings"), if (open) accent() else Ink.text1, toggle)
}
@Composable private fun Glass(icon: Ph, label: String, tint: Color = Ink.text1, onClick: () -> Unit) = IconButton(icon, label, 22.dp, 48.dp, tint, Modifier.clip(CircleShape).background(Color(0x66141619)), onClick = onClick)

@Composable private fun Settings() = Column(Modifier.width(320.dp).clip(RoundedCornerShape(18.dp)).background(Color(0xFF14161C)).padding(vertical = 8.dp)) {
    val scope = app.core.scope
    val s = app.party.settings
    Toggle(t(K + "energetic"), s.energetic) { scope.launch { app.party.update("energetic" to it) } }
    Toggle(t(K + "noRepeat"), s.noArtistRepeat) { scope.launch { app.party.update("noArtistRepeat" to it) } }
    Toggle(t(K + "dj"), s.dj, enabled = app.player.now.device.dj) { scope.launch { app.party.update("dj" to it) } }
    Line(t("pages.tv.title"), height = 56.dp, onClick = { app.router.go(Route.Tv()) }) { Glyph(Ph.Television, 22.dp, Ink.text2) }
    Line(t(K + "finish"), height = 56.dp, onClick = { scope.launch { if (app.party.update("active" to false)) app.router.back() } }) { Glyph(Ph.StopCircle, 22.dp, Ink.text2) }
}
