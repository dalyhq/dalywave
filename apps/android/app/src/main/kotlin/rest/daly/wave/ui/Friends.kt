package rest.daly.wave.ui

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*

@Composable fun FriendsScreen() {
    val list = app.friends.list
    val wide = LocalWide.current
    val live = list.friends.filter { it.activity?.now == true }
    val rest = list.friends.filter { it.activity?.now != true }.sortedByDescending { it.activity?.at.orEmpty() }
    // Живое приходит событиями; раз в минуту сверяем время «20 минут назад»
    LaunchedEffect(Unit) { while (true) { app.friends.load(); delay(60_000) } }
    Pull({ app.friends.load() }) {
        LazyColumn(Modifier.fillMaxSize(), contentPadding = inset(bottom = LocalBottom.current + 24.dp)) {
            item { BigTitle(t("friends.title")) { IconButton(Ph.UserPlus, t("pages.friends.index.invite"), 22.dp) { app.router.sheet = Sheet.Invite } } }
            items(list.incoming, { "in${it.person.id}" }) { r -> PersonLine(r.person, t("pages.friends.index.wants")) { Answers(r.person.id) } }
            item { SharedNote(list.shared) }
            if (app.friends.privacy?.privateSession == true) item { Line(t("friends.private"), t("friends.privateHint"), trailing = { SoftButton(t("friends.privateStop")) { app.friends.hide("off") } }) { Glyph(Ph.EyeSlash, 24.dp, Ink.text2) } }
            if (live.isNotEmpty()) {
                head("friends.activity")
                if (wide) grid(live) { LiveCard(it, it.activity!!) } else {
                    item { Featured(live[0], live[0].activity!!) }
                    items(live.drop(1), { it.person.id }) { ActivityLine(it) }
                }
            }
            if (rest.isNotEmpty()) { head("pages.friends.recent"); items(rest, { it.person.id }) { ActivityLine(it) } }
            if (list.outside.isNotEmpty()) { head("pages.friends.index.outside"); items(list.outside, { "out${it.person.id}" }) { f ->
                PersonLine(f.person, if (f.relation == Relation.Incoming) t("pages.friends.index.wants") else if (f.relation == Relation.Outgoing) t("components.friends.PersonRow.sent") else null, { friendMenu(f.person) }) {
                    if (f.relation == Relation.Incoming) Answers(f.person.id)
                    else if (f.relation == Relation.Outgoing) SoftButton(t("common.cancel")) { app.act("DELETE", "/api/friends/requests/${f.person.id}") }
                }
            } }
            if (!app.friends.loaded) item { Fill { app.friends.error?.let { ErrorView(it) { app.friends.load() } } ?: Spinner() } }
            else if (list.friends.isEmpty()) item { EmptyState(Ph.Users, t("friends.empty"), t("pages.friends.index.emptyText")) { SoftButton(t("pages.friends.index.invite")) { app.router.sheet = Sheet.Invite } } }
            if (list.outgoing.isNotEmpty()) {
                head("pages.friends.index.outgoing")
                items(list.outgoing, { "to${it.person.id}" }) { r -> PersonLine(r.person, t("components.friends.PersonRow.sent")) { SoftButton(t("common.cancel")) { app.act("DELETE", "/api/friends/requests/${r.person.id}") } } }
            }
        }
    }
}
private fun LazyListScope.head(key: String) = item(key) { Section(t(key), Modifier.padding(top = 18.dp)) }

@Composable private fun PersonLine(p: PersonRef, text: String? = null, onLong: (() -> Unit)? = null, end: @Composable RowScope.() -> Unit = {}) =
    Line(p.name, text, height = 64.dp, onLong = onLong, onClick = { app.router.go(Route.Friend(p.id)) }, trailing = end) { Avatar(p.name, p.avatarUrl, 36.dp) }
@Composable private fun Answers(id: String) = Row(Modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
    SoftButton(t("components.friends.PersonRow.accept")) { app.act("POST", "/api/friends/requests/$id/accept") }
    IconButton(Ph.X, t("components.friends.PersonRow.decline"), 18.dp, modifier = Modifier.offset(x = 14.dp)) { app.act("POST", "/api/friends/requests/$id/decline") }
}
private fun friendMenu(p: PersonRef) { app.router.sheet = Sheet.Items(p.name) { MenuRow(Ph.User, t("pages.friends.index.open")) { app.router.go(Route.Friend(p.id)) }; RemoveFriend(p) } }
@Composable private fun RemoveFriend(p: PersonRef) = MenuRow(Ph.UserMinus, t("pages.friends._id.remove"), tint = Ink.danger) {
    app.router.ask = Ask(t("pages.friends._id.removeTitle", "name" to p.name), t("pages.friends._id.removeText"), t("pl.delete"), true) { app.act("DELETE", "/api/friends/${p.id}") }
}

@Composable private fun WhoPlays(p: PersonRef) = Row(Modifier.fillMaxWidth().clip(CircleShape).tap { app.router.go(Route.Friend(p.id)) }.heightIn(28.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
    Avatar(p.name, p.avatarUrl, 24.dp); Label(p.name, 15, Medium, modifier = Modifier.weight(1f)); PlayingBars(true)
}
private fun play(a: FriendActivity) = app.player.play(listOf(a.track), PlayFrom(ContextType.Queue, title = a.track.title))
/** Первый из тех, кто слушает сейчас, — крупно. */
@Composable private fun Featured(f: Friend, a: FriendActivity) = Row(Modifier.fillMaxWidth().padding(horizontal = pad).padding(bottom = 10.dp), Arrangement.spacedBy(16.dp)) {
    Box(Modifier.clip(RoundedCornerShape(12.dp)).tap(t("common.play")) { play(a) }) { Cover(a.track.album?.image, size = 112.dp) }
    Column(Modifier.weight(1f)) {
        WhoPlays(f.person)
        Label(a.track.fullTitle, 17, SemiBold, modifier = Modifier.padding(top = 5.dp)); Note(a.track.artistLine)
        a.jamCode?.let { JamButton(it, Modifier.padding(top = 9.dp)) }
    }
}
@Composable private fun LiveCard(f: Friend, a: FriendActivity) = Column {
    Box(Modifier.clip(RoundedCornerShape(12.dp)).tap(t("common.play")) { play(a) }) { Cover(a.track.album?.image) }
    Spacer(Modifier.height(12.dp)); WhoPlays(f.person)
    Label(a.track.fullTitle, 17, SemiBold, modifier = Modifier.padding(top = 5.dp)); Note(a.track.artistLine)
    a.jamCode?.let { JamButton(it, Modifier.padding(top = 10.dp)) }
}
/** К другу заходят гостем: его очередь, свои треки, «Слушать у себя». */
@Composable private fun JamButton(code: String, modifier: Modifier = Modifier) = SoftButton(t("friends.listenTogether"), modifier, Ph.Headphones, height = 38.dp) { app.router.go(Route.Jam(code)) }
@Composable private fun ActivityLine(f: Friend) {
    val a = f.activity
    PersonLine(f.person, a?.let { "${it.track.title} — ${it.track.artistLine}" } ?: t("components.friends.ActivityRow.nothing"), { friendMenu(f.person) }) {
        if (a?.now == true) {
            PlayingBars(true)
            Box(Modifier.clip(RoundedCornerShape(8.dp)).tap(t("common.play")) { play(a) }) { Cover(a.track.album?.image, size = 40.dp, radius = 8.dp) }
        } else if (a != null) Note(Format.ago(a.at))
    }
}
/** Общий список daly.rest: предложить подключить или сказать, что он молчит. */
@Composable private fun SharedNote(s: SharedFriends) {
    val p = s.provider ?: return
    if (s.state == SharedState.Down) Note(t("pages.friends.index.sharedDown", "provider" to p.title), Modifier.padding(horizontal = pad, vertical = 10.dp), lines = 3)
    if (s.state == SharedState.Login) Row(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 8.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Glyph(Ph.Link, 22.dp, Ink.text2)
        Column(Modifier.weight(1f)) { Label(t("pages.friends.index.connectTitle", "provider" to p.title), 15, Medium, lines = 2); Note(t("pages.friends.index.connectText"), lines = 3) }
        SoftButton(t("pages.friends.index.connect"), height = 38.dp) { launch { app.connect(p.id, "friends") } }
    }
}

@Composable fun FriendScreen(id: String) = RemoteView<FriendProfile>("/api/friends/$id", app.friends.version) { p, _ ->
    Page(t("pages.friends._id.person")) {
        item {
            Column(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
                Avatar(p.person.name, p.person.avatarUrl, 112.dp); Label(p.person.name, 28, Bold, modifier = Modifier.header())
                p.tasteMatch?.let { Label("${t("pages.friends._id.match")} · ${it.percent}%", 15, color = Ink.text2) }
                when (p.relation) {
                    Relation.None -> SoftButton(t("friends.add"), icon = Ph.UserPlus) { app.act("POST", "/api/friends/requests", obj("userId" to p.person.id), "friends.sent") }
                    Relation.Outgoing -> SoftButton(t("components.friends.PersonRow.cancel")) { app.act("DELETE", "/api/friends/requests/${p.person.id}") }
                    Relation.Incoming -> Answers(p.person.id)
                    Relation.Friend -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { p.activity?.jamCode?.let { JamButton(it) }; SoftButton(t("pages.friends._id.friend"), icon = Ph.Check, height = 38.dp) { app.router.sheet = Sheet.Items(p.person.name) { RemoveFriend(p.person) } } }
                    else -> {}
                }
            }
        }
        if (p.relation == Relation.Friend) {
            p.activity?.let { a -> item { Section(if (a.now) t("pages.friends._id.nowPlaying") else t("pages.friends._id.lastPlayed", "when" to Format.ago(a.at)), Modifier.padding(top = 14.dp)) }; tracks(listOf(a.track), PlayFrom(ContextType.Queue, title = p.person.name)) }
                ?: item { EmptyState(Ph.MoonStars, t("pages.friends._id.quietTitle"), t("pages.friends._id.quietText")) }
            artists("pages.friends._id.common", p.commonArtists)
            artists("pages.friends._id.top", p.topArtists.map { it.artist })
            if (p.playlists.isNotEmpty()) item { Shelf(t("pages.friends._id.playlists"), p.playlists) { x, size -> PlaylistCard(x, size) } }
        } else if (p.relation != Relation.Me) item { EmptyState(Ph.LockSimple, t("pages.friends._id.closedTitle"), t("pages.friends._id.closedText")) }
    }
}
private fun LazyListScope.artists(key: String, list: List<ArtistSummary>) { if (list.isNotEmpty()) item { Shelf(t(key), list) { x, _ -> ArtistCard(x, if (LocalWide.current) 148.dp else 120.dp) } } }

/** Позвать в друзья: поиск по имени, QR и ссылка. */
@Composable fun InviteSheet() {
    val context = LocalContext.current
    var query by remember { mutableStateOf("") }
    var people by remember { mutableStateOf(emptyList<PersonCard>()) }
    var link by remember { mutableStateOf<String?>(null) }
    suspend fun find() { runCatching { app.core.get<PeopleList>("/api/friends/people" + if (query.isBlank()) "" else "?q=${query.query}") }.onSuccess { people = it.items } }
    suspend fun load(method: String) { runCatching { app.core.api<InviteLink>(method, "/api/friends/invite") }.onSuccess { link = it.url } }
    fun act(path: String, body: JsonElement = JsonNull) = launch("friends.failed") { app.core.run("POST", path, body); find(); app.friends.load() }
    LaunchedEffect(Unit) { load("GET") }
    LaunchedEffect(query) { if (query.isNotEmpty()) delay(200); find() }
    SheetTitle(t("friends.add"))
    SearchField(query, t("pages.friends.index.search"), Modifier.padding(horizontal = 24.dp)) { query = it }
    if (query.isEmpty()) link?.let { url ->
        Shared(url, t("pages.friends.index.inviteHint"), t("components.friends.InviteLink.share")) { shareText(context, "${t("pages.friends.index.shareTitle")} $url") }
        TextButton(t("components.friends.InviteLink.reset"), Modifier.align()) { launch("friends.failed") { load("POST") } }
    }
    val shown = people.filter { it.relation != Relation.Me && (query.isNotEmpty() || it.relation == Relation.None) }
    if (shown.isNotEmpty() && query.isEmpty()) Subhead(t("pages.friends.index.people"))
    if (shown.isEmpty() && query.isNotEmpty()) Note(t("pages.friends.index.noOne"), Modifier.padding(24.dp))
    shown.forEach { c ->
        val p = c.person
        Line(p.name, height = 60.dp, side = 24.dp, trailing = {
            when (c.relation) {
                Relation.None -> SoftButton(t("components.friends.PersonRow.add")) { act("/api/friends/requests", obj("userId" to p.id)) }
                Relation.Outgoing -> Note(t("components.friends.PersonRow.sent"))
                Relation.Incoming -> SoftButton(t("components.friends.PersonRow.accept")) { act("/api/friends/requests/${p.id}/accept") }
                else -> Glyph(Ph.Check, 20.dp, Ink.text3)
            }
        }) { Avatar(p.name, p.avatarUrl, 40.dp) }
    }
}
private fun Modifier.align() = fillMaxWidth().wrapContentWidth(Alignment.CenterHorizontally)
@Composable fun Subhead(text: String) = Label(text, 15, SemiBold, Ink.text2, Modifier.padding(horizontal = 24.dp).padding(top = 18.dp, bottom = 6.dp).header())
/** QR, «Отправить» и подсказка: так зовут и в друзья, и слушать вместе. */
@Composable private fun Shared(url: String, hint: String, button: String, share: () -> Unit) = Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(top = 18.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
    QrCode(url); SolidButton(button, icon = Ph.ShareNetwork, wide = false, onClick = share); Note(hint, lines = 3, align = TextAlign.Center)
}

/** «Слушать вместе»: ссылка для гостей, их треки и права. */
@Composable fun JamSheet() {
    val context = LocalContext.current
    fun w(key: String, vararg args: Pair<String, Any?>) = t("components.music.JamPanel.$key", *args)
    val jam = app.jam.jam
    if (jam == null) {
        SheetTitle(t("jam.title"), w("intro"))
        SolidButton(w("start"), Modifier.padding(horizontal = 24.dp), busy = app.jam.busy) { app.jam.start() }
        return
    }
    SheetTitle(t("jam.title"))
    Shared(jam.url, w("scan"), w("share")) { shareText(context, "${w("shareTitle")} ${jam.url}") }
    val waiting = jam.requests.filter { it.status == JamRequestStatus.Pending }
    if (waiting.isNotEmpty()) Subhead(w("pending"))
    waiting.forEach { r ->
        Line(r.track.title, "${r.track.artists.joinToString()} · ${r.guestName}", height = 60.dp, side = 24.dp, trailing = {
            IconButton(Ph.Check, w("approve"), 20.dp) { app.jam.answer(r, true) }; IconButton(Ph.X, w("decline"), 20.dp) { app.jam.answer(r, false) }
        }) { Cover(r.track.image, size = 44.dp, radius = 8.dp) }
    }
    Subhead(w(if (jam.guests.isEmpty()) "noGuests" else "listening"))
    jam.guests.forEach { g -> Line(g.name, w(if (g.online) "here" else "away"), height = 56.dp, side = 24.dp, trailing = { IconButton(Ph.X, w("remove", "name" to g.name), 18.dp, tint = Ink.text3) { app.jam.remove(g) } }) { Avatar(g.name, null, 36.dp) } }
    Spacer(Modifier.height(8.dp))
    Toggle(w("canAdd"), jam.settings.guestsCanAdd) { app.jam.update("guestsCanAdd" to it) }
    Toggle(w("approval"), jam.settings.approval) { app.jam.update("approval" to it) }
    Toggle(w("canListen"), jam.settings.guestsCanListen) { app.jam.update("guestsCanListen" to it) }
    MenuRow(null, w("end"), tint = Ink.danger) { app.jam.end() }
}

/** Ссылка в совместный плейлист: чей он и «Присоединиться». */
@Composable fun JoinPlaylistScreen(code: String) = Invite<PlaylistInvite>("/api/playlists/join/$code", "pages.playlist.join._code.") { d, key ->
    var busy by remember { mutableStateOf(false) }
    fun open(id: String) { app.router.back(); app.router.go(Route.Playlist(id)) }
    PlaylistCover(d.playlist, size = 200.dp)
    Label(t(key + "from", "name" to d.owner.name), 15, color = Ink.text2)
    Label(d.playlist.name, 28, Bold, lines = 3, align = TextAlign.Center); Note(d.playlist.line)
    if (!d.joined) Label(t(key + "text"), 16, color = Ink.text2, lines = 4, align = TextAlign.Center)
    SolidButton(t(key + if (d.joined) "open" else "join"), Modifier.padding(top = 8.dp), busy = busy) {
        if (d.joined) return@SolidButton open(d.playlist.id)
        busy = true
        app.core.scope.launchOr({ busy = false; app.show("friends.failed", error = true) }) {
            val p = app.core.api<PlaylistSummary>("POST", "/api/playlists/join/$code")
            app.library.load(); app.show(key + "joined", "title" to p.name); open(p.id)
        }
    }
}
/** Ссылка «добавь меня в друзья». */
@Composable fun AddFriendScreen(code: String) = Invite<PersonCard>("/api/friends/invite/$code", "pages.friends.add._code.") { d, key ->
    var busy by remember { mutableStateOf(false) }
    Avatar(d.person.name, d.person.avatarUrl, 112.dp); Label(d.person.name, 28, Bold)
    Label(t(key + when (d.relation) { Relation.Me -> "mine"; Relation.Friend -> "already"; else -> "invites" }), 16, color = Ink.text2, lines = 4, align = TextAlign.Center)
    if (d.relation == Relation.Friend) SoftButton(t(key + "open"), Modifier.padding(top = 8.dp)) { app.router.back(); app.router.go(Route.Friend(d.person.id)) }
    else if (d.relation != Relation.Me) SolidButton(t("friends.add"), Modifier.padding(top = 8.dp), busy = busy) {
        busy = true
        app.core.scope.launchOr({ busy = false; app.show("friends.failed", error = true) }) { val c = app.core.api<PersonCard>("POST", "/api/friends/invite/$code"); app.friends.load(); app.router.back(); app.router.go(Route.Friend(c.person.id)) }
    }
}
@Composable private inline fun <reified T : Any> Invite(path: String, key: String, crossinline content: @Composable ColumnScope.(T, String) -> Unit) {
    val r = remote<T>(path)
    Page(null) {
        item {
            Fill {
                val e = r.error
                if (r.value == null && e?.code == "invite_expired") EmptyState(Ph.Link, t(key + "expired"), t(key + "expiredText"))
                else r.value?.let { Column(Modifier.widthIn(max = 420.dp).padding(horizontal = 28.dp, vertical = 24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) { content(it, key) } } ?: e?.let { ErrorView(it) { r.load() } } ?: Spinner()
            }
        }
    }
}
