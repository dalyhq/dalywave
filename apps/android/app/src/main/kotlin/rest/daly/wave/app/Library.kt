package rest.daly.wave.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import rest.daly.wave.api.*
import rest.daly.wave.core.Core

enum class Kind { track, album, artist, playlist, liked }

/** Состояние офлайна, как его присылает ядро (crates/client/app/src/offline.rs). */
@Serializable data class OfflineStatus(
    val online: Boolean = true, val network: String = "unknown", val synced: Boolean = false, val syncedAt: String? = null, val syncing: Boolean = false,
    val settings: Settings = Settings(), val usage: Usage = Usage(), val downloads: Queue = Queue(), val pins: List<Pin> = emptyList(), val reserve: Reserve = Reserve(),
) {
    @Serializable data class Settings(val limitBytes: Long = 0, val wifiOnly: Boolean = true, val reserveEnabled: Boolean = false, val forceOffline: Boolean = false)
    @Serializable data class Usage(val pinnedBytes: Long = 0, val reserveBytes: Long = 0, val cacheBytes: Long = 0, val totalBytes: Long = 0, val files: Int = 0)
    @Serializable data class Queue(val active: Int = 0, val queued: Int = 0, val failed: Int = 0, val overLimit: Int = 0, val waitingForWifi: Boolean = false)
    @Serializable data class Pin(val kind: String = "", val refId: String? = null, val tracksTotal: Int = 0, val tracksReady: Int = 0, val bytes: Long = 0)
    @Serializable data class Reserve(val tracks: Int = 0, val ready: Int = 0, val builtAt: String? = null)
}
@Serializable data class TrackDownload(val trackId: String, val state: String = "", val received: Long = 0, val total: Long = 0)

/** Медиатека: списки, сердца и загрузки. Свежие правки важнее того, что прислал сервер. */
class Library(private val core: Core) {
    var playlists by mutableStateOf(PlaylistList()); private set
    var loaded by mutableStateOf(false); private set
    var likedCount by mutableStateOf<Int?>(null); private set
    private val marks = mutableStateMapOf<String, Boolean>()
    private val status = mutableStateMapOf<String, AudioStatus>()
    val downloads = mutableStateMapOf<String, TrackDownload>()
    var offline by mutableStateOf(OfflineStatus())
    /** Идут загрузки — система должна знать, что приложение ещё работает. */
    var busy: () -> Unit = {}
    /** Меняется, когда медиатеку поменяли: экраны перечитывают себя. */
    var version by mutableIntStateOf(0); private set
    var sort by mutableStateOf(PlaylistSort.Recent); private set
    private var reload: Job? = null

    suspend fun load() = coroutineScope {
        val lists = async { runCatching { core.get<PlaylistList>("/api/playlists") }.getOrNull() }
        val settings = async { runCatching { core.get<UserSettings>("/api/settings") }.getOrNull() }
        val summary = async { runCatching { core.get<LibraryOverview>("/api/library") }.getOrNull() }
        // Ход загрузок ядро присылает само, а что уже скачано — только по вопросу
        runCatching { core.call<List<TrackDownload>>("offline.downloads") }.onSuccess { all -> all.forEach { if (it.trackId !in downloads) downloads[it.trackId] = it } }
        lists.await()?.let { playlists = it.copy(items = it.items.filter { p -> p.id !in gone }); loaded = true }
        settings.await()?.let { sort = it.playlistSort }
        summary.await()?.let { likedCount = it.counts.likedTracks }
        Unit
    }
    fun reset() {
        reload?.cancel()
        playlists = PlaylistList(); loaded = false; likedCount = null
        marks.clear(); status.clear(); downloads.clear()
        version++
    }
    /** Несколько событий подряд — одно перечитывание. */
    fun reloadSoon() {
        reload?.cancel()
        reload = core.scope.launch { delay(400); load(); marks.clear(); version++ }
    }

    fun event(name: String, data: ByteArray): (() -> Unit)? = when (name) {
        "library.mark" -> data.read<JsonElement>().let { j -> { marks["${j["kind"].string}:${j["id"].string}"] = j["on"].bool == true } }
        "track.status" -> data.read<JsonElement>().let { j -> { status[j["trackId"].string.orEmpty()] = AudioStatus.entries.find { it.raw == j["audioStatus"].string } ?: AudioStatus.Unknown } }
        "offline.state" -> data.read<OfflineStatus>().let { { offline = it; busy() } }
        "offline.progress" -> data.read<TrackDownload>().let { { downloads[it.trackId] = it; if (it.state == "ready") keepCover(it.trackId) } }
        "offline.synced" -> ({ reloadSoon() })
        else -> null
    }

    /** Скачан трек — рядом и его обложка: без сети список и плеер не пустые. */
    private fun keepCover(id: String) = core.scope.launch { runCatching { core.get<Track>("/api/tracks/$id").album?.image?.medium }.getOrNull()?.let { cover(it) } }
    var cover: (String) -> Unit = {}

    fun isOn(kind: Kind, id: String, was: Boolean) = marks["$kind:$id"] ?: was
    fun isLiked(t: Track) = isOn(Kind.track, t.id, t.liked)
    fun status(t: Track) = status[t.id] ?: t.audioStatus
    fun mark(kind: Kind, id: String, title: String, on: Boolean) {
        marks["$kind:$id"] = on
        core.send("library.mark", obj("kind" to kind.name, "id" to id, "title" to title, "on" to on))
    }

    // Загрузки

    fun pin(kind: Kind, id: String?) = offline.pins.firstOrNull { it.kind == kind.name && (kind == Kind.liked || it.refId == id) }
    fun pin(kind: Kind, id: String?, on: Boolean) = core.send("offline.pin", obj("kind" to kind.name, "id" to id.takeIf { kind != Kind.liked }, "on" to on))
    fun setOffline(vararg patch: Pair<String, Any?>) = core.send("offline.settings", obj(*patch))

    // Плейлисты

    /** Папки и плейлисты одной лентой, как выбрал человек: закреплённые первыми. */
    class Node(val folder: PlaylistFolder?, val list: PlaylistSummary?, val recent: String) {
        val id = folder?.id ?: list!!.id
        val title = folder?.title ?: list!!.title
        val pinned = list?.pinned == true
        val position = folder?.position ?: list?.position ?: 0.0
    }
    fun nodes(folder: String? = null): List<Node> {
        val folders = playlists.folders.orEmpty()
        fun recent(p: PlaylistSummary) = maxOf(p.playedAt.orEmpty(), p.updatedAt)
        val all = playlists.items.filter { p -> if (folder != null) p.folderId == folder else folders.none { it.id == p.folderId } }.map { Node(null, it, recent(it)) } +
            if (folder == null) folders.map { f -> Node(f, null, maxOf(f.updatedAt, playlists.items.filter { it.folderId == f.id }.maxOfOrNull(::recent).orEmpty())) } else emptyList()
        val order: Comparator<Node> = when (sort) {
            PlaylistSort.Title -> compareBy(java.text.Collator.getInstance(rest.daly.wave.core.Words.locale)) { it.title }
            PlaylistSort.Custom -> compareBy { it.position }
            else -> compareByDescending { it.recent }
        }
        return all.sortedWith(compareByDescending<Node> { it.pinned }.then(order))
    }
    /** «Свой порядок»: строку поставили сразу после [after]. */
    fun place(x: Node, after: Node?) = core.scope.launch {
        val spot = if (after != null) arrayOf<Pair<String, Any?>>("afterId" to after.id) else arrayOf("atStart" to true)
        runCatching { core.run("POST", "/api/${if (x.folder != null) "playlist-folders" else "playlists"}/${x.id}/move", if (x.folder != null) obj(*spot) else obj("folderId" to x.list?.folderId, *spot)) }.onFailure { app.show("pl.failed", error = true) }
        load()
    }
    fun fold(f: PlaylistFolder) {
        playlists = playlists.copy(folders = playlists.folders?.map { if (it.id == f.id) it.copy(collapsed = !f.collapsed) else it })
        core.scope.launch { runCatching { core.run("PATCH", "/api/playlist-folders/${f.id}", obj("collapsed" to !f.collapsed)) } }
    }
    fun sort(v: PlaylistSort) {
        sort = v
        core.scope.launch { runCatching { core.run("PATCH", "/api/settings", obj("playlistSort" to v)) }; load() }
    }
    /** Удалённое пропадает сразу, а на сервер уходит через шесть секунд: до этого его можно вернуть. */
    fun drop(p: PlaylistSummary, path: String, undo: (() -> Unit) -> Unit) {
        gone += p.id
        val was = playlists
        playlists = playlists.copy(items = playlists.items.filter { it.id != p.id })
        val job = core.scope.launch {
            delay(6000)
            try { core.run("DELETE", path); offline.pins.find { it.refId == p.id }?.let { pin(Kind.playlist, p.id, false) } } catch (_: rest.daly.wave.core.CoreError) { app.show("pl.failed", error = true) }
            gone -= p.id; load()
        }
        undo { job.cancel(); gone -= p.id; playlists = was }
    }
    private val gone = mutableSetOf<String>()
    /** Плейлисты, куда можно добавлять. */
    val editable get() = playlists.items.filter { it.kind == PlaylistKind.User && it.access != PlaylistAccess.Viewer }
    suspend fun create(title: String): PlaylistSummary = core.api<PlaylistDetail>("POST", "/api/playlists", obj("title" to title)).playlist.also { load() }
    suspend fun add(tracks: List<Track>, to: PlaylistSummary) {
        core.run("POST", "/api/playlists/${to.id}/items", obj("trackIds" to tracks.map { it.id }))
        reloadSoon()
    }
}
