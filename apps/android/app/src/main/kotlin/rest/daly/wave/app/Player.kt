package rest.daly.wave.app

import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.api.*
import rest.daly.wave.core.Core

// Состояние плеера, как его присылает ядро (crates/client/app/src/app/flush.rs).

@Serializable data class PlayFrom(val type: ContextType = ContextType.Library, val id: String? = null, val title: String = "")
@Serializable data class Entry(val uid: String, val track: Track, val source: String = "", val reason: String? = null, val round: Int = 0, val suggested: Boolean = false)

@Serializable data class NowPlaying(
    val current: Entry? = null, val context: PlayFrom? = null, val playing: Boolean = false, val buffering: Boolean = false, val soundLost: Boolean = false, val durationMs: Int = 0,
    val pending: Pending? = null, val file: File? = null, val volume: Double = 1.0, val muted: Boolean = false, val transition: String = "smart", val expressiveness: Double = 0.5,
    val normalize: Boolean = true, val shuffle: String = "off", val smartAvailable: Boolean = false, val repeat: String = "off", val hasNext: Boolean = false,
    val wave: Wave = Wave(), val versions: Versions? = null, val device: DeviceNow = DeviceNow(), val preview: String? = null,
) {
    @Serializable data class Pending(val uid: String = "", val status: String = "", val queuePosition: Int? = null)
    @Serializable data class File(val codec: String? = null, val bitrateKbps: Int? = null, val lossless: Boolean? = null, val offline: Boolean = false)
    @Serializable data class Prep(val session: String = "", val ready: Int = 0, val need: Int = 0)
    @Serializable data class Wave(val settings: WaveSettings = WaveSettings(), val active: Boolean = false, val session: String? = null, val loading: Boolean = false, val prep: Prep? = null, val starting: String? = null)
    @Serializable data class Versions(val kind: VersionKind = VersionKind.Original, val options: List<VersionKind> = emptyList(), val waiting: VersionKind? = null)
    /** `mirrored` — звук на другом устройстве, а здесь пульт. */
    @Serializable data class DeviceNow(val mirrored: Boolean = false, val remote: Boolean = false, val orphaned: Boolean = false, val name: String = "", val kind: ConnectKind? = null, val volume: Boolean = true, val dj: Boolean = true)
}
@Serializable data class PlayQueue(val manual: List<Entry> = emptyList(), val upcoming: List<Entry> = emptyList(), val upcomingTotal: Int = 0, val history: List<Entry> = emptyList())
@Serializable data class PlayPosition(val positionMs: Int = 0, val durationMs: Int = 0, val moving: Boolean = false)
@Serializable data class PlayDevice(
    val id: String, val name: String = "", val kind: ConnectKind = ConnectKind.Unknown, val platform: Platform = Platform.Unknown, val current: Boolean = false, val online: Boolean = false,
    val active: Boolean = false, val lastSeenAt: String? = null, val volume: Boolean = false, val remote: Boolean = false, val choice: PlayChoice = PlayChoice.Auto, val mediaPlayer: Boolean = false,
)
@Serializable data class SleepState(val timer: String? = null, val endsAtMs: Double? = null, val fading: Boolean = false, val finished: Boolean = false)
@Serializable data class SoundLevel(val rms: Double = 0.0, val peak: Double = 0.0, val bands: List<Double> = emptyList())
@Serializable data class EqState(val preset: String = "off", val gains: List<Double> = emptyList())

/** Плеер для экранов: зеркало состояния ядра и команды ему. */
class Player(private val core: Core) {
    var now by mutableStateOf(NowPlaying()); private set
    var queue by mutableStateOf(PlayQueue()); private set
    var peaks by mutableStateOf(emptyList<Double>()); private set
    var devices by mutableStateOf(emptyList<PlayDevice>()); private set
    var sleep by mutableStateOf(SleepState()); private set
    /** Пришла от ядра в `positionAt`; между событиями её досчитывает экран. */
    var position by mutableStateOf(PlayPosition()); private set
    private var positionAt = SystemClock.elapsedRealtime()
    private val watchers = mutableListOf<() -> Unit>()
    /** Экран блокировки узнаёт об изменениях и без экрана. */
    fun watch(f: () -> Unit) { watchers += f }
    private fun changed() = watchers.forEach { it() }

    val track get() = now.current?.track
    val isPlaying get() = now.playing
    val duration get() = position.durationMs.takeIf { it > 0 } ?: now.durationMs.takeIf { it > 0 } ?: track?.durationMs ?: 0
    fun positionMs() = if (position.moving) (position.positionMs + (SystemClock.elapsedRealtime() - positionAt).toInt()).coerceAtMost(duration) else position.positionMs
    /** Играет ли сейчас этот альбом, плейлист, артист. */
    fun isSource(from: PlayFrom) = now.context?.let { it.type == from.type && (from.id == null || it.id == from.id) } == true

    // События ядра

    @Serializable private data class View(val now: NowPlaying = NowPlaying(), val queue: PlayQueue = PlayQueue(), val peaks: List<Double>? = null, val devices: List<PlayDevice> = emptyList(), val positionMs: Int = 0)
    fun apply(state: JsonElement) {
        val v = state.to<View>()
        now = v.now; queue = v.queue; peaks = v.peaks ?: emptyList(); devices = v.devices
        position = PlayPosition(v.positionMs, v.now.durationMs)
        changed()
    }

    /** Разбор — в потоке ядра, правка состояния — в главном; `null` — событие не наше. */
    fun event(name: String, data: ByteArray): (() -> Unit)? {
        val set: () -> Unit = when (name) {
            "player.now" -> data.read<NowPlaying>().let { { now = it } }
            "player.queue" -> data.read<PlayQueue>().let { { queue = it } }
            "player.peaks" -> data.read<List<Double>?>().let { { peaks = it ?: emptyList() } }
            "player.position" -> data.read<PlayPosition>().let { { position = it; positionAt = SystemClock.elapsedRealtime() } }
            "connect.devices" -> data.read<List<PlayDevice>>().let { { devices = it } }
            "audio.sleep" -> data.read<SleepState>().let { { sleep = it } }
            else -> return null
        }
        return { set(); changed() }
    }

    // Команды

    fun toggle() = core.send("player.toggle")
    fun play() = core.send("player.play")
    fun pause() = core.send("player.pause")
    fun next() = core.send("player.next")
    fun previous() = core.send("player.prev")
    fun seek(ms: Int) {
        position = position.copy(positionMs = ms)
        positionAt = SystemClock.elapsedRealtime()
        core.send("player.seek", obj("positionMs" to ms))
        changed()
    }
    fun play(tracks: List<Track>, from: PlayFrom, at: Int? = null, shuffle: Boolean? = null) {
        if (tracks.isNotEmpty()) core.send("player.playTracks", obj("tracks" to tracks.json(), "context" to obj("type" to from.type, "id" to from.id, "title" to from.title), "index" to at, "shuffle" to shuffle))
    }

    fun like(t: Track? = null) = core.send("library.like", obj("track" to t?.json()))
    fun dislike(t: Track? = null) = core.send("wave.dislike", obj("track" to t?.json()))
    fun notNow() = core.send("wave.notNow")
    fun more() = core.send("wave.more")
    fun shuffle(on: Boolean? = null) = core.send("player.shuffle", obj("on" to on))
    fun loop(mode: String? = null) = core.send("player.repeat", obj("mode" to mode))

    fun startWave(settings: WaveSettings? = null, seed: JsonElement? = null, title: String? = null) = core.send("wave.start", obj("settings" to settings?.json(), "seed" to seed, "title" to title))
    fun setWave(settings: WaveSettings) {
        now = now.copy(wave = now.wave.copy(settings = settings))
        core.send("wave.set", obj("settings" to settings.json()))
    }

    fun playNext(t: Track) = core.send("queue.playNext", obj("track" to t.json()))
    fun enqueue(tracks: List<Track>, title: String) = core.send("queue.add", obj("tracks" to tracks.json(), "title" to title))
    fun jump(e: Entry) = core.send("queue.jump", obj("uid" to e.uid))
    /** Подобранное умным перемешиванием после этого больше не предлагается. */
    fun remove(e: Entry) = core.send(if (e.suggested) "queue.drop" else "queue.remove", obj("uid" to e.uid))
    /** Подобранное — в плейлист, который играет, если он свой; иначе выбор плейлиста. */
    fun keep(e: Entry) {
        val own = now.context?.takeIf { it.type == ContextType.Playlist }?.let { c -> app.library.editable.find { it.id == c.id } } ?: return run { app.router.sheet = Sheet.AddToPlaylist(listOf(e.track)) }
        core.scope.launch {
            runCatching { app.library.add(listOf(e.track), own) }.onFailure { app.show("pl.addFailed", error = true) }
                .onSuccess { core.send("queue.keep", obj("uid" to e.uid)); app.show("pl.added", "title" to e.track.title, "playlist" to own.title) }
        }
    }
    fun clearManual() = core.send("queue.clear")
    fun move(from: Int, to: Int) {
        queue = queue.copy(manual = queue.manual.toMutableList().apply { add(to, removeAt(from)) })
        core.send("queue.move", obj("from" to from, "to" to to))
    }

    fun select(d: PlayDevice) = core.send("connect.select", obj("id" to d.id))
    fun playHere() = core.send("connect.here", obj("play" to true))
    fun update(d: PlayDevice, vararg patch: Pair<String, Any?>) = core.send("connect.update", obj("id" to d.id, "patch" to obj(*patch)))
    fun version(kind: VersionKind) = core.send("player.version", obj("kind" to kind))
    fun transition(mode: String) = core.send("player.transition", obj("mode" to mode))
    fun expressiveness(v: Double) = core.send("player.expressiveness", obj("value" to v))
    fun normalize(on: Boolean) = core.send("player.normalize", obj("on" to on))
    fun volume(v: Double) = core.send("player.volume", obj("volume" to v))
    fun sleep(timer: JsonElement = JsonNull) = core.send("audio.sleep", obj("timer" to timer))

    suspend fun preview(t: Track, startMs: Int? = null): Boolean = runCatching { core.call<Boolean>("player.preview", obj("track" to t.json(), "startMs" to startMs)) }.getOrDefault(false)
    fun stopPreview(resume: Boolean? = null) = core.send("player.previewStop", obj("resume" to resume))
}
