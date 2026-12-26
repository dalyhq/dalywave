package rest.daly.wave.ui

import androidx.compose.animation.*
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import kotlinx.coroutines.delay
import rest.daly.wave.api.ContextType
import rest.daly.wave.app.*
import rest.daly.wave.core.Format
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.fullTitle
import rest.daly.wave.core.t
import rest.daly.wave.system.Output

/** Строка мини-плеера: дорожка или то, что сейчас важнее неё. */
private fun miniLine(): String {
    val now = app.player.now
    return if (now.pending != null) t("player.acquiring") else if (now.soundLost) t("player.soundRetrying") else if (now.device.mirrored) t("connect.playingOn", "name" to now.device.name) else app.player.track?.artistLine.orEmpty()
}
/** Место в треке, которое само идёт вперёд, пока играет. */
@Composable fun position(everyMs: Long = 250): Int {
    val player = app.player
    var ms by remember { mutableIntStateOf(player.positionMs()) }
    LaunchedEffect(player.position) { ms = player.positionMs(); while (player.position.moving) { delay(everyMs); ms = player.positionMs() } }
    return ms
}

/** Мини-плеер по макету: 64 высотой, обложка 44, тонкая полоса хода по верхнему краю. */
@Composable fun MiniPlayer() {
    val x = app.player.track ?: return
    val now = app.player.now
    Box(Modifier.fillMaxWidth().height(64.dp)) {
        Row(Modifier.fillMaxSize().tap(t("player.expand")) { app.router.pane = PlayerPane.cover; app.router.player = true }.padding(start = 12.dp, end = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Cover(x.album?.image, size = 44.dp)
            Column(Modifier.weight(1f)) { Label(x.fullTitle, 15, Medium); Note(miniLine(), color = if (now.device.mirrored) accent() else Ink.text3) }
            Row {
                IconButton(if (now.playing) Ph.PauseFill else Ph.PlayFill, t(if (now.playing) "common.pause" else "common.play"), box = 44.dp) { app.player.toggle() }
                IconButton(Ph.SkipForwardFill, t("player.next"), box = 44.dp) { WaveEngine.skip(); app.player.next() }
            }
        }
        val part = position(500) / app.player.duration.coerceAtLeast(1).toFloat()
        val (back, front) = Ink.text1.copy(alpha = 0.18f) to Ink.text1
        Canvas(Modifier.fillMaxWidth().height(2.dp)) { drawRect(back); drawRect(front, size = size.copy(width = size.width * part)) }
    }
}

/** Панель плеера на широком экране. */
@Composable fun PlayerBar(modifier: Modifier = Modifier) {
    val x = app.player.track ?: return
    val now = app.player.now
    val liked = app.library.isLiked(x)
    BoxWithConstraints(modifier.padding(horizontal = 24.dp).widthIn(max = 960.dp)) {
        val roomy = maxWidth > 640.dp
        Row(Modifier.fillMaxWidth().shadow(18.dp, CircleShape).clip(CircleShape).background(Ink.sheetSolid).border(1.dp, Ink.line, CircleShape).height(64.dp).padding(start = 10.dp, end = 12.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
            Row(Modifier.weight(1f).clip(CircleShape).tap(t("player.expand")) { app.router.pane = PlayerPane.cover; app.router.player = true }, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Cover(x.album?.image, size = 44.dp, round = true); Column(Modifier.weight(1f)) { Label(x.fullTitle, 15, Medium); Note(miniLine()) }
            }
            IconButton(if (liked) Ph.HeartFill else Ph.Heart, t(if (liked) "player.liked" else "player.like"), 20.dp, 44.dp, if (liked) accent() else Ink.text2) { app.player.like() }
            IconButton(Ph.SkipBackFill, t("player.prev"), 20.dp, 44.dp) { app.player.previous() }
            IconButton(if (now.playing) Ph.PauseFill else Ph.PlayFill, t(if (now.playing) "common.pause" else "common.play"), 24.dp, 44.dp) { app.player.toggle() }
            IconButton(Ph.SkipForwardFill, t("player.next"), 20.dp, 44.dp) { app.player.next() }
            // На узком месте дороже название, чем полоска
            if (roomy) Box(Modifier.weight(1.4f)) { ThinScrubber(compact = true) }
            for ((pane, icon, label) in listOf(Triple(PlayerPane.lyrics, Ph.MicrophoneStage, "player.lyrics"), Triple(PlayerPane.queue, Ph.Queue, "player.queue"))) IconButton(icon, t(label), 20.dp, 44.dp, Ink.text2) { app.router.pane = pane; app.router.player = true }
            IconButton(Ph.Devices, t("player.devices"), 20.dp, 44.dp, if (now.device.mirrored) accent() else Ink.text2) { app.router.sheet = Sheet.Devices }
        }
    }
}

/** Планшет горизонтально: «Сейчас играет» колонкой справа от содержимого. */
@Composable fun SidePlayer() = DalyTheme(light = false) {
    val router = app.router
    Box(Modifier.width(340.dp).fillMaxHeight().clipToBounds().background(Ink.ink1)) {
        PlayerBackground(WaveLayout.StagePhone)
        Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding().padding(horizontal = 20.dp)) {
            Row(Modifier.height(56.dp), verticalAlignment = Alignment.CenterVertically) { Label(contextTitle(), 14, Medium, Ink.text2, Modifier.weight(1f)); IconButton(Ph.ArrowsOutSimple, t("player.expand"), 20.dp) { router.player = true }; More() }
            if (router.pane == PlayerPane.cover || router.pane == PlayerPane.about) { Art(Modifier.fillMaxWidth()); Title(Modifier.padding(top = 18.dp), 20) }
            else { Title(Modifier, 17); Box(Modifier.weight(1f)) { if (router.pane == PlayerPane.lyrics) LyricsView(20.dp, 22) else QueueView(0.dp) } }
            PlayerScrubber(Modifier.padding(top = 14.dp)); Controls(Modifier.padding(top = 8.dp), 64.dp)
            if (router.pane == PlayerPane.cover || router.pane == PlayerPane.about) Spacer(Modifier.weight(1f))
            Footer(Modifier.padding(vertical = 8.dp))
        }
    }
}

// Полный плеер: всегда тёмный — фоном служит обложка

@Composable fun FullPlayer() = DalyTheme(light = false) {
    val router = app.router
    LaunchedEffect(app.player.track?.id) { app.motion.load(listOfNotNull(app.player.track, app.player.queue.let { it.manual.firstOrNull() ?: it.upcoming.firstOrNull() }?.track)) }
    LaunchedEffect(app.player.track == null) { if (app.player.track == null) router.player = false }
    BoxWithConstraints(Modifier.fillMaxSize().background(Ink.ink1).pointerInput(Unit) {}) {
        val wide = maxWidth > 700.dp && maxWidth > maxHeight * 0.85f
        PlayerBackground(if (wide) WaveLayout.Stage else WaveLayout.StagePhone)
        if (wide) WidePlayer(maxWidth, maxHeight) else PhonePlayer(maxWidth, maxHeight)
    }
}

/** Размытая обложка и свет волны поверх. */
@Composable private fun PlayerBackground(layout: WaveLayout) = Box(Modifier.fillMaxSize()) {
    val track = app.player.track
    track?.album?.image?.let { image ->
        AnimatedContent(image.small, transitionSpec = { fadeIn(tween(800)) togetherWith fadeOut(tween(800)) }) { Backdrop(it, Modifier.fillMaxSize().scale(1.2f)) }
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f)))
    }
    val clip = app.motion.clip(track)
    // Клип фоном: обложка остаётся, «Кино» — без неё
    if (clip != null && (Prefs.clip == ClipStyle.backdrop || Prefs.clip == ClipStyle.cinema)) {
        LoopVideo(clip.url, app.player.isPlaying, Modifier.fillMaxSize()) { clip.at(app.player.positionMs()) }
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = if (Prefs.clip == ClipStyle.cinema) 0.1f else 0.45f)))
    }
    WaveView(layout, Modifier.fillMaxSize().alpha(0.55f), additive = true, active = app.router.sheet !is Sheet.Story)
    val ink = Ink.ink1
    Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to ink.copy(alpha = 0.25f), 0.3f to Color.Transparent, 0.66f to ink.copy(alpha = 0.55f), 1f to ink.copy(alpha = 0.9f))))
}

@Composable private fun PhonePlayer(w: Dp, h: Dp) {
    val pane = app.router.pane
    val big = pane == PlayerPane.cover || pane == PlayerPane.about
    val insets = WindowInsets.systemBars.asPaddingValues()
    // Низкому экрану достаётся обложка поменьше, чтобы кнопки остались на месте
    val room = h - insets.calculateTopPadding() - insets.calculateBottomPadding() - 52.dp - 14.dp - 400.dp
    val art = min(w - 48.dp, room.coerceAtLeast(120.dp))
    Column(Modifier.fillMaxSize().padding(insets), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().height(52.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(Ph.CaretDownBold, t("player.collapse"), 22.dp) { app.router.player = false }
            Box(Modifier.weight(1f), Alignment.Center) { source().let { r -> Label(contextTitle(), 15, Medium, modifier = (if (r != null) Modifier.tap(shape = CircleShape) { app.router.go(r) } else Modifier).padding(horizontal = 12.dp, vertical = 10.dp)) } }
            More()
        }
        if (big) {
            Art(Modifier.padding(top = 14.dp).size(art))
            Title(Modifier.padding(start = 24.dp, end = 15.dp, top = 24.dp), 26)
        } else {
            Row(Modifier.padding(start = 24.dp, end = 15.dp, top = 6.dp, bottom = 6.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                Cover(app.player.track?.album?.image, Modifier.tap(t("player.collapse"), shape = RoundedCornerShape(12.dp)) { app.router.pane = PlayerPane.cover }, 56.dp)
                Title(Modifier.weight(1f), 17)
            }
            Box(Modifier.weight(1f)) { if (pane == PlayerPane.lyrics) LyricsView() else QueueView() }
        }
        PlayerScrubber(Modifier.padding(start = 24.dp, end = 24.dp, top = 18.dp))
        Controls(Modifier.padding(start = 17.dp, end = 17.dp, top = 12.dp))
        if (big) Spacer(Modifier.weight(1f))
        Footer(Modifier.padding(start = 16.dp, end = 16.dp, top = 6.dp, bottom = 6.dp))
    }
}

@Composable private fun WidePlayer(w: Dp, h: Dp) {
    val low = h < 520.dp
    val art = min(min(400.dp, w * 0.33f), if (low) h * 0.42f else h - 350.dp)
    val panes = listOf(PlayerPane.lyrics to t("player.lyrics"), PlayerPane.queue to t("player.queue"), PlayerPane.about to t("player.about"))
    val pane = app.router.pane.takeIf { it != PlayerPane.cover } ?: PlayerPane.lyrics
    Row(Modifier.fillMaxSize().systemBarsPadding().padding(horizontal = w * 0.045f), Arrangement.spacedBy(w * 0.05f), Alignment.CenterVertically) {
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
            Column(Modifier.width(if (low) w * 0.4f else art), horizontalAlignment = Alignment.CenterHorizontally) {
                Art(Modifier.size(art)); Title(Modifier.padding(top = if (low) 8.dp else 24.dp), if (low) 18 else 26)
                PlayerScrubber(Modifier.padding(top = if (low) 6.dp else 18.dp)); Controls(Modifier.padding(top = if (low) 0.dp else 10.dp), if (low) 56.dp else 76.dp)
            }
        }
        Column(Modifier.weight(1f).fillMaxHeight(if (low) 1f else 0.82f)) {
            Row(verticalAlignment = Alignment.CenterVertically) { TextTabs(panes, pane, 6.dp, Modifier.weight(1f)) { app.router.pane = it }; DeviceButton(true); More(); IconButton(Ph.CaretDownBold, t("player.collapse"), 22.dp) { app.router.player = false } }
            Box(Modifier.weight(1f)) { when (pane) { PlayerPane.queue -> QueueView(0.dp); PlayerPane.about -> app.player.track?.let { Column(Modifier.verticalScroll(rememberScrollState())) { TrackAbout(it) } }; else -> LyricsView(0.dp, 29) } }
        }
    }
}

private fun contextTitle(): String { val now = app.player.now; return if (now.wave.active) t("wave.title") else mixTitle(now.context?.title.orEmpty()) }
private fun source(): Route? {
    val c = app.player.now.context
    val id = c?.id ?: return null
    return when (c.type) {
        ContextType.Album -> Route.Album(id); ContextType.Artist -> Route.Artist(id); ContextType.Playlist, ContextType.Mix -> Route.Playlist(id)
        ContextType.Search -> if (id.startsWith("chart:")) Route.Chart(id.drop(6)) else null
        ContextType.Library -> when (id) { "liked" -> Route.Liked; "history" -> Route.History; else -> null }
        else -> null
    }
}
@Composable private fun More() = (app.player.sleep.timer != null).let { sleeping -> IconButton(if (sleeping) Ph.MoonStars else Ph.DotsThreeVertical, t(if (sleeping) "sound.sleep" else "common.more"), 24.dp) { app.player.track?.let { app.router.sheet = Sheet.Menu(it, true) } } }

@Composable private fun Art(modifier: Modifier) {
    val player = app.player
    val clip = app.motion.clip(player.track)
    val size by animateFloatAsState(if (player.isPlaying) 1f else 0.94f, spring(0.7f, 300f))
    val shape = RoundedCornerShape(28.dp)
    if (clip != null && Prefs.clip == ClipStyle.cinema) return Spacer(modifier.aspectRatio(1f))
    Box(modifier.aspectRatio(1f).scale(size), Alignment.Center) {
        if (clip != null && Prefs.clip == ClipStyle.wide) return@Box LoopVideo(clip.url, player.isPlaying, Modifier.fillMaxWidth().aspectRatio(16 / 9f).clip(shape)) { clip.at(player.positionMs()) }
        AnimatedContent(player.track?.album?.image, Modifier.fillMaxSize().shadow(24.dp, shape, ambientColor = Color.Black, spotColor = Color.Black), transitionSpec = { fadeIn(tween(400)) togetherWith fadeOut(tween(400)) }) { Cover(it, radius = 28.dp) }
        if (clip != null && Prefs.clip == ClipStyle.square) LoopVideo(clip.url, player.isPlaying, Modifier.fillMaxSize().clip(shape)) { clip.at(player.positionMs()) }
        else app.motion.cover(player.track)?.let { LoopVideo(it, player.isPlaying, Modifier.fillMaxSize().clip(shape)) }
    }
}

@Composable private fun Title(modifier: Modifier, size: Int) {
    val x = app.player.track ?: return
    val now = app.player.now
    val liked = app.library.isLiked(x)
    val haptic = LocalHapticFeedback.current
    // Одна строка состояния по важности: ждём файл, пропал звук, играет не здесь
    val state = now.pending?.let { t(if (it.status == "acquiring") "player.acquiringLong" else "player.waitingDownloaderLong") } ?: if (now.soundLost) t("player.soundRetryingLong") else if (now.device.orphaned) t("connect.lostHint", "name" to now.device.name) else null
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).padding(end = 8.dp)) {
            Label(x.fullTitle, size, if (size > 17) Bold else SemiBold, lines = if (size > 20) 2 else 1, height = androidx.compose.ui.unit.TextUnit(1.15f, androidx.compose.ui.unit.TextUnitType.Em), modifier = if (size > 17) Modifier.header() else Modifier)
            if (state != null) Label(state, 14, color = accent(), lines = 2)
            else Label(x.artistLine, if (size > 20) 17 else 14, color = Ink.text2, modifier = Modifier.clip(RoundedCornerShape(6.dp)).tap(t("track.goArtist")) { goArtist(x) })
            if (size > 20 && state == null && now.wave.active) why(now.current?.reason)?.let { Note(it, Modifier.padding(top = 3.dp)) }
        }
        if (now.wave.active) IconButton(Ph.ThumbsDown, t("player.dislike"), 26.dp, 44.dp) { app.player.dislike() }
        IconButton(if (liked) Ph.HeartFill else Ph.Heart, t(if (liked) "player.liked" else "player.like"), 26.dp, 44.dp, if (liked) accent() else Ink.text1) { if (!liked) { haptic.performHapticFeedback(HapticFeedbackType.Confirm); WaveEngine.like() }; app.player.like() }
    }
}

@Composable private fun Controls(modifier: Modifier, height: Dp = 76.dp) {
    val now = app.player.now
    val haptic = LocalHapticFeedback.current
    val box = min(60.dp, height)
    Row(modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        IconButton(if (now.shuffle == "smart") Ph.MagicWand else Ph.Shuffle, t(if (now.shuffle == "smart") "player.shuffleSmart" else if (now.shuffle == "on") "player.shuffleOff" else "player.shuffleOn"), 22.dp, 46.dp, if (now.shuffle == "off") Ink.text3 else accent(), enabled = !now.wave.active) { app.player.shuffle() }
        IconButton(Ph.SkipBackFill, t("player.prev"), 34.dp, box) { app.player.previous() }
        PlayButton(now.playing, now.playing && (now.buffering || now.pending != null), width = height * 1.21f, height = height, radius = height * 0.37f, icon = height * 0.42f) { haptic.performHapticFeedback(HapticFeedbackType.ContextClick); app.player.toggle() }
        IconButton(Ph.SkipForwardFill, t("player.next"), 34.dp, box) { WaveEngine.skip(); app.player.next() }
        IconButton(if (now.repeat == "one") Ph.RepeatOnce else Ph.Repeat, t(when (now.repeat) { "off" -> "player.repeatAll"; "all" -> "player.repeatOne"; else -> "player.repeatOff" }), 22.dp, 46.dp, if (now.repeat == "off") Ink.text3 else accent()) { app.player.loop() }
    }
}

@Composable private fun Footer(modifier: Modifier) = Row(modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
    @Composable fun side(p: PlayerPane, icon: Ph, label: String) {
        val on = app.router.pane == p
        IconButton(icon, t(label), 24.dp, tint = if (on) Ink.text1 else Ink.text2, modifier = Modifier.clip(CircleShape).background(if (on) Ink.fill3 else Color.Transparent).semantics { selected = on }) { app.router.pane = if (on) PlayerPane.cover else p }
    }
    side(PlayerPane.lyrics, Ph.MicrophoneStage, "player.lyrics"); DeviceButton(); side(PlayerPane.queue, Ph.Queue, "player.queue")
}

/** Где играет: имя устройства или вывода. */
@Composable fun DeviceButton(compact: Boolean = false) {
    val d = app.player.now.device
    val name = if (d.mirrored) d.name else Output.name
    val tint = if (d.mirrored) accent() else Ink.text2
    Row(Modifier.clip(CircleShape).tap { app.router.sheet = Sheet.Devices }.semantics { contentDescription = t("player.devices"); name?.let { stateDescription = it } }.heightIn(48.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Glyph(if (d.mirrored) deviceIcon(d.kind) else if (Output.name != null) Ph.Headphones else Ph.Devices, 20.dp, tint)
        if (!compact && name != null) Label(name, 14, Medium, tint, Modifier.widthIn(max = 180.dp).silent())
    }
}

// Перемотка

/** Ведут пальцем: доля места, пока держат. */
private fun Modifier.scrub(set: (Float?) -> Unit, done: (Float) -> Unit) = pointerInput(Unit) {
    awaitEachGesture {
        val down = awaitFirstDown()
        var part = (down.position.x / size.width).coerceIn(0f, 1f)
        down.consume(); set(part)
        val ok = horizontalDrag(down.id) { part = (it.position.x / size.width).coerceIn(0f, 1f); it.consume(); set(part) }
        if (ok) done(part)
        set(null)
    }
}
@Composable private fun Modifier.seekable(ms: Int, total: Int): Modifier {
    val say = t("components.music.Scrubber.valueText", "pos" to Format.clock(ms), "dur" to Format.clock(total))
    return semantics(true) { contentDescription = t("player.seek"); stateDescription = say; progressBarRangeInfo = ProgressBarRangeInfo(ms.toFloat(), 0f..total.toFloat()); setProgress { app.player.seek(it.toInt()); true } }
}
@Composable fun PlayerScrubber(modifier: Modifier = Modifier) = Column(modifier) { if (Prefs.scrubber == ScrubberKind.line) ThinScrubber() else WaveScrubber() }

/** Форма волны; ромб — где начнётся переход. */
@Composable private fun WaveScrubber() {
    val player = app.player
    val haptic = LocalHapticFeedback.current
    var drag by remember { mutableStateOf<Float?>(null) }
    val total = player.duration.coerceAtLeast(1)
    val ms = position(100).let { p -> drag?.let { (it * total).toInt() } ?: p }
    val now = player.now
    val hook = if (now.hasNext && now.pending == null && now.transition != "gapless" && now.repeat != "one" && total > 30_000) 1 - (if (now.transition == "smooth") 6400 else 4400) / total.toFloat() else null
    val (front, accent) = Ink.text1 to accent()
    val lift by animateFloatAsState(if (drag == null) 1f else 1.12f)
    var n by remember { mutableIntStateOf(88) }
    val bars = remember(player.peaks, player.track?.id, n) { Peaks.bars(player.peaks, player.track?.id.orEmpty(), n) }
    Canvas(Modifier.fillMaxWidth().height(38.dp).seekable(ms, total).graphicsLayer { scaleY = lift }.scrub({ if (drag == null) haptic.performHapticFeedback(HapticFeedbackType.SegmentTick); drag = it }) { player.seek((it * total).toInt()) }) {
        n = (size.width / 4.dp.toPx()).toInt().coerceAtLeast(1)
        val step = size.width / bars.size
        val played = size.width * ms / total
        val w = 2.4.dp.toPx()
        bars.forEachIndexed { i, v ->
            val h = (v * size.height).coerceAtLeast(4.dp.toPx())
            val x = (i + 0.5f) * step
            drawRoundRect(if (x <= played) front else Color.White.copy(alpha = 0.24f), Offset(x - w / 2, (size.height - h) / 2), Size(w, h), CornerRadius(w / 2))
        }
        hook?.let { k -> val c = Offset(size.width * k, -2.5.dp.toPx()); val r = 3.5.dp.toPx(); withTransform({ rotate(45f, c) }) { drawRoundRect(accent, c - Offset(r, r), Size(r * 2, r * 2), CornerRadius(1.5.dp.toPx())) } }
    }
    Times(ms, total)
}
@Composable private fun Times(ms: Int, total: Int) = Row(Modifier.fillMaxWidth().padding(top = 6.dp).silent(), Arrangement.SpaceBetween) { Note(Format.clock(ms)); Note("−" + Format.clock((total - ms).coerceAtLeast(0))) }

@Composable fun ThinScrubber(compact: Boolean = false) {
    val player = app.player
    var drag by remember { mutableStateOf<Float?>(null) }
    val total = player.duration.coerceAtLeast(1)
    val ms = position().let { p -> drag?.let { (it * total).toInt() } ?: p }
    val front = Ink.text1
    val line = @Composable { m: Modifier ->
        val thick by animateFloatAsState(if (compact) 4f else if (drag == null) 6f else 10f)
        Canvas(m.height(38.dp).seekable(ms, total).scrub({ drag = it }) { player.seek((it * total).toInt()) }) {
            val h = thick.dp.toPx(); val top = Offset(0f, (size.height - h) / 2)
            drawRoundRect(front.copy(alpha = 0.24f), top, Size(size.width, h), CornerRadius(h / 2))
            drawRoundRect(front, top, Size((size.width * ms / total).coerceAtLeast(h), h), CornerRadius(h / 2))
        }
    }
    if (compact) Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) { Note(Format.clock(ms), Modifier.silent()); line(Modifier.weight(1f)); Note(Format.clock(total), Modifier.silent()) }
    else { line(Modifier.fillMaxWidth()); Times(ms, total) }
}

/** Форма волны трека: настоящая с сервера, а пока её нет — похожая на песню и всегда одна и та же для этого трека. */
object Peaks {
    fun bars(peaks: List<Double>, seed: String, n: Int): FloatArray {
        if (peaks.isEmpty()) return synthetic(seed, n)
        return FloatArray(n) { i -> val a = i * peaks.size / n; peaks.subList(a.coerceAtMost(peaks.size - 1), ((i + 1) * peaks.size / n).coerceIn(a + 1, peaks.size.coerceAtLeast(a + 1)).coerceAtMost(peaks.size)).maxOrNull()?.toFloat()?.coerceIn(0.08f, 1f) ?: 0.08f }
    }
    private val sections = listOf(0f to 0.3f, 0.08f to 0.56f, 0.24f to 0.88f, 0.37f to 0.6f, 0.5f to 0.92f, 0.64f to 0.46f, 0.74f to 0.96f, 0.9f to 0.34f, 0.97f to 0.16f)
    private fun synthetic(seed: String, n: Int): FloatArray {
        val random = kotlin.random.Random(seed.hashCode())
        val raw = FloatArray(n) { i -> (sections.last { i / (n - 1f).coerceAtLeast(1f) >= it.first }.second * (0.7f + 0.3f * random.nextFloat()) + (random.nextFloat() - 0.5f) * 0.1f).coerceIn(0.08f, 1f) }
        return FloatArray(n) { (raw[it] * 2 + raw[(it - 1).coerceAtLeast(0)] + raw[(it + 1).coerceAtMost(n - 1)]) / 4 }
    }
}
