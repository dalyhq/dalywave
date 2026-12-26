package rest.daly.wave.ui

import android.graphics.Bitmap
import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.time.format.TextStyle as Names
import kotlin.math.abs
import kotlin.math.roundToInt

// «Итоги года»: истории во весь экран — волна, обложки, музыка года и картинка для друзей.

private class Slide(val kind: String, val ms: Int, val image: ImageSet? = null)
private fun w(key: String, vararg args: Pair<String, Any?>) = t("lib.rewind.$key", *args)
private fun slidesOf(r: Rewind): List<Slide> {
    if (r.plays == 0) return listOf(Slide("empty", 8000))
    val al = r.topAlbums.map { it.album.image }
    val top = r.topTracks.firstOrNull()?.track?.album?.image
    fun a(i: Int) = al.getOrNull(i) ?: al.firstOrNull() ?: top
    return listOfNotNull(
        Slide("intro", 6000, a(0)), Slide("minutes", 8000, a(1)), Slide("days", 8000, r.topDay?.track?.album?.image ?: a(2)),
        r.firstTrack?.let { Slide("first", 7000, it.track.album?.image) }, Slide("tracks", 9000, top).takeIf { r.topTracks.isNotEmpty() },
        r.trackOfYear?.let { Slide("toy", 8000, it.track.album?.image) }, r.topArtists.firstOrNull()?.let { Slide("artists", 9000, it.artist.image) }, Slide("albums", 8000, a(0)).takeIf { al.isNotEmpty() },
        Slide("sound", 8000, a(3)), Slide("discoveries", 8000, r.discoveries.firstOrNull()?.artist?.image ?: a(4)), Slide("personality", 8000, r.topArtists.getOrNull(1)?.artist?.image ?: a(1)),
        Slide("summary", 12_000, r.topArtists.firstOrNull()?.artist?.image ?: a(0)), Slide("wave", 8000, a(2)), Slide("more", 12_000, a(4)),
    )
}

@Composable fun RewindScreen(year: Int?) = CompositionLocalProvider(LocalLight provides false, LocalPad provides 24.dp) {
    val context = LocalContext.current
    var data by remember { mutableStateOf<Rewind?>(null) }
    var list by remember { mutableStateOf(emptyList<Slide>()) }
    var cues by remember { mutableStateOf(emptyMap<String, RewindCue>()) }
    var more by remember { mutableStateOf<RewindMore?>(null) }
    var failed by remember { mutableStateOf(false) }
    var index by remember { mutableIntStateOf(0) }
    var elapsed by remember { mutableFloatStateOf(0f) }
    var held by remember { mutableStateOf(false) }
    var quiet by remember { mutableStateOf(false) }
    var pull by remember { mutableFloatStateOf(0f) }
    var drawing by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    fun gain(v: Double) = app.core.send("player.previewControl", obj("gain" to if (quiet) 0.0 else v))
    fun close() = app.router.back()
    fun step(d: Int) { if (index + d in list.indices) { index += d; elapsed = 0f } else if (d > 0) close() }
    suspend fun load() {
        failed = false
        try {
            val y = app.core.get<RewindYears>("/api/rewind")
            if (!y.open) return close()
            val n = year ?: y.current
            data = app.core.get<Rewind>("/api/rewind/$n").also { list = slidesOf(it) }
            app.core.send("api", obj("method" to "POST", "path" to "/api/rewind/$n/seen"))
            runCatching { app.core.get<RewindSoundtrack>("/api/rewind/$n/soundtrack") }.onSuccess { s -> cues = s.cues.associateBy { it.slide } }
        } catch (_: CoreError) { failed = data == null }
    }
    LaunchedEffect(Unit) { slides = { if (it in list.indices) { index = it; elapsed = 0f } }; load() }
    DisposableEffect(Unit) { onDispose { app.player.stopPreview() } }
    LaunchedEffect(index, cues) { cues[list.getOrNull(index)?.kind]?.let { if (app.player.preview(it.track, it.startMs)) gain(1.0) } }
    // Ход слайда: полоска и следующий
    LaunchedEffect(index, list) {
        val s = list.getOrNull(index) ?: return@LaunchedEffect
        if (s.kind == "more" && more == null) launch { more = runCatching { app.core.get<RewindMore>("/api/rewind/${data!!.year}/more") }.getOrNull() }
        var last = withFrameMillis { it }
        while (elapsed < s.ms) withFrameMillis { now -> if (!held && !drawing) elapsed += now - last; last = now }
        if (index < list.lastIndex) step(1)
    }
    fun save(known: String?, path: String, body: JsonElement, done: String, set: (String) -> Unit) {
        if (known != null) { close(); app.router.go(Route.Playlist(known)); return }
        launch("pages.rewind.playlistFailed") { set(app.core.api<PlaylistSummary>("POST", path, body).id); app.show(done, "year" to data?.year); app.library.load() }
    }
    fun act(a: String) {
        val r = data ?: return
        when (a) {
            "share" -> drawing = true
            "playlist" -> save(r.playlistId, "/api/rewind/${r.year}/playlist", JsonNull, "pages.rewind.playlistSaved") { data = data?.copy(playlistId = it) }
            "saveMore" -> save(more?.playlistId, "/api/rewind/${r.year}/more", obj("trackIds" to more?.items.orEmpty().map { it.id }), "pages.rewind.moreSaved") { more = more?.copy(playlistId = it) }
            "wave" -> { app.player.stopPreview(false); r.topTracks.firstOrNull()?.track?.let { app.player.startWave(seed = obj("type" to "track", "id" to it.id), title = t("pages.rewind.waveTitle", "year" to r.year)) }; close() }
            "playMore" -> more?.items?.takeIf { it.isNotEmpty() }?.let { app.player.stopPreview(false); app.player.play(it, PlayFrom(ContextType.Mix, title = t("pages.rewind.moreTitle", "year" to r.year))); close() }
        }
    }
    Box(
        Modifier.fillMaxSize().background(Color.Black).graphicsLayer { translationY = pull; val k = 1 - pull / 6000; scaleX = k; scaleY = k }
            // Правая сторона — дальше, левая треть — назад, держать — пауза, вниз — закрыть
            .pointerInput(list) {
                awaitEachGesture {
                    val d = awaitFirstDown()
                    val at = System.currentTimeMillis()
                    held = true; gain(0.35)
                    var p = d.position; var mine = true
                    while (true) {
                        val c = awaitPointerEvent().changes.first()
                        if (c.isConsumed) { mine = false; break }
                        p = c.position; pull = maxOf(0f, p.y - d.position.y)
                        if (!c.pressed) break
                    }
                    held = false; gain(1.0)
                    val slop = 12.dp.toPx(); val dy = p.y - d.position.y
                    if (mine && dy > 110.dp.toPx()) close() else if (mine && abs(p.x - d.position.x) < slop && dy < slop && System.currentTimeMillis() - at < 250) step(if (p.x < size.width * 0.32f) -1 else 1)
                    pull = 0f
                }
            }.semantics { customActions = listOf(CustomAccessibilityAction(t("pages.rewind.next")) { step(1); true }, CustomAccessibilityAction(t("pages.rewind.prev")) { step(-1); true }) },
    ) {
        val r = data
        if (r == null || list.isEmpty()) {
            Box(Modifier.fillMaxSize(), Alignment.Center) { if (failed) EmptyState(Ph.WifiSlash, t("pages.rewind.failed")) { SoftButton(t("pages.rewind.retry")) { scope.launch { load() } } } else Spinner() }
            IconButton(Ph.X, t("pages.rewind.close"), 22.dp, modifier = Modifier.align(Alignment.TopEnd).statusBarsPadding().padding(end = 12.dp), onClick = ::close)
            return@Box
        }
        AnimatedContent(index, transitionSpec = { fadeIn(tween(450)) togetherWith fadeOut(tween(450)) }) { i ->
            Box(Modifier.fillMaxSize()) { list[i].image?.let { Backdrop(it.small, Modifier.fillMaxSize()) }; Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.42f))) }
        }
        WaveView(WaveLayout.StagePhone, Modifier.fillMaxSize().alpha(if (list[index].kind == "summary") 0.25f else 0.7f), additive = true)
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.35f), Color.Transparent, Color.Black.copy(alpha = 0.55f)))))
        Column(Modifier.fillMaxSize().systemBarsPadding().padding(horizontal = 24.dp).padding(top = 8.dp, bottom = 20.dp)) {
            val where = t("pages.rewind.progress", "n" to index + 1, "of" to list.size)
            Row(Modifier.fillMaxWidth().semantics(true) { contentDescription = where; liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(4.dp)) { list.forEachIndexed { i, s -> Progress(if (i < index) 1f else if (i == index) (elapsed / s.ms).coerceAtMost(1f) else 0f, Modifier.weight(1f), Color.White, 3.dp) } }
            Row(Modifier.fillMaxWidth().padding(top = 4.dp).offset(12.dp), Arrangement.End) {
                if (cues.isNotEmpty()) IconButton(if (quiet) Ph.SpeakerSlash else Ph.SpeakerHigh, t(if (quiet) "pages.rewind.soundOn" else "pages.rewind.soundOff"), 21.dp) { quiet = !quiet; gain(1.0) }
                IconButton(Ph.X, t("pages.rewind.close"), 21.dp, onClick = ::close)
            }
            AnimatedContent(index, Modifier.weight(1f), transitionSpec = { fadeIn(tween(350, 100)) + slideInVertically(tween(400)) { it / 28 } togetherWith fadeOut(tween(180)) }) { i ->
                BoxWithConstraints {
                    val scroll = rememberScrollState()
                    val room = maxHeight
                    Column(Modifier.widthIn(max = 560.dp).verticalScroll(scroll, scroll.maxValue > 0).fillMaxWidth().heightIn(min = room), Arrangement.SpaceBetween) { SlideBody(list[i].kind, r, more, ::act) }
                }
            }
        }
        if (drawing) Picture(r) { b ->
            drawing = false
            if (b == null) app.show("pages.rewind.shareFailed", error = true)
            else scope.launch { val f = shareFile(context, "DalyWave ${r.year}.png"); withContext(Dispatchers.IO) { f.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) } }; share(context, f) }
        }
    }
}

/** Слайд: верх и низ, между ними — воздух. */
@Composable private fun SlideBody(kind: String, r: Rewind, more: RewindMore?, act: (String) -> Unit) {
    val gap = Arrangement.spacedBy(14.dp)
    val p = r.personality
    @Composable fun Top(content: @Composable ColumnScope.() -> Unit) = Column(verticalArrangement = gap, content = content)
    @Composable fun Low(content: @Composable ColumnScope.() -> Unit) = Column(Modifier.padding(top = 20.dp), gap, content = content)
    when (kind) {
        "intro" -> {
            val name = app.user?.name.orEmpty().substringBefore(' ')
            Top {}; Low { Kicker(w(if (r.complete) "rewind" else "soFar")); Big("${r.year}", 112); Sub(if (!r.complete) w("introSoFar") else if (name.isEmpty()) w("introAnon") else w("intro", "name" to name)) }
        }
        "minutes" -> {
            val d = r.minutes / 1440; val h = r.minutes % 1440 / 60
            val time = if (d >= 1) (if (h > 0) w("and", "a" to count("days", d), "b" to count("hours", h)) else count("days", d)) else count("hours", maxOf(1, (r.minutes / 60.0).roundToInt()))
            Top { Kicker(w("minutesKicker")); Big(Words.number(r.minutes)); Sub(w("nonstop", "time" to time)) }; Low { Months(r) }
        }
        "days" -> {
            Top { Kicker(w("rhythm")); Big(Words.number(r.days)); Sub("${word("daysWithMusic", r.days)} ${w("ofDays", "n" to Words.number(r.daysInRange))}") }
            Low {
                r.streak?.let { Fact(Words.number(it.days), w("wave.streak")) }
                r.topDay?.let { d -> Fact(day(d.date), w("wave.topDay"), w("topDayStats", "min" to Words.number(d.minutes), "plays" to Format.count(d.plays, "track"))); d.track?.let { TrackLine(it, count("times", d.trackPlays)) } }
            }
        }
        "first" -> { Top { Kicker(w("firstKicker", "year" to r.year)) }; Low { r.firstTrack?.let { f -> Poster(f.track, w("firstAt", "day" to day(f.at), "time" to Format.date(f.at)?.format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(Words.locale)))) } } }
        "tracks" -> { Top { Kicker(w("topTracks")) }; Low { r.topTracks.take(5).forEachIndexed { i, x -> Entry(i + 1, x.track.album?.image, x.track.title, x.track.artistLine, count("times", x.plays)) } } }
        "toy" -> { Top { Kicker(w("toyKicker")) }; Low { r.trackOfYear?.let { x -> Poster(x.track); FlowRow(horizontalArrangement = Arrangement.spacedBy(28.dp)) { Stat(Words.number(x.plays), w("timesAYear")); Stat(short(x.firstPlayed), w("firstTime")); Stat(w("monthIn.${x.peakMonth}"), w("mostOften")) } } } }
        "artists" -> {
            Top { Kicker(w("topArtist")) }
            Low {
                r.topArtists.firstOrNull()?.let { a -> Cover(a.artist.image, size = 190.dp, round = true); Title(a.artist.name); Sub("${count("minutes", a.minutes)} · ${count("plays", a.plays)}") }
                r.topArtists.drop(1).take(4).forEachIndexed { i, a -> Row { White("${i + 2}", 17, soft = 0.6f, modifier = Modifier.width(24.dp)); White(a.artist.name, 17, Medium, modifier = Modifier.weight(1f)); White("${Words.number(a.minutes)} ${w("minShort")}", 17, soft = 0.7f) } }
            }
        }
        "albums" -> {
            Top { Kicker(w("topAlbums")) }
            Low {
                r.topAlbums.firstOrNull()?.let { a -> Cover(a.album.image, size = 230.dp, radius = 18.dp); Title(a.album.title); Sub("${a.album.artist.name} · ${count("times", a.plays)}") }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { r.topAlbums.drop(1).take(4).forEach { Cover(it.album.image, size = 64.dp, radius = 10.dp) } }
            }
        }
        "sound" -> if (r.genres.isEmpty()) { Top { Kicker(w("soundKicker")) }; Low { Title(w("soundEmpty")); Sub(w("soundEmptyText")) } } else {
            Top { Kicker(w("soundKicker")); Title(named(r.genres[0])) }
            Low {
                r.genres.take(5).forEach { g -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { Row { White(named(g), 17, Medium, modifier = Modifier.weight(1f)); White(percent(g.share), 17, soft = 0.75f) }; Progress((g.share / r.genres[0].share.coerceAtLeast(0.001)).toFloat(), color = Color.White, height = 5.dp) } }
                if (r.moods.isNotEmpty()) { Kicker(w("moodLabel")); White(r.moods.sortedByDescending { it.score }.take(3).joinToString(" · ") { w("mood.${it.id}") }, 19, Medium, lines = 2) }
            }
        }
        "discoveries" -> if (r.newArtists == 0) { Top { Kicker(w("discKicker")) }; Low { Title(w("discEmpty")); Sub(w("discEmptyText")) } } else {
            Top { Kicker(w("discKicker")); Big(Words.number(r.newArtists)); Sub(word("newArtists", r.newArtists)) }
            Low { if (r.discoveries.isEmpty()) Sub(w("discNoFav")); r.discoveries.take(4).forEach { d -> Entry(null, d.artist.image, d.artist.name, w("discSince", "day" to short(d.firstHeard)), count("times", d.plays), true) } }
        }
        "personality" -> {
            val share = when (p.id) { "night_owl" -> p.nightShare; "early_bird" -> p.morningShare; "explorer" -> p.noveltyShare; "loyal" -> p.repeatShare; "wave_rider" -> p.waveShare; else -> 0.0 }
            Top { Kicker(w("personaKicker")); Title(w("persona.${p.id}.title")); Sub("${w("persona.${p.id}.text", "share" to percent(share))}. ${w("peakHour", "time" to "%02d:00".format(p.peakHour))}") }
            Low {
                val peak = p.hours.maxOrNull()?.coerceAtLeast(0.0001) ?: 1.0
                Row(Modifier.fillMaxWidth().height(140.dp).silent(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) { p.hours.forEachIndexed { i, v -> Box(Modifier.weight(1f).height((130 * v / peak).coerceAtLeast(4.0).dp).clip(CircleShape).background(Color.White.copy(alpha = if (i == p.peakHour) 1f else 0.5f))) } }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(20.dp)) { Stat(percent(p.nightShare), w("trait.night")); Stat(percent(p.noveltyShare), w("trait.novelty")); Stat(percent(p.repeatShare), w("trait.repeat")); Stat(percent(p.waveShare), w("trait.wave")) }
            }
        }
        "summary" -> { Summary(r); FlowRow(Modifier.padding(top = 20.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(10.dp)) { Act(w("share"), Ph.ShareNetwork, true) { act("share") }; Act(w(if (r.playlistId == null) "savePlaylist" else "openPlaylist"), if (r.playlistId == null) Ph.Plus else Ph.Playlist) { act("playlist") } } }
        "wave" -> { Top { Kicker(w("nextKicker")) }; Low { Title(w("waveTitle", "year" to r.year)); Sub(w("waveText", "year" to r.year)); Act(w("waveStart"), Ph.PlayFill, true) { act("wave") } } }
        "more" -> {
            Top { Kicker(w("moreKicker")); Title(w("moreTitle")) }
            Low {
                if (more?.items.isNullOrEmpty()) Sub(w(if (more == null) "moreLoading" else "moreEmpty")) else {
                    more.items.take(5).forEach { TrackLine(it, "") }
                    FlowRow(Modifier.padding(top = 6.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(10.dp)) { Act(w("morePlay"), Ph.PlayFill, true) { act("playMore") }; Act(w(if (more.playlistId == null) "savePlaylist" else "openPlaylist"), if (more.playlistId == null) Ph.Plus else Ph.Playlist) { act("saveMore") } }
                }
            }
        }
        else -> { Top { Kicker(w("rewind")) }; Low { Title(w("emptyTitle")); Sub(w("emptyText", "year" to r.year)) } }
    }
}

// Куски слайдов
@Composable private fun White(s: String, size: Int, weight: androidx.compose.ui.text.font.FontWeight = androidx.compose.ui.text.font.FontWeight.Normal, soft: Float = 1f, lines: Int = 1, modifier: Modifier = Modifier) = Label(s, size, weight, Color.White.copy(alpha = soft), modifier, lines)
@Composable private fun Kicker(s: String) = White(s, 16, Medium, 0.75f, 2)
@Composable private fun Sub(s: String) = White(s, 19, soft = 0.85f, lines = 6)
/** Крупное не режется, а становится чуть мельче. */
@Composable private fun Fit(s: String, size: Int, lines: Int) = BasicText(s, Modifier.fillMaxWidth(), TextStyle(Color.White, fontWeight = Bold, fontFamily = Onest, letterSpacing = (-0.035).em, lineHeight = 1.08.em, lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.Both)), maxLines = lines, autoSize = TextAutoSize.StepBased(22.sp, size.sp, 2.sp))
@Composable private fun Big(s: String, size: Int = 92) = Fit(s, size, 1)
@Composable private fun Title(s: String) = Fit(s, 38, 3)
@Composable private fun Fact(v: String, label: String, more: String? = null) = Column(verticalArrangement = Arrangement.spacedBy(2.dp)) { White(v, 28, Bold); White(label, 15, soft = 0.75f); more?.let { White(it, 15, soft = 0.75f) } }
@Composable private fun Stat(v: String, label: String) = Column(verticalArrangement = Arrangement.spacedBy(2.dp)) { White(v, 21, SemiBold); White(label, 13, soft = 0.7f) }
@Composable private fun Entry(n: Int?, image: ImageSet?, a: String, b: String, end: String, round: Boolean = false) = Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
    n?.let { White("$it", 20, Bold, modifier = Modifier.width(24.dp)) }
    Cover(image, size = if (n == 1) 76.dp else 54.dp, radius = 9.dp, round = round)
    Column(Modifier.weight(1f)) { White(a, if (n == 1) 21 else 17, SemiBold); White(b, 14, soft = 0.75f) }; White(end, 14, soft = 0.75f)
}
@Composable private fun TrackLine(x: Track, end: String) = Entry(null, x.album?.image, x.title, x.artistLine, end)
@Composable private fun ColumnScope.Poster(x: Track, meta: String? = null) { Cover(x.album?.image, size = 260.dp, radius = 20.dp); Title(x.title); Sub(x.artistLine); meta?.let { White(it, 16, soft = 0.75f) } }
@Composable private fun Act(s: String, icon: Ph, solid: Boolean = false, run: () -> Unit) = if (solid) SolidButton(s, icon = icon, wide = false, onClick = run) else SoftButton(s, icon = icon, height = 52.dp, onClick = run)
@Composable private fun Months(r: Rewind) {
    val peak = r.months.maxOfOrNull { it.minutes }?.coerceAtLeast(1) ?: 1
    val said = w("monthsLabel")
    Row(Modifier.fillMaxWidth().semantics(true) { contentDescription = said }, Arrangement.spacedBy(7.dp), Alignment.Bottom) {
        r.months.forEach { m -> Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) { Box(Modifier.fillMaxWidth().height((170f * m.minutes / peak).coerceAtLeast(6f).dp).clip(CircleShape).background(Color.White.copy(alpha = if (m.minutes == peak) 1f else 0.45f))); White(java.time.Month.of(m.month.coerceIn(1, 12)).getDisplayName(Names.NARROW_STANDALONE, Words.locale), 12, soft = 0.7f) } }
    }
}
private fun percent(v: Double) = "${(v * 100).roundToInt()}%"
private fun word(k: String, n: Int) = t("lib.rewind.word.$k", n)
private fun count(k: String, n: Int) = "${Words.number(n)}\u00a0${word(k, n)}"
private fun day(iso: String) = Format.date(iso)?.format(DateTimeFormatter.ofPattern("d MMMM", Words.locale)).orEmpty()
private fun short(iso: String) = Format.date(iso)?.format(DateTimeFormatter.ofPattern("d MMM", Words.locale)).orEmpty()
private fun named(g: RewindGenre) = genre(g.id).takeIf { it != g.id } ?: g.name

/** Главное за год — и слайд, и картинка для друзей: ей нужны уже загруженные обложки. */
@Composable private fun Summary(r: Rewind, covers: List<Bitmap>? = null) = Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
    @Composable fun Top5(title: String, items: List<String>, modifier: Modifier) = Column(modifier, Arrangement.spacedBy(7.dp)) { White(title, 14, soft = 0.7f); items.take(5).forEachIndexed { i, x -> White("${i + 1}  $x", 16, SemiBold) } }
    @Composable fun Two(title: String, v: String, modifier: Modifier) = Column(modifier, Arrangement.spacedBy(2.dp)) { White(title, 14, soft = 0.7f); White(v, 24, Bold) }
    Kicker(if (r.complete) w("rewindYear", "year" to r.year) else w("soFar"))
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { r.topAlbums.take(3).forEachIndexed { i, a -> if (covers == null) Cover(a.album.image, size = 96.dp) else covers.getOrNull(i)?.let { Image(it.asImageBitmap(), null, Modifier.size(96.dp).clip(RoundedCornerShape(12.dp)), contentScale = ContentScale.Crop) } } }
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) { Top5(w("sumArtists"), r.topArtists.map { it.artist.name }, Modifier.weight(1f)); Top5(w("sumTracks"), r.topTracks.map { it.track.title }, Modifier.weight(1f)) }
    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) { Two(w("sumMinutes"), Words.number(r.minutes), Modifier.weight(1f)); r.genres.firstOrNull()?.let { Two(w("sumGenre"), named(it), Modifier.weight(1f)) } }
    Two(w("sumPersona"), w("persona.${r.personality.id}.title"), Modifier)
}

/** Картинка 1080×1920: рисуется за кадром при своей плотности, на экран не попадает. */
@Composable private fun Picture(r: Rewind, done: (Bitmap?) -> Unit) {
    val context = LocalContext.current
    var parts by remember { mutableStateOf<Pair<Bitmap?, List<Bitmap>>?>(null) }
    val layer = rememberGraphicsLayer()
    LaunchedEffect(Unit) { parts = bitmap(context, r.topAlbums.firstOrNull()?.album?.image?.small, true) to r.topAlbums.take(3).mapNotNull { bitmap(context, it.album.image?.large) } }
    val (back, covers) = parts ?: return
    LaunchedEffect(Unit) { repeat(3) { withFrameNanos {} }; done(runCatching { layer.toImageBitmap().asAndroidBitmap() }.getOrNull()) }
    CompositionLocalProvider(LocalDensity provides Density(3f, 1f)) {
        Box(Modifier.requiredSize(360.dp, 640.dp).drawWithContent { layer.record(size = IntSize(1080, 1920)) { this@drawWithContent.drawContent() } }.background(Color.Black).silent()) {
            back?.let { Image(it.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop); Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.5f))) }
            Column(Modifier.fillMaxSize().padding(28.dp), Arrangement.SpaceBetween) { Mark(34.dp, Color.White); Summary(r, covers); White("DalyWave", 15, SemiBold, 0.8f) }
        }
    }
}

/** Карточка на главной, пока итоги не посмотрели. */
@Composable fun RewindCard() {
    val y = remote<RewindYears>("/api/rewind", app.router.top is Route.Rewind).value?.takeIf { it.open && it.season && !it.seen } ?: return
    Box(Modifier.padding(horizontal = pad).fillMaxWidth().height(IntrinsicSize.Min).clip(RoundedCornerShape(22.dp)).background(Color(0xFF07050F)).tap { app.router.go(Route.Rewind(y.current)) }) {
        WaveView(WaveLayout.Card, Modifier.matchParentSize(), additive = true, active = !app.router.player)
        Row(Modifier.heightIn(96.dp).padding(18.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) { White(t("components.rewind.Card.kicker"), 13, soft = 0.75f); White(t("components.rewind.Card.ready", "year" to y.current), 19, SemiBold, lines = 2) }
            Box(Modifier.size(46.dp).clip(CircleShape).background(Color.White), Alignment.Center) { Glyph(Ph.PlayFill, 19.dp, Color.Black) }
        }
    }
}
