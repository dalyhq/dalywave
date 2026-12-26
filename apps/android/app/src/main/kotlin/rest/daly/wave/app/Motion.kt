package rest.daly.wave.app

import androidx.compose.runtime.mutableStateMapOf
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.core.Core

/** Живые обложки и клипы: что есть у трека и где клип должен быть под музыку. */
class Motion(private val core: Core, private val app: AppModel) {
    data class Clip(val url: String, val sync: ClipSync) {
        /** Миллисекунда клипа для этой миллисекунды трека; `null` — здесь кадров клипа нет. */
        fun at(ms: Int): Long? {
            sync.segments?.takeIf { it.isNotEmpty() }?.let { parts ->
                return parts.firstNotNullOfOrNull { s -> ((ms - s.offsetMs) / s.rate).takeIf { it >= s.videoStartMs && it < s.videoEndMs }?.toLong() }
            }
            return ((ms - sync.offsetMs) / sync.rate).toLong().takeIf { it >= 0 }
        }
    }
    private val known = mutableStateMapOf<String, TrackClip>()
    val allowed get() = Prefs.motion && app.library.offline.online && !(Prefs.motionWifi && app.library.offline.network == "cellular")
    fun reset() = known.clear()

    suspend fun load(tracks: List<Track>) {
        if (!allowed) return
        // Клип на сервере ещё ищется — спросим ещё пару раз
        repeat(4) {
            val ask = tracks.map { it.id }.filter { id -> known[id].let { it == null || it.state == VideoState.Pending || it.motion?.state == VideoState.Pending } }
            if (ask.isEmpty()) return
            val l = runCatching { core.api<ClipList>("POST", "/api/clips", obj("trackIds" to ask)) }.getOrNull() ?: return
            l.items.forEach { known[it.trackId] = it }
            delay(7000)
        }
    }
    fun hasClip(t: Track) = known[t.id]?.state == VideoState.Ready
    /** «Скрыть клип» — у себя; отмена возвращает. */
    fun hide(t: Track) {
        val was = known[t.id] ?: return
        val path = "/api/tracks/${t.id}/clip/hide"
        known[t.id] = was.copy(state = VideoState.None)
        core.scope.launch {
            runCatching { core.run("POST", path) }
                .onSuccess { app.show("track.clipHidden") { core.scope.launch { runCatching { core.run("DELETE", path) }; known[t.id] = was } } }
                .onFailure { known[t.id] = was; app.show("track.clipFailed", error = true) }
        }
    }
    fun clip(t: Track?): Clip? {
        val c = known[t?.id ?: return null]?.takeIf { allowed && Prefs.clip != ClipStyle.off && it.state == VideoState.Ready } ?: return null
        return Clip(app.url(c.url ?: return null), c.sync ?: return null)
    }
    fun cover(t: Track?): String? = known[t?.id ?: return null]?.motion?.takeIf { allowed && it.state == VideoState.Ready }?.let { it.square ?: it.tall }?.let(app::url)
}
