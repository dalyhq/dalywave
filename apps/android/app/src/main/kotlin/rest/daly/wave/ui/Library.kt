package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.Format
import rest.daly.wave.core.query
import rest.daly.wave.core.t

private enum class Shown { playlists, albums, artists, downloaded }

@Composable fun LibraryScreen() {
    val wide = LocalWide.current
    // Шире телефона плейлисты уже есть сбоку — открываются альбомы
    var chosen by rememberSaveable { mutableStateOf<Shown?>(null) }
    val shown = chosen ?: if (wide) Shown.albums else Shown.playlists
    var albums by remember { mutableStateOf(emptyList<AlbumSummary>()) }
    var artists by remember { mutableStateOf(emptyList<ArtistSummary>()) }
    var soon by remember { mutableStateOf(emptyList<UpcomingRelease>()) }
    var loaded by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<CoreError?>(null) }
    suspend fun load() = try {
        coroutineScope {
            val a = async { pages<SavedAlbumPage, AlbumSummary>("/api/library/albums") { p -> p.items.map { it.album } to p.nextCursor } }
            val f = async { pages<FollowedArtistPage, ArtistSummary>("/api/library/artists") { p -> p.items.map { it.artist } to p.nextCursor } }
            val u = async { runCatching { app.core.get<UpcomingList>("/api/library/upcoming").items }.getOrDefault(emptyList()) }
            albums = a.await(); artists = f.await(); soon = u.await(); loaded = true; error = null
        }
    } catch (e: CoreError) { error = e }
    LaunchedEffect(app.library.version) { load() }
    val grid = if (wide) Prefs.gridWide else Prefs.grid
    val fallback: LazyListScope.(Boolean, Ph, String) -> Unit = { empty, icon, key ->
        if (empty) item { Fill { error?.let { ErrorView(it, ::load) } ?: if (loaded) EmptyState(icon, t("pages.library.empty.$key"), t("pages.library.empty.${key}Text")) else Spinner() } }
    }
    val downloaded = downloaded()
    val list = rememberLazyListState()
    val playlists = playlists(null, list)
    Pull({ app.library.load(); load() }) {
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = inset(bottom = LocalBottom.current + 24.dp)) {
            item {
                BigTitle(t("nav.library")) {
                    IconButton(Ph.ArrowsDownUp, t("plSort.options"), 22.dp) {
                        app.router.sheet = Sheet.Items(t("plSort.heading")) {
                            listOf(PlaylistSort.Recent, PlaylistSort.Title, PlaylistSort.Custom).forEach { s -> MenuRow(null, t("plSort.${s.raw}"), checked = app.library.sort == s) { app.library.sort(s) } }
                            MenuRow(if (grid) Ph.ListBullets else Ph.SquaresFour, t(if (grid) "pages.library.asList" else "pages.library.asGrid")) { if (wide) Prefs.gridWide = !grid else Prefs.grid = !grid }
                        }
                    }
                    IconButton(Ph.Plus, t("pages.library.create"), 22.dp) {
                        app.router.sheet = Sheet.Items {
                            MenuRow(Ph.Playlist, t("pages.library.newPlaylist"), close = false) { app.router.sheet = Sheet.NewPlaylist }
                            MenuRow(Ph.FolderPlus, t("folder.new"), close = false) { app.router.sheet = Sheet.NewFolder }
                            MenuRow(Ph.Sparkle, t("pages.library.byDescription")) { app.router.go(Route.Describe()) }
                        }
                    }
                }
                TextTabs(Shown.entries.map { it to t("pages.library.filter.$it") }, shown, modifier = Modifier.padding(bottom = 8.dp)) { chosen = it }
            }
            when (shown) {
                Shown.playlists -> {
                    item { Line(t("nav.liked"), Format.count(app.library.likedCount ?: 0, "track"), onClick = { app.router.go(Route.Liked) }) { LikedCover(56.dp) } }
                    playlists()
                    item { Line(t("pages.library.recent"), t("pages.library.kind.playlist"), onClick = { app.router.go(Route.Recent) }) { Tile(Ph.Clock) } }
                    if (app.library.playlists.items.isEmpty() && app.library.loaded) item { EmptyState(Ph.Playlist, t("pages.library.empty.playlists"), t("pages.library.empty.playlistsText")) { SoftButton(t("pages.library.newPlaylist")) { app.router.sheet = Sheet.NewPlaylist } } }
                }
                Shown.albums -> {
                    if (soon.isNotEmpty()) item { Box(Modifier.padding(bottom = 24.dp)) { Shelf(t("pages.library.soon"), soon, { app.router.go(Route.Soon) }) { x, size -> UpcomingCard(x, size) } } }
                    if (grid) grid(albums) { AlbumCard(it) } else items(albums, { it.id }) { AlbumLine(it, it.kindLine) }
                    fallback(albums.isEmpty(), Ph.VinylRecord, "albums")
                }
                Shown.artists -> {
                    if (grid) grid(artists) { ArtistCard(it) } else items(artists, { it.id }) { ArtistLine(it) }
                    fallback(artists.isEmpty(), Ph.Users, "artists")
                }
                Shown.downloaded -> downloaded()
            }
        }
    }
}
/** Все страницы списка подряд. */
private suspend inline fun <reified P, T> pages(path: String, take: (P) -> Pair<List<T>, String?>): List<T> {
    val all = mutableListOf<T>()
    var cursor: String? = null
    do { val (items, next) = take(app.core.get<P>("$path?limit=200" + cursor?.let { "&cursor=${it.query}" }.orEmpty())); all += items; cursor = next } while (cursor != null)
    return all
}

/** Плитка вместо обложки: «Недавно добавленные», папка. */
@Composable fun Tile(icon: Ph, size: Dp = 56.dp) = Box(Modifier.size(size).clip(RoundedCornerShape(12.dp)).background(Ink.fill3), Alignment.Center) { Glyph(icon, size * 0.4f, Ink.text2) }

/** Плейлисты и папки: закреплённые первыми, дальше выбранный порядок. «Свой» меняют за ручку. */
@Composable private fun playlists(folder: String?, list: LazyListState): LazyListScope.() -> Unit {
    val sort = app.library.sort
    val nodes = remember(app.library.playlists, sort) { app.library.nodes(folder).toMutableStateList() }
    val order = rememberReorder(list)
    fun at(k: Any) = nodes.indexOfFirst { it.id == k }
    fun swap(a: Int, b: Int) = nodes.getOrNull(a)?.pinned == nodes.getOrNull(b)?.pinned && nodes.swap(a, b)
    return {
        items(nodes, { it.id }) { n ->
            fun done() { val i = at(n.id); app.library.place(n, nodes.getOrNull(i - 1)) }
            val row = order.row(this, n.id).background(if (order.key == n.id) Ink.ink3 else Color.Transparent)
            val handle: (@Composable () -> Unit)? = if (sort != PlaylistSort.Custom) null else ({ Box(Modifier.offset(x = 12.dp)) { Handle(order, n.id, t("pl.drag", "title" to mixTitle(n.title)), { a, b -> swap(at(a), at(b)) }, { step -> val i = at(n.id); if (swap(i, i + step)) done() }, ::done) } })
            n.list?.let { PlaylistLine(it, row, handle) }
            n.folder?.let { f -> Line(f.title, "${t("folder.kind")} · ${Format.count(app.library.playlists.items.count { it.folderId == f.id }, "playlist")}", row, onLong = { folderMenu(f) }, onClick = { app.router.go(Route.Folder(f.id)) }, trailing = { handle?.invoke() }) { Tile(Ph.Folder) } }
        }
    }
}
fun folderMenu(f: PlaylistFolder) {
    fun change(method: String, title: String? = null) = launch("folder.failed") { app.core.run(method, "/api/playlist-folders/${f.id}", obj("title" to title)); app.library.load() }
    app.router.sheet = Sheet.Items(f.title) {
        MenuRow(Ph.PencilSimple, t("folder.rename")) { app.router.ask = Ask(t("folder.renameTitle"), yes = t("folder.save"), field = f.title, hint = t("folder.newName")) { change("PATCH", it) } }
        MenuRow(Ph.Trash, t("folder.delete"), tint = Ink.danger) { app.router.ask = Ask(t("folder.deleteTitle", "title" to f.title), t("folder.deleteText"), t("folder.delete"), true) { change("DELETE"); if (app.router.top == Route.Folder(f.id)) app.router.back() } }
    }
}
@Composable fun PlaylistLine(p: PlaylistSummary, modifier: Modifier = Modifier, end: (@Composable () -> Unit)? = null) {
    val context = androidx.compose.ui.platform.LocalContext.current
    Line(p.name, p.line, modifier, onLong = { playlistMenu(p, context) }, onClick = { app.router.go(Route.Playlist(p.id)) }, trailing = { if (p.pinned) Glyph(Ph.PushPinFill, 18.dp, Ink.text3, t("nav.pinned")); end?.invoke() }) { PlaylistCover(p, size = 56.dp) }
}

@Composable fun FolderScreen(id: String) {
    val folder = app.library.playlists.folders?.find { it.id == id }
    val title = folder?.title.orEmpty()
    val list = rememberLazyListState()
    val playlists = playlists(id, list)
    Page(title, state = list, actions = {
        folder?.let { f -> IconButton(Ph.DotsThreeVertical, t("common.more")) { folderMenu(f) } }
    }) {
        playlists()
        if (app.library.playlists.items.none { it.folderId == id }) item { EmptyState(Ph.Folder, t("folder.empty"), t("pages.library.empty.folderText")) }
    }
}

@Composable fun RecentScreen() = RemoteView<SavedAlbumPage>("/api/library/albums?limit=40", app.library.version) { p, _ -> Page(t("pages.library.recent")) { grid(p.items) { AlbumCard(it.album) } } }

/** Скачанное: играет и без сети. */
@Composable private fun downloaded(): LazyListScope.() -> Unit {
    val s = app.library.offline
    var tracks by remember { mutableStateOf(emptyList<Track>()) }
    var albums by remember { mutableStateOf(emptyList<AlbumSummary>()) }
    val keys = s.pins.map { "${it.kind}:${it.refId}" }
    LaunchedEffect(keys) {
        fun ids(k: Kind) = s.pins.filter { it.kind == k.name }.mapNotNull { it.refId }
        tracks = ids(Kind.track).let { l -> if (l.isEmpty()) emptyList() else runCatching { app.core.api<TrackList>("POST", "/api/tracks/lookup", obj("ids" to l)).items }.getOrDefault(tracks) }
        albums = ids(Kind.album).mapNotNull { runCatching { app.core.get<AlbumDetail>("/api/albums/$it").album }.getOrNull() }
    }
    return {
        item {
            Row(Modifier.fillMaxWidth().tap(t("pages.library.downloadSettings")) { app.router.go(Route.Settings(SettingsPage.downloads)) }.heightIn(48.dp).padding(horizontal = pad), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                Note(t("pages.library.deviceSize", "size" to Format.bytes(s.usage.totalBytes)))
                if (s.downloads.active + s.downloads.queued > 0) Spinner(Modifier.size(14.dp))
                Spacer(Modifier.weight(1f)); Glyph(Ph.GearSix, 20.dp, Ink.text3)
            }
        }
        if (s.pins.isEmpty() && s.reserve.ready == 0) item { EmptyState(Ph.ArrowCircleDown, t("pages.library.empty.downloaded"), t("pages.library.empty.downloadedText")) }
        if (s.pins.any { it.kind == "liked" }) item { Line(t("nav.liked"), Format.count(app.library.likedCount ?: 0, "track"), onClick = { app.router.go(Route.Liked) }) { LikedCover(56.dp) } }
        if (s.reserve.ready > 0) item { Line(t("pages.downloads.reserve.title"), Format.count(s.reserve.ready, "track"), onClick = { app.router.go(Route.Reserve) }) { Tile(Ph.Waveform) } }
        items(app.library.playlists.items.filter { app.library.pin(Kind.playlist, it.id) != null }, { it.id }) { PlaylistLine(it) }
        items(albums, { it.id }) { AlbumLine(it) }
        if (tracks.isNotEmpty()) { item { Section(t("pages.library.tracks"), Modifier.padding(top = 14.dp)) }; tracks(tracks, PlayFrom(id = "downloaded", title = t("pages.library.filter.downloaded"))) }
    }
}
