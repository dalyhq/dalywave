package rest.daly.wave.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*

private enum class Mode { view, edit, add }

@Composable fun PlaylistScreen(id: String) {
    var mode by remember { mutableStateOf(Mode.view) }
    val context = LocalContext.current
    val r = remote<PlaylistDetail>("/api/playlists/$id", app.library.version)
    /** Выбранные строки: пока есть хоть одна, список отмечают, а не включают. */
    val picked = remember { mutableStateListOf<String>() }
    BackHandler(mode != Mode.view || picked.isNotEmpty()) { if (picked.isEmpty()) mode = Mode.view else picked.clear() }
    val d = r.value
    if (d != null && mode == Mode.edit) return PlaylistEditor(d, { r.load() }) { mode = Mode.view }
    if (d != null && mode == Mode.add) return AddTracks(d.playlist, d.items.map { it.track }) { mode = Mode.view }
    RemoteView<PlaylistDetail>("/api/playlists/$id", app.library.version) { _, _ ->
        val detail = d ?: return@RemoteView
        val p = detail.playlist
        val list = detail.items.map { it.track }
        val from = PlayFrom(ContextType.Playlist, p.id, p.name)
        val mine = p.kind == PlaylistKind.User && p.access != PlaylistAccess.Viewer
        val many = p.collaborative == true
        // Трек могли убрать с другого устройства — выбранным он больше не считается
        val chosen = detail.items.filter { it.id in picked }
        val picking = chosen.isNotEmpty()
        fun act(run: (List<Track>) -> Unit) { run(chosen.map { it.track }); picked.clear() }
        Page(if (picking) t("pl.selected", "n" to chosen.size) else t("pages.playlist._id.title"), !picking, actions = {
            if (picking) {
                IconButton(Ph.ListPlus, t("track.enqueue")) { act { app.player.enqueue(it, Format.count(it.size, "track")) } }
                IconButton(Ph.Plus, t("pl.add")) { act { app.router.sheet = Sheet.AddToPlaylist(it) } }
                if (mine) IconButton(Ph.MinusCircle, t("pl.removeFrom")) { act { remove(r, chosen) } }
                IconButton(Ph.X, t("pl.clearSelection"), 22.dp) { picked.clear() }
            }
        }) {
            item {
                CollectionHeader(p.name, "${Format.count(list.size, "track")} · ${Format.length(list.sumOf { it.durationMs })}", from, list, (Kind.playlist to p.id).takeIf { p.access != PlaylistAccess.Viewer }, p.description, { People(p) }, {
                    playlistMenu(p, context) {
                        if (mine) { MenuRow(Ph.PencilSimple, t("pl.edit")) { mode = Mode.edit }; MenuRow(Ph.Plus, t("pl.addTracks")) { mode = Mode.add } }
                    }
                }) { PlaylistCover(p, size = it, radius = 16.dp) }
            }
            if (list.isEmpty()) item { EmptyState(Ph.Playlist, t("pages.playlist._id.empty"), t("pages.playlist._id.emptyMine").takeIf { mine }) { if (mine) SoftButton(t("pl.addTracks")) { mode = Mode.add } } }
            itemsIndexed(detail.items, { _, x -> x.id }) { i, x ->
                val who = if (many) p.members?.find { it.id == x.addedBy }?.takeIf { it.id != app.user?.id }?.name else null
                TrackRow(x.track, subtitle = who?.let { "${x.track.artistLine} · $it" }, menu = Sheet.Menu(x.track, remove = if (mine) ({ remove(r, listOf(x)) }) else null) { MenuRow(Ph.CheckCircle, t("pl.select")) { picked += x.id } }, picked = if (picking) x.id in picked else null) {
                    if (picking) { if (!picked.remove(x.id)) picked += x.id }
                    else if (app.player.track?.id == x.track.id && app.player.isSource(from)) app.player.toggle() else app.player.play(list, from, i)
                }
            }
            if (p.kind == PlaylistKind.Smart || p.generator == "describe") item { SmartFooter(p.id) { r.load() } }
        }
    }
}
/** Убрать треки: пропадают сразу, «Вернуть» ставит каждый на прежнее место. */
private fun remove(r: Remote<PlaylistDetail>, gone: List<PlaylistItem>) {
    val d = r.value ?: return
    val ids = gone.map { it.id }.toSet()
    val before = d.items.mapIndexed { i, x -> x.id to d.items.getOrNull(i - 1)?.id }.toMap()
    val base = "/api/playlists/${d.playlist.id}/items"
    r.edit { it.copy(items = it.items.filter { i -> i.id !in ids }) }
    app.core.scope.launchOr({ app.show("pl.failed", error = true); launch(null) { r.load() } }) {
        app.core.run("POST", "$base/remove", obj("itemIds" to gone.map { it.id }))
        val one = gone.singleOrNull()?.track?.title
        app.show(if (one != null) "pl.removed" else "pl.removedMany", "title" to one, "n" to Format.count(gone.size, "track")) {
            launch("pl.failed") {
                // У возвращённой строки новый номер: следующая за ней встаёт уже после него
                val moved = mutableMapOf<String, String>()
                gone.forEach { x ->
                    val after = before[x.id]?.let { moved[it] ?: it }
                    app.core.api<AddedPlaylistItems>("POST", base, obj("trackIds" to listOf(x.track.id), "afterItemId" to after, "atStart" to (after == null))).items.firstOrNull()?.let { moved[x.id] = it.id }
                }
                r.load()
            }
        }
    }
}

/** Чей плейлист и кто ещё в нём. */
@Composable private fun People(p: PlaylistSummary) {
    val people = p.members.orEmpty()
    if (p.collaborative == true && people.isNotEmpty()) Row(Modifier.clip(CircleShape).tap { app.router.sheet = Sheet.People(p) }.padding(vertical = 6.dp, horizontal = 4.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        Row(horizontalArrangement = Arrangement.spacedBy((-8).dp)) { people.take(4).forEach { Box(Modifier.border(2.dp, Ink.ink1, CircleShape).padding(2.dp)) { Avatar(it.name, it.avatarUrl, 24.dp) } } }
        Label(if (people.size > 2) t("pages.playlist._id.andMore", "names" to people[0].name, "n" to people.size - 1) else people.joinToString { it.name }, 14)
    } else p.owner?.takeIf { it.id != app.user?.id }?.let { Label(it.name, 15, Medium, modifier = Modifier.clip(CircleShape).tap { app.router.go(Route.Friend(it.id)) }.padding(4.dp)) }
}

/** Умный плейлист: ещё в том же духе и обновление каждую неделю. */
@Composable private fun SmartFooter(id: String, reload: suspend () -> Unit) {
    val d = remote<DescribedPlaylist>("/api/playlists/$id/describe").value ?: return
    var weekly by remember(d) { mutableStateOf(d.weekly) }
    var busy by remember { mutableStateOf(false) }
    Column(Modifier.widthIn(max = 520.dp).padding(vertical = 20.dp), Arrangement.spacedBy(8.dp)) {
        SoftButton(t("pages.playlist._id.moreLikeThis"), Modifier.padding(horizontal = pad), Ph.Sparkle, !busy) {
            busy = true
            app.core.scope.launchOr({ busy = false; app.show("pl.failed", error = true) }) {
                val n = app.core.api<DescribedAdded>("POST", "/api/playlists/$id/describe/more", obj("count" to 10)).trackIds.size
                app.show(if (n > 0) "pages.playlist._id.moreAdded" else "pages.playlist._id.noMore", "n" to n); reload(); busy = false
            }
        }
        Toggle(t("pages.playlist._id.weekly"), weekly) { on ->
            weekly = on
            app.core.scope.launchOr({ weekly = !on; app.show("pl.failed", error = true) }) { app.core.run("PATCH", "/api/playlists/$id/describe", obj("weekly" to on)); app.show(if (on) "pages.playlist._id.weeklyOn" else "pages.playlist._id.weeklyOff") }
        }
    }
}

fun playlistMenu(p: PlaylistSummary, context: Context, first: @Composable () -> Unit = {}) {
    app.router.sheet = Sheet.Items {
        val user = p.kind == PlaylistKind.User
        val owner = user && (p.access ?: PlaylistAccess.Owner) == PlaylistAccess.Owner
        val path = "/api/playlists/${p.id}"
        fun run(method: String, sub: String, body: JsonElement = JsonNull) = launch("pl.failed") { app.core.run(method, path + sub, body); app.library.load() }
        MenuHead(p.name, p.line) { PlaylistCover(p, size = 52.dp) }
        first()
        if (app.router.top != Route.Playlist(p.id)) PlayRows(PlayFrom(ContextType.Playlist, p.id, p.name)) { app.core.get<PlaylistDetail>(path).items.map { it.track } }
        MenuRow(Ph.ListPlus, t("track.enqueue")) { launch { app.player.enqueue(app.core.get<PlaylistDetail>(path).items.map { it.track }, p.name) } }
        if (p.access != PlaylistAccess.Viewer) MenuRow(if (p.pinned) Ph.PushPinSlash else Ph.PushPin, t(if (p.pinned) "pl.unpin" else "pl.pin")) { run(if (p.pinned) "DELETE" else "PUT", "/pin") }
        val pinned = app.library.pin(Kind.playlist, p.id) != null
        if (p.access != PlaylistAccess.Viewer) MenuRow(if (pinned) Ph.Trash else Ph.ArrowCircleDown, t(if (pinned) "offline.remove" else "offline.downloadAll")) { app.library.pin(Kind.playlist, p.id, !pinned) }
        if (owner) {
            val folders = app.library.playlists.folders.orEmpty()
            if (folders.isNotEmpty()) MenuRow(Ph.Folder, t("folder.moveTo"), close = false) {
                app.router.sheet = Sheet.Items(t("folder.moveTo")) {
                    folders.forEach { f -> MenuRow(Ph.Folder, f.title, checked = f.id == p.folderId) { run("POST", "/move", obj("folderId" to f.id)) } }
                    // Явный null: «ни в какой папке», а не «не меняли»
                    if (p.folderId != null) MenuRow(Ph.FolderMinus, t("folder.moveOut")) { run("POST", "/move", kotlinx.serialization.json.JsonObject(mapOf("folderId" to JsonNull))) }
                }
            }
            MenuRow(Ph.UserPlus, t(if (p.collaborative == true) "pl.people" else "pl.invite"), close = false) { app.router.sheet = Sheet.People(p) }
            MenuRow(Ph.Equalizer, t("pl.set.title"), close = false) { app.router.sheet = Sheet.BuildSet(p) }
        }
        MenuRow(Ph.CopySimple, t(if (user) "pl.duplicate" else "pl.saveAs")) {
            launch("pl.failed") {
                val copy = app.core.api<PlaylistDetail>("POST", "$path/duplicate", obj("title" to if (user) t("pl.copyTitle", "title" to p.name) else p.name))
                app.library.load(); app.show(if (user) "pl.duplicated" else "pl.saved", "title" to copy.playlist.name)
            }
        }
        MenuRow(Ph.ShareNetwork, t("share.action")) { shareLink(context, "/playlist/${p.id}") }
        if (owner) MenuRow(Ph.Code, t("embed.title"), close = false) { app.router.sheet = Sheet.Embed("playlist", p.id, p.name) }
        MenuRow(Ph.FileArrowDown, t("export.action"), close = false) { app.router.sheet = Sheet.Items(t("export.action")) { ExportRows("/api/export/playlists/${p.id}", p.name, context) } }
        if (owner) MenuRow(Ph.Trash, t("pl.delete"), tint = Ink.danger) { drop(p, path, "pl.delete", "pl.deleted") }
        else if (p.access == PlaylistAccess.Member) MenuRow(Ph.SignOut, t("pl.leave"), tint = Ink.danger) { drop(p, "$path/members/${app.user?.id}", "pl.leave", "pl.left") }
    }
}
private fun drop(p: PlaylistSummary, path: String, key: String, done: String) {
    app.router.ask = Ask(t("${key}Title", "title" to p.name), t("${key}Text"), t(key), true) {
        if (app.router.top == Route.Playlist(p.id)) app.router.back()
        app.library.drop(p, path) { undo -> app.show(done, "title" to p.name, undo = undo) }
    }
}

/** Название, описание, обложка, порядок и удаление — одним сохранением. */
@Composable private fun PlaylistEditor(d: PlaylistDetail, changed: suspend () -> Unit, close: () -> Unit) {
    val p = d.playlist
    val owner = p.access != PlaylistAccess.Member
    var title by remember { mutableStateOf(p.title) }
    var text by remember { mutableStateOf(p.description) }
    val items = remember { d.items.toMutableStateList() }
    var busy by remember { mutableStateOf(false) }
    val list = rememberLazyListState()
    val order = rememberReorder(list)
    fun at(k: Any) = items.indexOfFirst { it.id == k }
    fun save() {
        busy = true
        val base = "/api/playlists/${p.id}"
        val left = items.map { it.id }.toSet()
        val gone = d.items.map { it.id }.filter { it !in left }
        app.core.scope.launchOr({ busy = false; app.show("pl.failed", error = true) }) {
            if (title != p.title || text != p.description) app.core.run("PATCH", base, obj("title" to title.trim().take(200), "description" to text.trim().take(2000)))
            if (gone.isNotEmpty()) app.core.run("POST", "$base/items/remove", obj("itemIds" to gone))
            if (items.map { it.id } != d.items.map { it.id }.filter { it in left }) app.core.run("PUT", "$base/order", obj("itemIds" to items.map { it.id }))
            changed(); app.library.load(); close()
        }
    }
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        Row(Modifier.fillMaxWidth().height(56.dp).padding(start = pad - 12.dp, end = pad - 12.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(Ph.X, t("common.cancel"), 22.dp, onClick = close)
            Label(t("pl.edit"), 17, SemiBold, align = TextAlign.Center, modifier = Modifier.weight(1f).header())
            TextButton(t("common.save"), color = accent(), enabled = !busy && title.isNotBlank()) { save() }
        }
        LazyColumn(Modifier.weight(1f), list, inset(bottom = LocalBottom.current + 24.dp)) {
            if (owner) item("head") {
                Column(Modifier.padding(horizontal = pad).padding(bottom = 16.dp), Arrangement.spacedBy(12.dp)) {
                    CoverEditor(p, changed)
                    Field(title, t("pl.titleLabel")) { title = it }
                    Field(text, t("pl.descPlaceholder"), lines = 5) { text = it }
                }
            }
            if (items.isEmpty()) item("none") { EmptyState(Ph.Playlist, t("pl.editEmpty")) }
            items(items, { it.id }) { x ->
                Row(order.row(this, x.id).background(if (order.key == x.id) Ink.ink3 else Color.Transparent).fillMaxWidth().heightIn(60.dp).padding(start = pad - 12.dp, end = pad - 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (owner) IconButton(Ph.MinusCircle, t("pl.removeTrack", "title" to x.track.title), 22.dp, tint = Ink.danger) { items.remove(x) } else Spacer(Modifier.width(12.dp))
                    Cover(x.track.album?.image, size = 44.dp, radius = 8.dp)
                    Column(Modifier.weight(1f).padding(horizontal = 12.dp)) { Label(x.track.title, 15, Medium); Note(x.track.artistLine) }
                    Handle(order, x.id, t("pl.drag", "title" to x.track.title), { a, b -> items.swap(at(a), at(b)) }, { items.swap(at(x.id), at(x.id) + it) }) {}
                }
            }
        }
    }
}
/** Обложка плейлиста: своя картинка или мозаика. */
@Composable private fun CoverEditor(p: PlaylistSummary, changed: suspend () -> Unit) {
    val context = LocalContext.current
    var busy by remember { mutableStateOf(false) }
    val path = "/api/playlists/${p.id}/cover"
    fun change(act: suspend () -> Unit) { busy = true; app.core.scope.launchOr({ busy = false; app.show("pl.coverFailed", error = true) }) { act(); changed(); app.library.load(); busy = false } }
    val pick = rememberLauncherForActivityResult(PickVisualMedia()) { uri ->
        if (uri != null) change {
            val file = shareFile(context, "cover.jpg")
            withContext(Dispatchers.IO) { runCatching { picture(context, uri, 1200).run { file.outputStream().use { compress(Bitmap.CompressFormat.JPEG, 88, it) } } }.onFailure { throw CoreError(message = it.message.orEmpty()) } }
            app.upload<JsonElement>("PUT", path, file.path, "image/jpeg", "cover-${p.id}")
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(contentAlignment = Alignment.Center) { PlaylistCover(p, size = 88.dp); if (busy) Spinner() }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SoftButton(t("pl.coverChoose"), icon = Ph.Image, enabled = !busy) { pick.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) }
            if (p.image != null) SoftButton(t("pl.coverMosaic"), icon = Ph.SquaresFour, enabled = !busy) { change { app.core.run("DELETE", path) } }
        }
    }
}
/** Картинка не больше `side` по длинной стороне, уже повёрнутая как надо. */
internal fun picture(context: Context, uri: Uri, side: Int): Bitmap =
    if (android.os.Build.VERSION.SDK_INT >= 28) ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { d, info, _ ->
        d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        val k = side.toFloat() / maxOf(info.size.width, info.size.height)
        if (k < 1) d.setTargetSize((info.size.width * k).toInt(), (info.size.height * k).toInt())
    } else @Suppress("DEPRECATION") android.provider.MediaStore.Images.Media.getBitmap(context.contentResolver, uri).let { b ->
        val k = side.toFloat() / maxOf(b.width, b.height)
        if (k < 1) Bitmap.createScaledBitmap(b, (b.width * k).toInt(), (b.height * k).toInt(), true) else b
    }

/** Добавить треки в открытый плейлист: подходящие к нему, а с запросом — поиск. */
@Composable private fun AddTracks(p: PlaylistSummary, there: List<Track>, close: () -> Unit) {
    var query by remember { mutableStateOf("") }
    var items by remember { mutableStateOf(emptyList<Track>()) }
    var fits by remember { mutableStateOf(true) }
    val added = remember { mutableStateListOf<String>().apply { addAll(there.map { it.id }) } }
    LaunchedEffect(query) {
        if (query.isBlank()) {
            val ids = there.map { it.id }.take(100)
            val like = if (ids.isEmpty()) emptyList() else runCatching { app.core.api<WaveItems>("POST", "/api/tracks/suggest", obj("trackIds" to ids, "exclude" to ids, "limit" to 20)).items.map { it.track } }.getOrDefault(emptyList())
            fits = like.isNotEmpty()
            items = like.ifEmpty { runCatching { app.core.get<LikedTrackPage>("/api/library/tracks?limit=30").items.map { it.track } }.getOrDefault(emptyList()) }
        } else { delay(220); runCatching { app.core.get<SearchResults>("/api/search?q=${query.query}&limit=30") }.onSuccess { items = it.tracks } }
    }
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = pad), verticalAlignment = Alignment.CenterVertically) { Label(t("pl.addTracks"), 20, Bold, modifier = Modifier.weight(1f).header()); TextButton(t("pl.done"), color = accent(), onClick = close) }
        SearchField(query, t("pl.searchTracks"), Modifier.padding(horizontal = pad).padding(bottom = 8.dp), 52.dp) { query = it }
        LazyColumn(Modifier.weight(1f), contentPadding = inset(bottom = LocalBottom.current + 24.dp)) {
            if (query.isBlank() && items.isNotEmpty()) item { Caption(t(if (fits) "pl.fits" else "pl.fromLiked"), Modifier.padding(vertical = 8.dp)) }
            items(items, { it.id }) { x ->
                val on = x.id in added
                Line(x.fullTitle, x.artistLine, height = 64.dp, onClick = { launch(null) { app.player.preview(x) } }, trailing = {
                    IconButton(if (on) Ph.Check else Ph.Plus, t(if (on) "pl.inPlaylist" else "pl.addTrack"), 22.dp, tint = if (on) Ink.text3 else Ink.text1, enabled = !on) {
                        added += x.id
                        app.core.scope.launchOr({ added -= x.id; app.show("pl.addFailed", error = true) }) { app.library.add(listOf(x), p) }
                    }
                }) { Cover(x.album?.image, size = 48.dp, radius = 8.dp) }
            }
        }
    }
}

@Composable fun AddToPlaylistSheet(tracks: List<Track>) {
    var query by remember { mutableStateOf("") }
    fun add(p: PlaylistSummary) = launch("pl.addFailed") {
        app.library.add(tracks, p)
        if (tracks.size == 1) app.show("pl.added", "title" to tracks[0].title, "playlist" to p.name) else app.show("pl.addedMany", "n" to Format.count(tracks.size, "track"), "playlist" to p.name)
    }
    val all = app.library.editable
    SheetTitle(t("pl.add"))
    if (all.size > 6) SearchField(query, t("pl.pickSearch"), Modifier.padding(horizontal = 24.dp).padding(bottom = 6.dp)) { query = it }
    Line(t("pl.new"), side = 24.dp, onClick = {
        app.router.sheet = null
        app.router.ask = Ask(t("pl.new"), yes = t("pl.create"), field = tracks.singleOrNull()?.title.orEmpty(), hint = t("pl.newName")) { name -> launch("pl.addFailed") { add(app.library.create(name)) } }
    }) { Tile(Ph.Plus, 52.dp) }
    all.filter { query.isBlank() || plain(query) in plain(it.name) }.forEach { p -> Line(p.name, p.line, side = 24.dp, height = 68.dp, onClick = { app.router.sheet = null; add(p) }) { PlaylistCover(p, size = 52.dp) } }
}
@Composable fun NewPlaylistSheet() = NameSheet("pl.new", "pl.newName", "pl.create") { app.router.go(Route.Playlist(app.library.create(it).id)) }
@Composable fun NewFolderSheet() = NameSheet("folder.new", "folder.newName", "folder.create") { app.core.run("POST", "/api/playlist-folders", obj("title" to it)); app.library.load(); app.router.sheet = null }
/** Одно поле и одна кнопка. */
@Composable private fun NameSheet(title: String, hint: String, button: String, act: suspend (String) -> Unit) {
    var name by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    val go = { if (name.isNotBlank() && !busy) { busy = true; app.core.scope.launchOr({ busy = false; app.show("pl.failed", error = true) }) { act(name.trim()) } } }
    SheetTitle(t(title))
    Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(16.dp)) { Field(name, t(hint), onDone = go) { name = it }; SolidButton(t(button), busy = busy, enabled = name.isNotBlank()) { go() } }
}

/** Участники совместного плейлиста. */
@Composable fun PeopleSheet(playlist: PlaylistSummary) {
    val p = app.library.playlists.items.find { it.id == playlist.id } ?: playlist
    val context = LocalContext.current
    val owner = (p.access ?: PlaylistAccess.Owner) == PlaylistAccess.Owner
    val members = p.members.orEmpty()
    fun w(key: String, vararg args: Pair<String, Any?>) = t("components.music.PlaylistPeople.$key", *args)
    fun run(method: String, path: String, body: JsonElement = JsonNull, done: () -> Unit = {}) = launch("pl.failed") { app.core.run(method, "/api/playlists/${p.id}$path", body); app.library.load(); done() }
    SheetTitle(w("title"))
    if (owner) {
        Toggle(w("collab"), p.collaborative == true, w("collabDesc")) { run(if (it) "PUT" else "DELETE", "/collaborative") }
        Toggle(w("visible"), p.friendsCanSee == true, w("visibleDesc")) { run("PUT", "/visibility", obj("friendsCanSee" to it)) }
    }
    if (p.collaborative != true) return
    val link = if (owner) remote<InviteLink>("/api/playlists/${p.id}/invite").value else null
    link?.let { Column(Modifier.padding(horizontal = 24.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp)) { SolidButton(w("byLink"), icon = Ph.Link) { shareLink(context, "/playlist/join/${it.code}") }; Note(w("linkHint"), lines = 3) } }
    Subhead(w("people"))
    p.owner?.let { Line(it.name, w("owner"), height = 56.dp, side = 24.dp) { Avatar(it.name, it.avatarUrl, 40.dp) } }
    members.filter { it.id != p.owner?.id }.forEach { m -> Line(m.name, height = 56.dp, side = 24.dp, trailing = { if (owner) IconButton(Ph.X, w("remove", "name" to m.name), 18.dp, tint = Ink.text3) { run("DELETE", "/members/${m.id}") } }) { Avatar(m.name, m.avatarUrl, 40.dp) } }
    val rest = app.friends.list.friends.map { it.person }.filter { f -> f.id != p.owner?.id && members.none { it.id == f.id } }
    if (owner && rest.isNotEmpty()) {
        Subhead(w("invite"))
        rest.forEach { f -> Line(f.name, height = 56.dp, side = 24.dp, trailing = { SoftButton(w("add")) { run("POST", "/members", obj("userIds" to listOf(f.id))) { app.show("components.music.PlaylistPeople.invited", "name" to f.name) } } }) { Avatar(f.name, f.avatarUrl, 40.dp) } }
    }
}

/** «Собрать как сет»: порядок по энергии и тональности. */
@Composable fun BuildSetSheet(p: PlaylistSummary) {
    var curve by remember { mutableStateOf(SetCurve.Rise) }
    var preview by remember { mutableStateOf<SetPreview?>(null) }
    var dj by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val base = "/api/playlists/${p.id}"
    LaunchedEffect(curve) { preview = runCatching { app.core.api<SetPreview>("POST", "$base/set/preview", obj("curve" to curve)) }.getOrNull() }
    SheetTitle(t("pl.set.title"))
    TextTabs(listOf(SetCurve.Rise, SetCurve.Wave, SetCurve.Flat).map { it to t("pl.set.${it.raw}") }, curve, 24.dp) { curve = it }
    Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(14.dp)) {
        Note(t("pl.set.${curve.raw}Desc"))
        val label = t("pl.set.energy")
        Row(Modifier.fillMaxWidth().height(90.dp).semantics { contentDescription = label }, Arrangement.spacedBy(2.dp), Alignment.Bottom) {
            preview?.entries.orEmpty().forEach { e -> Box(Modifier.weight(1f).fillMaxHeight(0.1f + 0.9f * (e.energy ?: 0.1).toFloat()).clip(RoundedCornerShape(3.dp)).background(if (e.placed) Ink.text1 else Ink.fill3)) }
        }
        preview?.let { x -> Note(if (x.changed) t("pl.set.smooth", "after" to x.smoothAfter, "total" to (x.entries.size - 1).coerceAtLeast(0), "before" to x.smoothBefore) else t("pl.set.same"), lines = 2) }
    }
    if (app.player.now.device.dj) Toggle(t("pl.set.dj"), dj, t("pl.set.djDesc")) { dj = it }
    SolidButton(t(if (preview?.readOnly == true) "pl.set.applyCopy" else "pl.set.apply"), Modifier.padding(horizontal = 24.dp).padding(top = 10.dp), busy = busy, enabled = preview?.changed == true) {
        busy = true
        app.core.scope.launchOr({ busy = false; app.show("pl.failed", error = true) }) {
            if (preview?.readOnly == true) {
                // Чужой порядок не меняется: собираем копию
                val copy = app.core.api<PlaylistDetail>("POST", "$base/duplicate", obj("title" to t("pl.set.copyTitle", "title" to p.name)))
                app.core.run("POST", "/api/playlists/${copy.playlist.id}/set", obj("curve" to curve)); app.library.load(); app.router.go(Route.Playlist(copy.playlist.id)); app.show("pl.set.applied")
            } else {
                val was = app.core.api<SetApplied>("POST", "$base/set", obj("curve" to curve)).previousItemIds
                app.library.reloadSoon()
                app.show(if (dj) "pl.set.appliedDj" else "pl.set.applied") { launch("pl.failed") { app.core.run("PUT", "$base/order", obj("itemIds" to was)); app.library.reloadSoon() } }
            }
            if (dj) app.player.transition("dj")
            app.router.sheet = null
        }
    }
}
