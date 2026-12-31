package rest.daly.wave.app

import android.content.Context
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import rest.daly.wave.api.*
import rest.daly.wave.core.Core
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.query
import rest.daly.wave.system.AppUpdate
import rest.daly.wave.system.Crashes
import rest.daly.wave.ui.WaveEngine
import java.net.URI
import kotlin.random.Random

/** Приложение целиком: ядро, вход, плеер, медиатека. Одно на процесс; экраны появляются, когда оно готово (`booted`). */
lateinit var app: AppModel
var booted by mutableStateOf(false)

enum class Phase { starting, server, login, waiting, ready, broken }

@Serializable data class ServerInfo(val url: String = "", val chosen: Boolean = false, val recent: List<Recent> = emptyList(), val demo: String = "") {
    @Serializable data class Recent(val url: String, val name: String? = null)
}
@Serializable data class AppSession(val serverUrl: String = "", val user: User? = null, val device: Device? = null)
@Serializable data class ServerCheck(val url: String, val name: String? = null, val version: String? = null)
@Serializable data class CoreToast(
    val id: Int, val key: String, val args: Map<String, JsonElement>? = null, val icon: String? = null, val error: Boolean? = null,
    val undo: Int? = null, val action: Action? = null, val durationMs: Int? = null,
) { @Serializable data class Action(val id: Int, val key: String, val args: Map<String, JsonElement>? = null) }

fun host(url: String) = runCatching { URI(url).host }.getOrNull() ?: url

class AppModel(context: Context, config: JsonObject, ask: (String, JsonElement) -> JsonElement?) {
    var phase by mutableStateOf(Phase.starting); private set
    var broken by mutableStateOf(""); private set
    var server by mutableStateOf(ServerInfo()); private set
    var session by mutableStateOf<AppSession?>(null); private set
    var me by mutableStateOf<Me?>(null); private set
    var config by mutableStateOf<ServerConfig?>(null); private set
    /** Настройки, которые следуют за человеком на все его устройства. */
    var account by mutableStateOf<UserSettings?>(null); private set
    var eq by mutableStateOf(EqState()); private set
    var unread by mutableIntStateOf(0)
    val toasts = mutableStateListOf<CoreToast>()
    /** Сколько отправлено: ключ — номер отправки, доля 0…1. */
    val uploads = mutableStateMapOf<String, Double>()
    private val events = java.util.concurrent.atomic.AtomicInteger()
    private val undos = mutableMapOf<Int, () -> Unit>()
    /** Ссылка dalywave://server?url=… — адрес только подставляется в поле. */
    var offeredServer by mutableStateOf<String?>(null)
    /** Меняют сервер: текущий остаётся, пока не выбран новый. */
    var changingServer by mutableStateOf(false); private set

    val core = Core(context, config, ask, ::heard)
    val player = Player(core)
    val library = Library(core)
    val friends = Friends(core)
    val jam = JamHost(core) { key, error, args -> show(key, *args, error = error) }
    val party = PartyHost(this)
    val hook = Hook(this)
    val motion = Motion(core, this)
    val router = Router()
    val updates = AppUpdate(context.applicationContext ?: context, this)
    /** События сервера для открытых экранов: они сами решают, перечитать ли себя. */
    val live = MutableSharedFlow<ServerEvent>(extraBufferCapacity = 64)

    val isDemo get() = me?.demo == true
    val isAdmin get() = me?.permissions?.contains(Permission.Admin) == true
    val user get() = me?.user ?: session?.user

    @Serializable private data class Boot(val server: ServerInfo = ServerInfo(), val session: AppSession? = null, val offline: OfflineStatus? = null, val player: JsonElement = JsonNull, val account: UserSettings? = null, val eq: EqState? = null)

    fun start() = core.scope.launch {
        try {
            // Событие могло обогнать ответ — тогда снимок уже старый, берём свежий
            var boot: Boot; var tries = 0
            do { val n = events.get(); boot = core.call("state") } while (events.get() != n && tries++ < 5)
            server = boot.server; session = boot.session; account = boot.account
            boot.offline?.let { library.offline = it }
            boot.eq?.let { eq = it }
            player.apply(boot.player)
            settle()
        } catch (e: CoreError) { broken = e.message.orEmpty(); phase = Phase.broken }
    }

    /** Какой экран показывать: сервер, вход, ожидание доступа или приложение. */
    private suspend fun settle() {
        if (!server.chosen || changingServer) { phase = Phase.server; return }
        if (session == null) { me = null; phase = Phase.login; return }
        // Вход уже был: экраны открываются сразу, доступ проверяется рядом
        if (phase == Phase.starting && session?.user != null) phase = Phase.ready
        try {
            val fresh = core.get<Me>("/api/auth/me")
            me = fresh
            core.send("auth.save", obj("user" to fresh.user.json()))
            phase = if (fresh.roles.isEmpty()) Phase.waiting else Phase.ready
        } catch (e: CoreError) {
            if (e.status == 401) { session = null; me = null; phase = Phase.login; return }
            // Сервер молчит, но вход был: приложение открывается и без сети
            phase = Phase.ready
        }
        if (phase != Phase.ready) return
        coroutineScope {
            listOf(
                async { library.load() }, async { friends.load() }, async { jam.load() }, async { party.load() },
                async { runCatching { core.get<UserSettings>("/api/settings") }.onSuccess { account = it } },
                async { runCatching { core.get<ServerConfig>("/api/config") }.onSuccess { config = it } },
                async { runCatching { core.get<NotificationPage>("/api/notifications?limit=1") }.onSuccess { unread = it.unread } },
            ).awaitAll()
        }
        Crashes.send(this)
    }
    suspend fun recheck() = settle()
    /** Приложение могла только что запустить система: вход и связь поднимаются мгновение. */
    suspend fun whenReady(): Boolean = withTimeoutOrNull(10_000) { while (phase == Phase.starting) delay(50); phase == Phase.ready } == true

    /** Поток ядра: разобрать здесь, применить — в главном. */
    private fun heard(name: String, data: ByteArray) {
        // Уровни идут мимо главного потока: их читает только волна
        if (name == "player.level") { WaveEngine.level = data.read(); WaveEngine.levels++; return }
        events.incrementAndGet()
        val apply = runCatching { player.event(name, data) ?: library.event(name, data) ?: own(name, data) }
            .onFailure { android.util.Log.e(Core.TAG, "$name: событие не разобрано: $it") }.getOrNull() ?: return
        core.scope.launch { apply() }
    }

    @Serializable private data class Change(val server: ServerInfo = ServerInfo(), val session: AppSession? = null)
    private fun own(name: String, data: ByteArray): (() -> Unit)? = when (name) {
        "toast" -> data.read<CoreToast>().let { { show(it) } }
        "toast.dismiss" -> data.read<JsonElement>()["id"].int?.let { { dismiss(it) } }
        "session" -> data.read<Change>().let { c -> {
            val changed = c.server.url != server.url || c.session?.user?.id != session?.user?.id
            server = c.server; session = c.session
            if (changed) { me = null; unread = 0; RemoteCache.evictAll(); library.reset(); friends.reset(); jam.reset(); party.reset(); motion.reset(); router.reset() }
            core.scope.launch { settle() }
        } }
        "upload.progress" -> data.read<JsonElement>().let { j -> { uploads[j["id"].string.orEmpty()] = j["progress"].number ?: 0.0 } }
        "auth.expired" -> ({ session = null; me = null; phase = Phase.login })
        "live" -> data.read<ServerEvent>().let { e -> {
            when (e) {
                is ServerEvent.LibraryChanged -> library.reloadSoon()
                is ServerEvent.FriendsChanged -> core.scope.launch { friends.load() }
                is ServerEvent.FriendsActivity -> friends.apply(e.v)
                is ServerEvent.NotificationNew -> unread++
                is ServerEvent.NotificationRead -> unread = e.v.unread
                else -> {}
            }
            jam.apply(e); party.apply(e)
            live.tryEmit(e)
        } }
        "live.open" -> if (data.read<JsonElement>()["again"].bool == true) ({ library.reloadSoon(); core.scope.launch { friends.load(); jam.load(); party.load() } }) else null
        "fatal" -> data.read<JsonElement>()["message"].string.orEmpty().let { { broken = it; phase = Phase.broken } }
        else -> null
    }

    // Сервер и вход

    suspend fun check(url: String): ServerCheck = core.call("server.check", obj("url" to url))
    suspend fun choose(s: ServerCheck) {
        changingServer = false
        core.data("server.set", obj("url" to s.url, "name" to s.name))
        settle()
    }
    fun leaveServer() { changingServer = true; phase = Phase.server }
    fun keepServer() { changingServer = false; core.scope.launch { settle() } }
    suspend fun forget(url: String) { server = runCatching { core.call<ServerInfo>("server.forget", obj("url" to url)) }.getOrDefault(server) }

    /** Открыть страницу в браузере: окно приложения даёт MainActivity. */
    var browse: (String) -> Unit = {}
    private var returning: CompletableDeferred<String?>? = null
    /** Показать страницу входа и дождаться ссылки dalywave://auth; `null` — закрыли сами. */
    suspend fun visit(url: String): String? {
        returning?.complete(null)
        val back = CompletableDeferred<String?>().also { returning = it }
        browse(url)
        return back.await().also { if (returning === back) returning = null }
    }
    /** Вернулись в приложение без ссылки. Ссылка может прийти следом — даём ей миг. */
    fun returned() { val r = returning ?: return; core.scope.launch { delay(600); r.complete(null) } }

    suspend fun signIn(demo: Boolean = false) {
        val back = visit(core.call<String>("auth.begin", obj("redirect" to "dalywave://auth", "demo" to demo)))
        if (back == null) core.send("auth.cancel") else core.data("auth.complete", obj("url" to back))
    }
    suspend fun signOut() { runCatching { core.data("auth.logout") }.onFailure { show("auth.logoutFailed", error = true) } }

    fun open(link: Uri) {
        if (link.scheme != "dalywave") return
        when (link.host) {
            "server" -> link.getQueryParameter("url")?.let { offeredServer = it; leaveServer() }
            // Систему могла выгрузить приложение, пока человек входил: тогда ответ ждёт само ядро
            "auth" -> returning?.complete(link.toString()) ?: core.scope.launch { runCatching { core.data("auth.complete", obj("url" to link.toString())) } }
            "share" -> share(link.getQueryParameter("url") ?: link.getQueryParameter("text").orEmpty())
            null -> {}
            else -> core.scope.launch { follow(AppLink(link)) }
        }
    }
    /** Место или музыка по ссылке. Сервер по ней не меняем: незнакомый адрес — смотрим, есть ли такое у нас. */
    private suspend fun follow(link: AppLink) {
        if (!whenReady()) return show("link.signIn", error = true)
        try {
            if (link.elsewhere(server.url)) {
                val probe = link.probe ?: return show("link.elsewhere", error = true)
                try { core.get<JsonElement>(probe) } catch (e: CoreError) { if (e.status == 404) return show("link.elsewhere", error = true) else throw e }
            }
            when (link.host) {
                "play" -> link.play?.let { p -> if (p.type != null) perform(p.type, p.id, track = p.track) else if (player.track == null) player.startWave() else player.play() }
                "wave" -> player.startWave(link.wave)
                else -> router.open(link.path)
            }
        } catch (_: CoreError) { show("pl.failed", error = true) }
    }
    /** Из «Поделиться» другого приложения: ссылка на песню или текст, в котором она есть. */
    fun share(text: String) {
        val link = Regex("""https?://\S+""").find(text)?.value ?: return run { router.open("/search"); router.query = text.trim().take(100) }
        val own = link.removePrefix(server.url.trimEnd('/'))
        if (!own.startsWith("/") || !router.open(own)) router.sheet = Sheet.Link(link)
    }

    /** Отправить файл с ходом загрузки: он виден в `uploads[id]`. */
    suspend inline fun <reified T> upload(method: String, path: String, file: String, mime: String, id: String): T = try {
        uploads[id] = 0.0
        core.call("upload", obj("method" to method, "path" to path, "file" to file, "mime" to mime, "id" to id))
    } finally { uploads -= id }

    /** Поменять настройку: на экране сразу, при отказе сервера — обратно. */
    fun setAccount(vararg patch: Pair<String, Any?>) {
        val before = account
        account = account?.let { JsonObject(it.json() as JsonObject + obj(*patch)).to() }
        core.scope.launch {
            runCatching { core.api<UserSettings>("PATCH", "/api/settings", obj(*patch)) }.onSuccess { account = it }.onFailure { account = before; show("settingsSync.failed", error = true) }
        }
    }
    fun tune(v: EqState) { eq = v; core.send("audio.eq", v.json()) }

    /** Короткое действие с друзьями: сделать и перечитать список. */
    fun act(method: String, path: String, body: JsonElement = JsonNull, done: String? = null) {
        core.scope.launch {
            runCatching { core.run(method, path, body) }.onSuccess { done?.let { show(it) } }.onFailure { show("friends.failed", error = true) }
            friends.load()
        }
    }
    /** Дать доступ к списку друзей или привязать вход: окно провайдера, без нового входа в приложение. */
    suspend fun connect(provider: String, purpose: String) {
        try {
            val ticket = core.api<BrowserTicket>("POST", "/api/auth/oidc/${provider.query}/connect", obj("purpose" to purpose, "redirectUri" to "dalywave://auth"))
            val error = Uri.parse(visit(url(ticket.url)) ?: return).getQueryParameter("error")
            if (error != null && error != "cancelled") show("connect.error.$error", error = true)
            friends.load()
        } catch (_: CoreError) { show("friends.failed", error = true) }
    }
    /** Страница сайта для браузера, уже со входом. Старый сервер так не умеет — просто адрес. */
    fun site(path: String) = core.scope.launch {
        browse(url(runCatching { core.api<BrowserTicket>("POST", "/api/auth/site", obj("next" to path)).url }.getOrDefault(path)))
    }

    // Уведомления внутри приложения

    private fun show(t: CoreToast) {
        toasts.removeAll { it.key == t.key }
        toasts += t
        if (toasts.size > 2) toasts.removeAt(0)
        core.scope.launch { delay((t.durationMs ?: 4000).toLong()); dismiss(t.id) }
    }
    /** Своё уведомление экрана, без ядра. */
    fun show(key: String, vararg args: Pair<String, Any?>, error: Boolean = false, undo: (() -> Unit)? = null) {
        val id = -Random.nextInt(1, Int.MAX_VALUE)
        if (undo != null) undos[id] = undo
        show(CoreToast(id, key, args.associate { (k, v) -> k to element(v) }, error = error, undo = id.takeIf { undo != null }, durationMs = if (undo == null) null else 6000))
    }
    fun dismiss(id: Int) { toasts.removeAll { it.id == id }; undos -= id }
    fun act(id: Int, from: CoreToast) {
        // Свои «Отменить» экрана — с отрицательным номером, остальные знает ядро
        undos[id]?.invoke() ?: core.signal("act", element(id))
        dismiss(from.id)
    }

    /** Ссылка на картинку или страницу сервера. */
    fun url(path: String): String = if ("://" in path) path else server.url.trimEnd('/') + "/" + path.trimStart('/')
}

/** Сделать в фоне и сказать, если не вышло. */
fun launch(failed: String? = "common.loadFailed", act: suspend () -> Unit) {
    app.core.scope.launch { try { act() } catch (_: CoreError) { failed?.let { app.show(it, error = true) } } }
}
/** То же, когда отказ сервера надо разобрать или откатить. */
fun kotlinx.coroutines.CoroutineScope.launchOr(failed: (Exception) -> Unit, act: suspend () -> Unit) = launch { try { act() } catch (e: CoreError) { failed(e) } }
