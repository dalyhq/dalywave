package rest.daly.wave.app

import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.dropWhile
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.core.CoreError

/**
 * «Послушать припев»: ~15 секунд с припева. Очередь и история не трогаются: играющее ждёт на паузе
 * и потом продолжается с того же места. Любое обычное включение заканчивает отрывок.
 */
class Hook(private val app: AppModel) {
    var track by mutableStateOf<Track?>(null); private set
    /** Ищем место и звук. */
    var loading by mutableStateOf(false); private set
    private var from = 0L
    private var length = 15_000
    private var run: Job? = null

    /** Доля прозвучавшего, 0…1. */
    fun part() = if (loading) 0f else ((SystemClock.elapsedRealtime() - from).toFloat() / length).coerceIn(0f, 1f)

    /** `quiet` — отрывок не просили прямо: не нашёлся, и ладно. */
    fun start(x: Track, quiet: Boolean = false) {
        if (track?.id == x.id) return
        run?.cancel()
        track = x; loading = true
        run = app.core.scope.launch {
            try {
                val hook = app.core.get<TrackHook>("/api/tracks/${x.id}/hook")
                val on = hook.ready && app.player.preview(x, hook.startMs)
                ensureActive()
                if (!on) { stop(); if (!quiet) app.show("hook.unavailable"); return@launch }
                length = hook.lengthMs.coerceAtLeast(1000); from = SystemClock.elapsedRealtime(); loading = false
                // Плеер занялся другим — остаётся убрать плашку
                launch { snapshotFlow { app.player.now.preview }.dropWhile { it != x.id }.first { it != x.id }; close() }
                fade(0.0, 1.0, 250)
                delay((length - 1450L).coerceAtLeast(1000))
                fade(1.0, 0.0, 1200)
                stop()
            } catch (_: CoreError) { stop(); if (!quiet) app.show("hook.failed", error = true) }
        }
    }
    /** Отрывок кончился или закрыт: играющее до него продолжается. */
    fun stop(resume: Boolean? = null) { if (track != null) { close(); app.player.stopPreview(resume) } }
    fun listen() { val x = track ?: return; stop(false); app.player.play(listOf(x), PlayFrom(ContextType.Search, title = x.title)) }

    private fun close() { run?.cancel(); track = null; loading = false }
    private suspend fun fade(a: Double, b: Double, ms: Long) = repeat(11) { k ->
        app.core.send("player.previewControl", obj("gain" to a + (b - a) * k / 10)); delay(ms / 10)
    }
}
