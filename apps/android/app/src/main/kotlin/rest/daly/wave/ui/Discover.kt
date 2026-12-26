package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*

/** «Открытия»: лента незнакомых треков — смахнул, послушал припев, забрал в любимые. */
private class Discoveries(private val scope: CoroutineScope) {
    val cards = mutableStateListOf<Track>()
    val clips = mutableStateMapOf<String, TrackClip>()
    var loading by mutableStateOf(false); private set
    var failed by mutableStateOf(false); private set
    private val asked = mutableMapOf<String, Int>()
    private val hooks = mutableMapOf<String, TrackHook>()
    private var session: String? = null
    private var more: Job? = null; private var videos: Job? = null; private var sound: Job? = null
    private var current: Track? = null; private var entered = 0L; private var stopped = false

    fun start() = scope.launch {
        if (loading) return@launch
        loading = true; failed = false
        try {
            // «Незнакомое» могло кончиться — тогда лента идёт из «Знакомого и нового»
            for (c in listOf(WaveCharacter.New, WaveCharacter.Mix)) if (cards.size < 5) {
                val s = app.core.api<WaveSession>("POST", "/api/wave/sessions", obj("settings" to WaveSettings(character = c).json()))
                session = s.id; add(s.queue)
                if (cards.size < 10) load()
            }
        } catch (_: CoreError) { failed = cards.isEmpty() }
        loading = false
    }
    private fun add(items: List<WaveItem>) = items.forEach { i -> if (cards.none { it.id == i.track.id } && !app.library.isLiked(i.track)) cards += i.track }
    private suspend fun load() { runCatching { app.core.get<WaveItems>("/api/wave/sessions/$session/next?count=12") }.onSuccess { add(it.items) } }

    /** Карточка сменилась: звук новой, видео соседей, добавка в конец ленты. */
    fun moved(i: Int) {
        val x = cards.getOrNull(i) ?: return
        current?.let { if (it.id != x.id && System.currentTimeMillis() - entered < 4000) feedback("skip", it) }
        current = x; entered = System.currentTimeMillis(); stopped = false
        play(x)
        if (i > cards.size - 5 && more?.isActive != true) more = scope.launch { load() }
        videos?.cancel(); videos = scope.launch { askVideos(i) }
    }
    private suspend fun askVideos(i: Int) {
        while (app.motion.allowed) {
            val near = cards.subList(maxOf(0, i - 1), minOf(cards.size, i + 8)).map { it.id }.filter { id -> clips[id].let { it == null || it.state == VideoState.Pending } && (asked[id] ?: 0) < 6 }
            if (near.isEmpty()) return
            near.forEach { asked[it] = (asked[it] ?: 0) + 1 }
            runCatching { app.core.api<ClipList>("POST", "/api/clips", obj("trackIds" to near)) }.onSuccess { l -> l.items.forEach { clips[it.trackId] = it } }
            delay(7000)
        }
    }
    fun video(x: Track): String? {
        val c = clips[x.id] ?: return null
        return (if (c.state == VideoState.Ready && c.url != null) c.url else c.motion?.takeIf { it.state == VideoState.Ready }?.let { it.tall ?: it.square })?.let(app::url)
    }

    /** Припев по кругу: нарастает и затихает, очередь и история не трогаются. */
    private fun play(x: Track) {
        sound?.cancel()
        sound = scope.launch {
            val hook = hooks[x.id] ?: runCatching { app.core.get<TrackHook>("/api/tracks/${x.id}/hook") }.getOrNull()?.also { hooks[x.id] = it } ?: return@launch
            while (isActive) {
                if (!app.player.preview(x, hook.startMs)) return@launch
                fade(0f, 1f, 300); delay(maxOf(2000, hook.lengthMs - 1200).toLong()); fade(1f, 0f, 900)
            }
        }
    }
    private suspend fun fade(from: Float, to: Float, ms: Int) { for (k in 0..10) { app.core.send("player.previewControl", obj("gain" to from + (to - from) * k / 10)); delay(ms / 10L) } }
    private fun feedback(kind: String, x: Track) { session?.let { app.core.send("api", obj("method" to "POST", "path" to "/api/wave/sessions/$it/feedback", "body" to obj("trackId" to x.id, "kind" to kind, "positionMs" to (hooks[x.id]?.startMs ?: 0)))) } }
    /** Уходим: прежняя музыка продолжается с того же места. */
    fun stop(resume: Boolean? = null) { sound?.cancel(); videos?.cancel(); if (!stopped) app.player.stopPreview(resume); stopped = true }
    /** Трек целиком — с места, где он сейчас звучит. */
    fun openWhole(x: Track) {
        stop(false)
        app.player.play(listOf(x), PlayFrom(ContextType.Wave, session, x.title))
        hooks[x.id]?.startMs?.let { app.player.seek(it) }
        app.router.player = true
    }
}

@Composable fun DiscoverScreen() = CompositionLocalProvider(LocalLight provides false) {
    val scope = rememberCoroutineScope()
    val feed = remember { Discoveries(scope) }
    LaunchedEffect(Unit) { feed.start() }
    DisposableEffect(Unit) { onDispose { feed.stop() } }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        val k = "pages.discover."
        if (feed.cards.isEmpty()) Box(Modifier.fillMaxSize(), Alignment.Center) {
            if (feed.failed) EmptyState(Ph.WifiSlash, t(k + "failed"), t(k + "failedText")) { SoftButton(t(k + "retry")) { feed.start() } } else if (feed.loading) Spinner() else EmptyState(Ph.Sparkle, t(k + "empty"), t(k + "emptyText"))
        } else {
            val pager = rememberPagerState { feed.cards.size }
            LaunchedEffect(pager, feed.loading) { if (!feed.loading) snapshotFlow { pager.settledPage }.collect(feed::moved) }
            LaunchedEffect(Unit) { slides = { i -> scope.launch { pager.animateScrollToPage(i) } } }
            VerticalPager(pager, Modifier.fillMaxSize(), key = { feed.cards[it].id }) { i -> Card(feed.cards[i], feed, pager.settledPage == i) }
        }
        IconButton(Ph.X, t(k + "close"), 22.dp, tint = Color.White, modifier = Modifier.statusBarsPadding().padding(start = 6.dp)) { app.router.back() }
    }
}
/** Номер слайда для проверок. */
var slides: (Int) -> Unit = {}

@Composable private fun Card(x: Track, feed: Discoveries, here: Boolean) {
    val haptic = LocalHapticFeedback.current
    val liked = app.library.isLiked(x)
    val k = "pages.discover."
    Box(Modifier.fillMaxSize().pointerInput(x.id) {
        detectTapGestures(onDoubleTap = { if (!app.library.isLiked(x)) app.player.like(x); haptic.performHapticFeedback(HapticFeedbackType.LongPress) }) { feed.openWhole(x) }
    }) {
        x.album?.image?.let { Backdrop(it.small, Modifier.fillMaxSize()) }
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.3f)))
        BoxWithConstraints(Modifier.fillMaxSize().padding(bottom = 80.dp), Alignment.Center) { Cover(x.album?.image, size = minOf(300.dp, maxHeight * 0.5f), radius = 20.dp) }
        feed.video(x)?.takeIf { here }?.let { LoopVideo(it, !app.router.player, Modifier.fillMaxSize()) }
        Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(320.dp).background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.75f)))))
        Row(Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(start = 20.dp, end = 12.dp, bottom = 24.dp), Arrangement.spacedBy(16.dp), Alignment.Bottom) {
            Column(Modifier.weight(1f)) {
                Label(x.fullTitle, 26, Bold, Color.White, lines = 2)
                Label(x.artistLine, 17, color = Color.White.copy(alpha = 0.75f), modifier = Modifier.tap { x.artists.firstOrNull()?.let { feed.stop(); app.router.go(Route.Artist(it.id)) } }.padding(vertical = 8.dp))
            }
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                IconButton(if (liked) Ph.HeartFill else Ph.Heart, t(k + if (liked) "unlike" else "like"), 26.dp, 52.dp, if (liked) Color(0xFFFF7EB6) else Color.White) { app.player.like(x) }
                IconButton(Ph.Plus, t(k + "add"), 26.dp, 52.dp, Color.White) { app.router.sheet = Sheet.AddToPlaylist(listOf(x)) }
                IconButton(Ph.PlayFill, t(k + "listen"), 26.dp, 52.dp, Color.White) { feed.openWhole(x) }
            }
        }
    }
}
