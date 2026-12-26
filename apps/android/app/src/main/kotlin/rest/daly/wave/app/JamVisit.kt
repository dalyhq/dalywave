package rest.daly.wave.app

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player as Media
import androidx.media3.exoplayer.ExoPlayer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import rest.daly.wave.api.*
import rest.daly.wave.core.Core
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.Format
import rest.daly.wave.core.query
import rest.daly.wave.system.Debug
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlin.random.Random

/**
 * «Слушать вместе», сторона гостя: чужая очередь, свои треки, голос за пропуск и «Слушать у себя».
 * Токен гостя действует только на `/api/jam/guest/` этой сессии, поэтому запросы идут мимо ядра.
 */
class JamVisit(private val code: String, private val context: Context, private val model: AppModel, private val scope: CoroutineScope) {
    enum class Phase { loading, join, inside, ended, removed }
    enum class Listening { off, loading, on, unavailable }
    class Heart(val name: String, val x: Float)

    var phase by mutableStateOf(Phase.loading); private set
    var invite by mutableStateOf<JamInvite?>(null); private set
    var view by mutableStateOf<JamGuestView?>(null); private set
    var now by mutableStateOf<JamNow?>(null); private set
    val hearts = mutableStateListOf<Heart>()
    var listening by mutableStateOf(Listening.off); private set
    var busy by mutableStateOf(false); private set

    private val server = model.server.url.trimEnd('/')
    private var token: String?
        get() = tokens[code]
        set(v) { if (v == null) tokens -= code else tokens[code] = v }
    /** Когда здесь, по нашим часам, пришла позиция хозяина. */
    private var at = 0L
    private var link: Job? = null
    private var socket: WebSocket? = null
    private var audio: ExoPlayer? = null
    private var loaded: String? = null

    private fun fail(key: String) = model.show("pages.jam._code.$key", error = true)

    // Вход и выход

    suspend fun start() {
        try { invite = model.core.get("/api/jam/join/${code.query}") } catch (_: CoreError) { phase = Phase.ended; return }
        if (token != null) enter() else phase = Phase.join
    }
    fun join(name: String) = working {
        try {
            token = model.core.api<JamJoined>("POST", "/api/jam/join/${code.query}", obj("name" to name.trim().take(32).ifEmpty { null })).token
            enter()
        } catch (e: CoreError) { if (e.code == "jam_ended") phase = Phase.ended else fail(if (e.code == "too_many_requests") "slowDown" else "joinFailed") }
    }
    fun leave(done: () -> Unit) = working { runCatching { send("POST", "leave") }; token = null; close(); done() }

    /** Экран закрыли: гость остаётся в сессии, звук и связь — нет. */
    fun close() {
        link?.cancel(); link = null
        socket?.cancel(); socket = null
        silence()
        audio?.release(); audio = null
    }
    private fun enter() {
        phase = Phase.inside
        link = scope.launch { connect() }
    }
    private fun gone(to: Phase) { token = null; phase = to; close() }
    private fun working(act: suspend () -> Unit) { if (!busy) { busy = true; scope.launch { try { act() } finally { busy = false } } } }

    // Связь

    private suspend fun send(method: String, path: String, body: JsonElement? = null): ByteArray {
        val r = Request.Builder().url("$server/api/jam/guest" + if (path.isEmpty()) "" else "/$path").header("Authorization", "Bearer ${token ?: throw CoreError()}")
            .method(method, body?.toString()?.toRequestBody("application/json".toMediaType()) ?: if (method == "GET") null else ByteArray(0).toRequestBody())
        val (status, data) = withContext(Dispatchers.IO) { runCatching { http.newCall(r.build()).execute().use { it.code to (it.body?.bytes() ?: ByteArray(0)) } }.getOrElse { throw CoreError(message = it.toString()) } }
        if (status in 200..299) return data
        val error = runCatching { data.read<JsonElement>() }.getOrNull()
        val code = error["code"].string ?: error["error"]["code"].string ?: "internal"
        when (code) { "jam_ended", "unauthorized" -> gone(Phase.ended); "jam_removed" -> gone(Phase.removed) }
        throw CoreError(status, code)
    }
    private suspend inline fun <reified T> ask(method: String, path: String, body: JsonElement? = null): T = send(method, path, body).read()

    private suspend fun refresh() { try { ask<JamGuestView>("GET", "").let { view = it; set(it.now) } } catch (_: CoreError) {} }
    private fun set(n: JamNow?) { at = System.currentTimeMillis(); now = n }

    /** События сессии; пропала связь — подключаемся снова и перечитываем. */
    private suspend fun connect() {
        var wait = 1000L
        while (phase == Phase.inside) {
            refresh()
            val token = token ?: return
            val heard = Channel<String>(Channel.UNLIMITED)
            socket = http.newWebSocket(Request.Builder().url("$server/api/jam/guest/ws?token=${token.query}").build(), object : WebSocketListener() {
                override fun onMessage(webSocket: WebSocket, text: String) { heard.trySend(text) }
                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) { heard.close() }
                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) { heard.close() }
            })
            for (m in heard) { wait = 1000; runCatching { m.toByteArray().read<ServerEvent>() }.onSuccess { apply(it) } }
            socket?.cancel()
            delay(wait)
            wait = (wait * 2).coerceAtMost(20_000)
        }
    }
    private suspend fun apply(e: ServerEvent) {
        when (e) {
            is ServerEvent.JamNow -> { set(e.v.now); follow() }
            is ServerEvent.JamChanged -> if (e.v.ended == true) gone(Phase.ended) else if (e.v.removed != null && e.v.removed == view?.me?.id) gone(Phase.removed) else refresh()
            is ServerEvent.JamReaction -> Heart(e.v.guestName, Random.nextFloat() * 0.6f + 0.2f).let { h -> hearts += h; scope.launch { delay(2200); hearts -= h } }
            else -> {}
        }
    }

    /** Позиция у хозяина: между событиями идёт сама. */
    fun positionMs(): Int {
        val n = now ?: return 0
        val ms = n.positionMs + if (n.playing) (System.currentTimeMillis() - at).toInt() else 0
        return if (n.durationMs > 0) ms.coerceAtMost(n.durationMs) else ms
    }

    // Что может гость

    /** Уже в очереди — `true`, ждёт хозяина — `false`. */
    fun queued(id: String): Boolean? {
        val mine = view?.mine.orEmpty().filter { it.track.id == id }
        return if (mine.any { it.status == JamRequestStatus.Pending }) false
        else if (now?.current?.track?.id == id || now?.queue.orEmpty().any { it.track.id == id } || mine.any { it.status == JamRequestStatus.Added }) true else null
    }
    suspend fun search(q: String): List<JamTrack>? = try { ask<JamSearchResults>("GET", "search?q=${q.query}").items } catch (e: CoreError) {
        if (phase == Phase.inside) fail(if (e.code == "too_many_requests") "slowDown" else "searchFailed")
        null
    }
    fun add(x: JamTrack) = working {
        try {
            val r = ask<JamRequest>("POST", "queue", obj("trackId" to x.id))
            view = view?.let { it.copy(mine = listOf(r) + it.mine) }
            model.show("pages.jam._code." + if (r.status == JamRequestStatus.Pending) "sentForApproval" else "added", "title" to x.title)
        } catch (e: CoreError) { if (phase == Phase.inside) fail(refusals[e.code] ?: "addFailed") }
    }
    fun react() { scope.launch { try { send("POST", "react", obj("kind" to "heart")) } catch (e: CoreError) { if (e.code == "too_many_requests") fail("slowDown") } } }
    fun skip() = working {
        try { val s = ask<JamSkip>("POST", "skip"); view = view?.copy(skip = s) } catch (e: CoreError) { if (phase == Phase.inside) fail(if (e.code == "nothing_playing") "nothingPlaying" else "skipFailed") }
    }

    // «Слушать у себя»

    fun toggleListen() {
        if (listening != Listening.off) return silence()
        // Своя музыка и чужая вместе не играют
        model.player.pause()
        listening = Listening.loading
        scope.launch { while (listening != Listening.off) { follow(); delay(500) } }
    }
    fun silence() { audio?.run { pause(); clearMediaItems() }; loaded = null; listening = Listening.off }

    private fun player() = audio ?: ExoPlayer.Builder(context).setHandleAudioBecomingNoisy(true).build().also { p ->
        p.setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
        p.addListener(object : Media.Listener {
            override fun onPlayerError(error: PlaybackException) { listening = Listening.unavailable }
            // Звонок, другое приложение или выдернутые наушники: сами не возобновляем
            override fun onPlayWhenReadyChanged(on: Boolean, reason: Int) { if (!on && reason != Media.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST) silence() }
        })
        Debug.volume?.let { p.volume = it.toFloat() }
        audio = p
    }

    /** Тот же трек с той же позиции: разошлись больше чем на 1,2 секунды — догоняем. */
    private suspend fun follow() {
        val n = now
        if (listening == Listening.off || n == null) return
        val p = player()
        val id = n.current?.track?.id
        if (id == null || !n.live) return p.pause()
        if (loaded != id) {
            loaded = id; listening = Listening.loading
            p.pause()
            try {
                val s = ask<JamStream>("GET", "stream/$id")
                if (loaded != id || listening == Listening.off) return
                p.setMediaItem(MediaItem.fromUri(if ("://" in s.url) s.url else server + s.url)); p.prepare()
            } catch (e: CoreError) {
                if (loaded == id && listening != Listening.off) if (e.code == "forbidden") silence() else listening = Listening.unavailable
                return
            }
        }
        if (listening == Listening.unavailable || p.playbackState == Media.STATE_BUFFERING || p.playbackState == Media.STATE_IDLE) return
        val want = positionMs().toLong()
        if (abs(p.currentPosition - want) > if (n.playing) 1200 else 1000) p.seekTo(want)
        p.playWhenReady = n.playing
        listening = Listening.on
    }

    companion object {
        /** Вернулись на экран — тот же гость, а не ещё один с тем же именем. */
        private val tokens = mutableMapOf<String, String>()
        private val http by lazy { OkHttpClient.Builder().callTimeout(20, TimeUnit.SECONDS).pingInterval(30, TimeUnit.SECONDS).build() }
        private val refusals = mapOf("already_queued" to "alreadyQueued", "nothing_playing" to "nothingPlaying", "too_many_pending" to "tooManyPending", "forbidden" to "addingOff", "explicit_off" to "explicitOff", "too_many_requests" to "slowDown")
    }
}

val JamTrack.fullTitle get() = if (version.isEmpty()) title else "$title ($version)"
val JamTrack.artistLine get() = artists.joinToString(", ")
