package rest.daly.wave.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.core.Core
import rest.daly.wave.core.CoreError

private val nobody = FriendList(shared = SharedFriends(state = SharedState.Off))

/** Друзья: список и кто что слушает. Живое — событиями, список — перечитыванием. */
class Friends(private val core: Core) {
    var list by mutableStateOf(nobody); private set
    var loaded by mutableStateOf(false); private set
    var error by mutableStateOf<CoreError?>(null); private set
    /** Поменялся список — страница друга перечитывает себя. */
    var version by mutableIntStateOf(0); private set

    /** Что видят друзья: приватная сессия видна и на самом экране «Друзья». */
    var privacy by mutableStateOf<Privacy?>(null)

    suspend fun load() {
        runCatching { core.get<Privacy>("/api/friends/privacy") }.onSuccess { privacy = it }
        try {
            val fresh = core.get<FriendList>("/api/friends")
            if (fresh.friends.map { it.person.id } != list.friends.map { it.person.id } || fresh.incoming != list.incoming || fresh.outgoing != list.outgoing) version++
            list = fresh; loaded = true; error = null
        } catch (e: CoreError) { error = e }
    }
    /** `hours6`, `until_off`, `off`. */
    fun hide(mode: String) = core.scope.launch {
        runCatching { core.api<Privacy>("PATCH", "/api/friends/privacy", obj("privateSession" to mode)) }
            .onSuccess { privacy = it; app.show(if (mode == "off") "friends.privateOff" else "friends.privateOn") }.onFailure { app.show("friends.failed", error = true) }
    }
    fun reset() { privacy = null; list = nobody; loaded = false; error = null }
    fun apply(e: FriendActivityEvent) { list = list.copy(friends = list.friends.map { if (it.person.id == e.userId) it.copy(activity = e.activity) else it }) }
}

/** «Слушать вместе», сторона хозяина: гости заходят по ссылке без аккаунта и добавляют треки. */
class JamHost(private val core: Core, private val say: (String, Boolean, Array<out Pair<String, Any?>>) -> Unit) {
    var jam by mutableStateOf<Jam?>(null); private set
    var busy by mutableStateOf(false); private set

    suspend fun load() { runCatching { core.get<JamOverview>("/api/jam") }.onSuccess { jam = it.jam } }
    fun reset() { jam = null }
    fun apply(e: ServerEvent) {
        when (e) {
            is ServerEvent.JamChanged -> if (e.v.ended == true && jam?.id == e.v.jamId) jam = null else core.scope.launch { load() }
            is ServerEvent.JamReaction -> if (e.v.jamId == jam?.id) say("jam.reacted", false, arrayOf("name" to e.v.guestName))
            else -> {}
        }
    }
    /** Кто из гостей добавил трек — подпись в очереди. */
    fun addedBy(trackId: String) = jam?.requests?.firstOrNull { it.status == JamRequestStatus.Added && it.track.id == trackId }?.guestName

    fun start() = run("jam.startFailed") { jam = core.api("POST", "/api/jam") }
    fun update(vararg patch: Pair<String, Any?>) = run { jam = core.api("PATCH", "/api/jam", obj(*patch)) }
    fun answer(r: JamRequest, yes: Boolean) = run { jam = core.api("POST", "/api/jam/requests/${r.id}/${if (yes) "approve" else "decline"}") }
    fun remove(g: JamGuest) = run { core.run("DELETE", "/api/jam/guests/${g.id}"); load() }
    fun end() = run { core.run("DELETE", "/api/jam"); jam = null }

    private fun run(failed: String = "jam.failed", act: suspend () -> Unit) {
        if (busy) return
        busy = true
        core.scope.launch {
            try { act() } catch (e: CoreError) { say(if (e.code == "nothing_playing") "jam.nothingPlaying" else failed, true, emptyArray()) }
            busy = false
        }
    }
}

/** Вечеринка: сцена для телевизора и настройки, которые меняют волну хозяина. */
class PartyHost(private val model: AppModel) {
    var party by mutableStateOf<Party?>(null); private set
    var busy by mutableStateOf(false); private set
    val active get() = party?.active == true
    val settings get() = party?.settings ?: PartySettings(dj = true, noArtistRepeat = true)

    suspend fun load() { runCatching { model.core.get<Party>("/api/party") }.onSuccess { party = it } }
    fun reset() { party = null }
    fun apply(e: ServerEvent) { if (e is ServerEvent.PartyChanged) party = e.v }
    suspend fun update(vararg patch: Pair<String, Any?>): Boolean {
        if (busy) return false
        busy = true
        return try {
            party = model.core.api("PATCH", "/api/party", obj(*patch))
            // Включение вечеринки само открывает «Слушать вместе»
            model.jam.load()
            // «Диджей» — там, где играет звук, если оно это умеет
            if (settings.dj && active && patch.any { it.second == true } && model.player.now.run { device.dj && transition != "dj" }) model.player.transition("dj")
            true
        } catch (_: CoreError) { model.show("party.failed", error = true); false } finally { busy = false }
    }
}
