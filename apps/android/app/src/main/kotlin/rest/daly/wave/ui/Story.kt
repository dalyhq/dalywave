package rest.daly.wave.ui

import android.content.ContentValues
import android.content.Context
import android.os.Build
import android.provider.MediaStore
import android.util.Log
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runInterruptible
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import rest.daly.wave.system.StoryVideo
import java.io.File
import kotlin.math.abs
import kotlin.math.max

private const val K = "components.music.StoryShare."
private const val M = "components.music.StoryMoment."

/** «История»: выбрать момент песни и собрать вертикальное видео. */
@Composable fun StorySheet(track: Track) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var hook by remember { mutableStateOf<TrackHook?>(null) }
    var lyrics by remember { mutableStateOf(emptyList<LyricsLine>()) }
    var peaks by remember { mutableStateOf(emptyList<Double>()) }
    var start by remember { mutableIntStateOf(0) }
    var length by remember { mutableIntStateOf(15_000) }
    var listening by remember { mutableStateOf<Job?>(null) }
    var work by remember { mutableStateOf<Job?>(null) }
    var part by remember { mutableStateOf<Float?>(null) }
    var movie by remember { mutableStateOf<File?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    // Без звука на сервере выбирать можно только внутри 30-секундного отрывка
    val total = if (hook?.ready == true) track.durationMs else 30_000
    fun move(ms: Int) { start = ms.coerceIn(0, max(0, total - length)) }
    fun stop() { listening?.cancel(); if (listening != null) app.player.stopPreview(); listening = null }
    fun listen() {
        listening = scope.launch {
            if (!app.player.preview(track, start)) { listening = null; app.show(K + "listenFailed", error = true); return@launch }
            delay(length.toLong()); app.player.stopPreview(); listening = null
        }
    }
    suspend fun load() {
        problem = null
        try {
            val h = app.core.get<TrackHook>("/api/tracks/${track.id}/hook")
            if (!h.ready && h.previewUrl == null) { problem = "noAudio"; return }
            hook = h; move(if (h.ready) h.startMs else 0)
            if (app.player.track?.id == track.id) peaks = app.player.peaks
            else runCatching { app.core.get<TrackAnalysis>("/api/tracks/${track.id}/analysis") }.onSuccess { a -> val top = a.energyCurve.maxOrNull() ?: 0; if (top > 0) peaks = a.energyCurve.map { it / top.toDouble() } }
            runCatching { app.core.get<TrackLyrics>("/api/tracks/${track.id}/lyrics") }.onSuccess { if (it.kind == LyricsKind.Synced) lyrics = it.lines }
        } catch (_: CoreError) { problem = "failed" }
    }
    LaunchedEffect(Unit) { load() }
    DisposableEffect(Unit) { onDispose { stop(); work?.cancel() } }
    // Строки выбранного куска: та, что звучит в начале, — с нуля
    val lines = if (hook?.ready != true) emptyList() else lyrics.map { it.tMs - start to it.text }.let { l -> l.filter { it.first < 0 }.takeLast(1).map { 0 to it.second } + l.filter { it.first in 0 until length } }.filter { it.second.isNotEmpty() }
    fun make() {
        stop(); part = -1f
        work = scope.launch {
            val wav = File(context.cacheDir, "story.wav")
            try {
                app.core.data("download", obj("path" to "/api/tracks/${track.id}/story/audio?startMs=$start&lengthMs=$length", "to" to wav.path))
                val art = track.album?.image
                val story = StoryVideo(context, wav, length, bitmap(context, art?.small, true), bitmap(context, art?.large), track.title, track.artistLine, lines)
                val to = shareFile(context, "DalyWave — ${track.title}.mp4")
                runInterruptible(Dispatchers.IO) { story.render(to) { part = it } }
                movie = to
            } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) {
                Log.e("DalyWave", "история", e); problem = if ((e as? CoreError)?.code == "no_audio") "noAudio" else "failed"
            } finally { wav.delete(); part = null }
        }
    }

    SheetTitle(t(K + "title"))
    Column(Modifier.padding(horizontal = pad).fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
        val file = movie
        when {
            problem != null -> { Label(t(K + problem), 16, color = Ink.text2, lines = 3); SoftButton(t(K + "retry")) { scope.launch { load() } } }
            file != null -> {
                var on by remember { mutableStateOf(true) }
                LaunchedEffect(on) { if (on && app.player.isPlaying) app.player.toggle() }
                Box(Modifier.align(Alignment.CenterHorizontally).height(440.dp).aspectRatio(9 / 16f).clip(RoundedCornerShape(22.dp)).tap(t(if (on) "common.pause" else "common.play")) { on = !on }, Alignment.Center) { LoopVideo(android.net.Uri.fromFile(file).toString(), on, Modifier.fillMaxSize(), true); if (!on) Glyph(Ph.PlayFill, 48.dp, androidx.compose.ui.graphics.Color.White) }
                SolidButton(t(K + "share"), icon = Ph.ShareNetwork) { on = false; share(context, file) }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    // До Android 10 запись в галерею требует доступа ко всем файлам — там хватит «Поделиться»
                    if (Build.VERSION.SDK_INT >= 29) SoftButton(t(K + "save"), Modifier.weight(1f)) { scope.launch(Dispatchers.IO) { runCatching { keep(context, file) }.onSuccess { app.show(K + "saved") }.onFailure { app.show(K + "failed", error = true) } } }
                    SoftButton(t(K + "repick"), Modifier.weight(1f)) { movie = null }
                }
            }
            part != null -> Column(Modifier.fillMaxWidth().padding(vertical = 48.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
                val p = part ?: 0f
                Cover(track.album?.image, size = 180.dp, radius = 18.dp)
                if (p < 0) Spinner() else Progress(p, Modifier.widthIn(max = 240.dp))
                Label(if (p < 0) t(K + "prepare") else t(K + "render", "n" to (p * 100).toInt()), 15, color = Ink.text2)
            }
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) { Cover(track.album?.image, size = 64.dp); Column { Label(track.title, 18, SemiBold); Note(track.artistLine) } }
                Choices { StoryVideo.lengths.forEach { n -> Choice(t(M + "sec", "n" to n / 1000), length == n) { stop(); length = n; move(start) } } }
                Moment(track, peaks, start, length, total, ::stop, ::move)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Label("${Format.clock(start)} – ${Format.clock(minOf(total, start + length))}", 14, color = Ink.text2, modifier = Modifier.weight(1f))
                    hook?.takeIf { it.ready && abs(it.startMs - start) > 400 }?.let { h -> SoftButton(t(M + "chorus")) { stop(); move(h.startMs) } }
                    IconButton(if (listening != null) Ph.StopFill else Ph.PlayFill, t(M + if (listening != null) "stop" else "play"), 20.dp, 44.dp) { if (listening != null) stop() else listen() }
                }
                lines.firstOrNull()?.let { Label(it.second, 17, Medium, lines = 2) }
                SolidButton(t(K + "make"), enabled = hook != null) { make() }
            }
        }
    }
}
/** Окно выбранной длины на форме песни. */
@Composable private fun Moment(track: Track, peaks: List<Double>, start: Int, length: Int, total: Int, stop: () -> Unit, move: (Int) -> Unit) {
    val at by rememberUpdatedState(start)
    val go by rememberUpdatedState(move)
    val (box, line, soft) = Triple(Ink.fill2, Ink.text1, Ink.text3.copy(alpha = 0.5f))
    val label = t(M + "moment")
    Canvas(
        Modifier.fillMaxWidth().height(72.dp).semantics { contentDescription = label; stateDescription = Format.clock(at); progressBarRangeInfo = ProgressBarRangeInfo(at.toFloat(), 0f..(total - length).coerceAtLeast(1).toFloat()); setProgress { go(it.toInt()); true } }
            .pointerInput(length, total) {
                awaitEachGesture {
                    val d = awaitFirstDown(); d.consume(); stop()
                    val part = length / total.toFloat()
                    val grab = ((d.position.x / size.width - at / total.toFloat()) / part).takeIf { it in 0f..1f } ?: 0.5f
                    fun to(x: Float) = go(((x / size.width - grab * part) * total).toInt() / 500 * 500)
                    to(d.position.x); horizontalDrag(d.id) { it.consume(); to(it.position.x) }
                }
            },
    ) {
        val from = start / total.toFloat(); val part = length / total.toFloat(); val r = CornerRadius(14.dp.toPx()); val w = max(28.dp.toPx(), size.width * part)
        val left = (size.width * from).coerceAtMost(size.width - w)
        drawRoundRect(box, Offset(left, 0f), Size(w, size.height), r); drawRoundRect(line, Offset(left + 1.dp.toPx(), 1.dp.toPx()), Size(w - 2.dp.toPx(), size.height - 2.dp.toPx()), r, Stroke(2.dp.toPx()))
        val n = (size.width / 5.dp.toPx()).toInt().coerceAtLeast(1); val step = size.width / n
        Peaks.bars(peaks, track.id, n).forEachIndexed { i, v ->
            val x = (i + 0.5f) / n; val h = max(3.dp.toPx(), v * 50.dp.toPx())
            drawRoundRect(if (x >= from && x <= from + part) line else soft, Offset(i * step + 1.dp.toPx(), (size.height - h) / 2), Size(step - 2.dp.toPx(), h), CornerRadius(step / 2))
        }
    }
}
@androidx.annotation.RequiresApi(29) private fun keep(context: Context, file: File) {
    val c = context.contentResolver
    val uri = c.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, ContentValues().apply { put(MediaStore.MediaColumns.DISPLAY_NAME, file.name); put(MediaStore.MediaColumns.MIME_TYPE, "video/mp4"); put(MediaStore.MediaColumns.RELATIVE_PATH, "Movies/DalyWave") })!!
    c.openOutputStream(uri)!!.use { o -> file.inputStream().use { it.copyTo(o) } }
}
