package rest.daly.wave.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import java.time.LocalDate

// Альбом, артист, любимые, чарт: шапка с обложкой и строки треков.

/** Шапка: обложка, название, «Слушать», «Перемешать», «Скачать» и меню. */
@Composable fun CollectionHeader(
    title: String, meta: String, from: PlayFrom, tracks: List<Track>, pin: Pair<Kind, String>? = null, text: String = "",
    line: @Composable () -> Unit = {}, menu: () -> Unit, art: @Composable (Dp) -> Unit,
) {
    val wide = LocalWide.current
    val align = if (wide) TextAlign.Start else TextAlign.Center
    val words = @Composable {
        Label(title, if (wide) 38 else 26, Bold, lines = 3, align = align, modifier = Modifier.header()); line()
        Note(meta, align = align, lines = 2)
        if (text.isNotBlank()) Label(text, 14, color = Ink.text2, lines = 3, align = align, modifier = Modifier.padding(top = 2.dp))
    }
    val buttons = @Composable { m: Modifier ->
        val mine = app.player.isSource(from)
        val playing = mine && app.player.isPlaying
        Row(m, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            SolidButton(t(if (playing) "common.pause" else "common.play"), Modifier.weight(1f), if (playing) Ph.PauseFill else Ph.PlayFill, enabled = tracks.isNotEmpty(), wide = false) { if (mine) app.player.toggle() else app.player.play(tracks, from) }
            RoundButton(Ph.Shuffle, t("common.shuffle")) { app.player.play(tracks, from, shuffle = true) }
            pin?.let { DownloadButton(it.first, it.second) }
            RoundButton(Ph.DotsThreeVertical, t("common.more"), onClick = menu)
        }
    }
    val shade = Modifier.shadow(24.dp, RoundedCornerShape(16.dp))
    if (!wide) Column(Modifier.fillMaxWidth().padding(horizontal = pad).padding(bottom = 14.dp), Arrangement.spacedBy(5.dp), Alignment.CenterHorizontally) {
        Box(shade) { art(240.dp) }; Spacer(Modifier.height(11.dp)); words(); Spacer(Modifier.height(9.dp)); buttons(Modifier.fillMaxWidth())
    } else Row(Modifier.fillMaxWidth().padding(horizontal = pad).padding(top = 8.dp, bottom = 20.dp), Arrangement.spacedBy(32.dp), Alignment.Bottom) {
        Box(shade) { art(232.dp) }; Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) { words(); buttons(Modifier.widthIn(max = 460.dp).padding(top = 14.dp)) }
    }
}
@Composable fun RoundButton(icon: Ph, label: String, enabled: Boolean = true, onClick: () -> Unit) = IconButton(icon, label, 20.dp, 50.dp, modifier = Modifier.clip(CircleShape).background(Ink.fill3), enabled = enabled, onClick = onClick)

/** «Скачать»: стрелка → кольцо с долей → галочка. */
@Composable fun DownloadButton(kind: Kind, id: String) {
    val pin = app.library.pin(kind, id)
    val part = pin?.let { it.tracksReady / it.tracksTotal.coerceAtLeast(1).toFloat() } ?: 0f
    val label = t(if (pin == null) "offline.downloadAll" else "offline.remove")
    val (ring, back) = Ink.text1 to Ink.fill3
    Box(Modifier.size(50.dp).clip(CircleShape).background(Ink.fill3).tap { app.library.pin(kind, id, pin == null) }.semantics { contentDescription = label; if (pin != null) stateDescription = "${(part * 100).toInt()} %" }, Alignment.Center) {
        if (pin != null && part < 1) Canvas(Modifier.fillMaxSize().padding(5.dp)) { val s = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round); drawCircle(back, style = s); drawArc(ring, -90f, 360 * part.coerceAtLeast(0.03f), false, style = s) }
        Glyph(if (pin == null) Ph.ArrowDown else if (part < 1) Ph.StopFill else Ph.Check, if (pin != null && part < 1) 14.dp else 20.dp)
    }
}

/** Строки одного источника: нажатие играет с этого места, на играющей — пауза. */
fun LazyListScope.tracks(list: List<Track>, from: PlayFrom, key: String = "", numbered: Boolean = false, subtitle: ((Int) -> String)? = null, menu: ((Int) -> Sheet)? = null) =
    itemsIndexed(list, { i, x -> "$key$i ${x.id}" }) { i, x ->
        TrackRow(x, if (numbered) x.trackPosition ?: (i + 1) else null, subtitle?.invoke(i), menu = menu?.invoke(i) ?: Sheet.Menu(x)) {
            if (app.player.track?.id == x.id && app.player.isSource(from)) app.player.toggle() else app.player.play(list, from, i)
        }
    }

/** Жанр — на языке интерфейса, если он нам известен. */
fun genre(name: String) = "genres.$name".let { if (Words.has(it)) t(it) else name }
val AlbumSummary.year get() = releaseDate?.take(4)
val AlbumSummary.kindLine get() = "${t("record.${recordType.raw}")} · ${artist.name}"

@Composable fun AlbumScreen(id: String) = RemoteView<AlbumDetail>("/api/albums/$id") { d, _ ->
    val a = d.album
    val from = PlayFrom(ContextType.Album, a.id, a.title)
    Page(t("pages.album._id.title")) {
        item {
            CollectionHeader(a.title, listOfNotNull(t("record.${a.recordType.raw}"), a.year, Format.count(d.tracks.size, "track"), Format.length(d.totalDurationMs)).joinToString(" · "), from, d.tracks, Kind.album to a.id,
                line = { Label(a.artist.name, 16, Medium, modifier = Modifier.clip(CircleShape).tap { app.router.go(Route.Artist(a.artist.id)) }.padding(vertical = 4.dp)) }, menu = { albumMenu(a) }) { Cover(a.image, size = it, radius = 16.dp) }
        }
        if (d.tracks.isEmpty()) item { EmptyState(Ph.VinylRecord, t("pages.album._id.noTracks")) }
        val discs = d.tracks.withIndex().groupBy { it.value.discNumber }
        discs.toSortedMap().forEach { (disc, list) ->
            if (discs.size > 1) item { Caption(t("pages.album._id.disc", "n" to disc), Modifier.padding(top = 18.dp, bottom = 4.dp)) }
            items(list, { it.index }) { (i, x) -> TrackRow(x, x.trackPosition ?: (i + 1)) { if (app.player.track?.id == x.id && app.player.isSource(from)) app.player.toggle() else app.player.play(d.tracks, from, i) } }
        }
        item {
            Column(Modifier.padding(horizontal = pad, vertical = 24.dp), Arrangement.spacedBy(4.dp)) {
                a.releaseDate?.let(Format::date)?.toLocalDate()?.let { Note(t(if (it > LocalDate.now()) "pages.album._id.upcoming" else "pages.album._id.released", "date" to Format.day(it))) }
                d.label?.let { Note("℗ $it", lines = 2) }
                if (d.genres.isNotEmpty()) Note(d.genres.joinToString { genre(it) }, lines = 2)
            }
        }
    }
}

@Composable fun ArtistScreen(id: String) = RemoteView<ArtistDetail>("/api/artists/$id") { d, _ ->
    val a = d.artist
    val from = PlayFrom(ContextType.Artist, a.id, a.name)
    val followed = app.library.isOn(Kind.artist, a.id, a.followed)
    val context = LocalContext.current
    var all by remember(id) { mutableStateOf(false) }
    val about = remote<ArtistAbout>("/api/artists/$id/about").value
    Page(t("pages.artist._id.title")) {
        item {
            Column(Modifier.fillMaxWidth().padding(horizontal = pad).padding(bottom = 10.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) {
                Cover(a.image, size = if (LocalWide.current) 210.dp else 180.dp, round = true, icon = Ph.User)
                Label(a.name, 34, Bold, lines = 2, align = TextAlign.Center, modifier = Modifier.header())
                Row(Modifier.widthIn(max = 480.dp).fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
                    val mine = app.player.isSource(from)
                    val playing = mine && app.player.isPlaying
                    SolidButton(t(if (playing) "common.pause" else "common.play"), Modifier.weight(1f), if (playing) Ph.PauseFill else Ph.PlayFill, enabled = d.topTracks.isNotEmpty(), wide = false) { if (mine) app.player.toggle() else app.player.play(d.topTracks, from) }
                    SoftButton(t(if (followed) "pages.artist._id.following" else "pages.artist._id.follow"), Modifier.weight(1f), if (followed) Ph.Check else Ph.Plus, height = 52.dp) { app.library.mark(Kind.artist, a.id, a.name, !followed) }
                    RoundButton(Ph.DotsThreeVertical, t("common.more")) {
                        app.router.sheet = Sheet.Items(a.name) {
                            val pinned = app.library.pin(Kind.artist, a.id) != null
                            MenuRow(Ph.Shuffle, t("common.shuffle")) { app.player.play(d.topTracks, from, shuffle = true) }
                            MenuRow(Ph.Broadcast, t("home.waveByArtist")) { app.player.startWave(seed = obj("type" to "artist", "id" to a.id), title = a.name) }
                            if (followed) MenuRow(if (pinned) Ph.Trash else Ph.ArrowCircleDown, t(if (pinned) "offline.remove" else "offline.downloadAll")) { app.library.pin(Kind.artist, a.id, !pinned) }
                            MenuRow(Ph.ShareNetwork, t("share.action")) { shareLink(context, "/artist/${a.id}") }
                        }
                    }
                }
            }
        }
        if (d.topTracks.isNotEmpty()) {
            item { Section(t("pages.artist._id.popular"), Modifier.padding(top = 14.dp)) }
            tracks(d.topTracks.take(if (all) 10 else 5), from)
            if (d.topTracks.size > 5) item { TextButton(t(if (all) "pages.artist._id.less" else "pages.artist._id.more"), Modifier.padding(start = pad - 12.dp)) { all = !all } }
        }
        d.upcoming?.takeIf { it.isNotEmpty() }?.let { soon -> item { Shelf(t("pages.artist._id.soon"), soon) { x, size -> UpcomingCard(x, size) } } }
        shelf("albumsTitle", d.releases.albums)
        shelf("epsTitle", (d.releases.eps + d.releases.singles).sortedByDescending { it.releaseDate.orEmpty() })
        shelf("compilationsTitle", d.releases.compilations)
        about?.takeIf { it.summary.isNotEmpty() }?.let { x ->
            item {
                var open by remember { mutableStateOf(false) }
                Section(t("components.music.ArtistAbout.title"), Modifier.padding(top = 20.dp))
                Label(x.summary, 15, color = Ink.text2, lines = if (open) 80 else 4, modifier = Modifier.widthIn(max = 760.dp).clickable { open = !open }.padding(horizontal = pad))
                Note((listOfNotNull(x.origin) + x.genres.map(::genre)).joinToString(" · "), Modifier.padding(horizontal = pad, vertical = 8.dp), lines = 2)
            }
        }
        if (d.related.isNotEmpty()) item { Shelf(t("pages.artist._id.related"), d.related) { x, _ -> ArtistCard(x, if (LocalWide.current) 148.dp else 120.dp) } }
    }
}
private fun LazyListScope.shelf(key: String, albums: List<AlbumSummary>) { if (albums.isNotEmpty()) item { Shelf(t("pages.artist._id.kinds.$key"), albums) { x, size -> AlbumCard(x, size, x.year.orEmpty()) } } }

/** «Скоро выйдет»: предзаказ одним нажатием. */
@Composable fun UpcomingCard(x: UpcomingRelease, size: Dp? = null) = Column(Modifier.then(if (size != null) Modifier.width(size) else Modifier), Arrangement.spacedBy(8.dp)) {
    var on by remember(x) { mutableStateOf(x.presaved) }
    AlbumCard(x.album, size, x.album.releaseDate?.let(Format::date)?.toLocalDate()?.let(Format::day))
    SoftButton(t(if (on) "components.music.UpcomingRelease.saved" else "components.music.UpcomingRelease.save"), icon = if (on) Ph.Check else Ph.Bell) {
        on = !on
        val now = on
        app.core.scope.launchOr({ on = !now }) { app.core.run(if (now) "PUT" else "DELETE", "/api/library/presaves/${x.album.id}") }
    }
}
@Composable fun UpcomingScreen() = RemoteView<UpcomingList>("/api/library/upcoming") { d, _ ->
    Page(t("pages.library.soon")) { if (d.items.isEmpty()) item { EmptyState(Ph.CalendarBlank, t("pages.library.soon")) } else grid(d.items) { UpcomingCard(it) } }
}

@Composable fun LikedScreen() {
    val r = remember { app.core }
    var tracks by remember { mutableStateOf(emptyList<Track>()) }
    var loaded by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<CoreError?>(null) }
    var query by remember { mutableStateOf("") }
    val context = LocalContext.current
    suspend fun load() {
        val all = mutableListOf<Track>()
        var cursor: String? = null
        try {
            do {
                val p = r.get<LikedTrackPage>("/api/library/tracks?limit=200" + cursor?.let { "&cursor=${it.query}" }.orEmpty())
                all += p.items.map { it.track }; cursor = p.nextCursor
                // Первая страница — сразу на экран, остальные догоняют
                if (tracks.size < all.size) tracks = all.toList()
            } while (cursor != null)
            tracks = all; loaded = true; error = null
        } catch (e: CoreError) { error = e }
    }
    LaunchedEffect(app.library.version) { load() }
    val title = t("pages.liked.title")
    val shown = remember(tracks, query) { if (query.isBlank()) tracks else plain(query).let { q -> tracks.filter { q in plain("${it.fullTitle} ${it.artistLine} ${it.album?.title.orEmpty()}") } } }
    val from = PlayFrom(id = "liked", title = title)
    Pull(::load) {
        Page(title) {
            if (tracks.isEmpty()) { item { Fill { error?.let { ErrorView(it, ::load) } ?: if (loaded) EmptyState(Ph.Heart, t("pages.liked.empty"), t("pages.liked.emptyText")) else Spinner() } }; return@Page }
            item {
                CollectionHeader(title, "${Format.count(app.library.likedCount ?: tracks.size, "track")} · ${Format.length(tracks.sumOf { it.durationMs })}", from, shown, Kind.liked to "liked",
                    menu = { app.router.sheet = Sheet.Items(title) { ExportRows("/api/export/liked", title, context) } }) { LikedCover(it, 16.dp) }
                SearchField(query, t("pages.liked.filter"), Modifier.padding(horizontal = pad).padding(bottom = 8.dp)) { query = it }
            }
            if (shown.isEmpty()) item { EmptyState(Ph.MagnifyingGlass, t("pages.liked.nothing"), t("pages.liked.nothingText", "q" to query)) }
            tracks(shown, from)
        }
    }
}

@Composable fun ChartScreen(id: String) = RemoteView<ChartDetail>("/api/charts/$id") { d, _ ->
    var all by remember { mutableStateOf(false) }
    Page(d.chart.name) {
        val from = PlayFrom(ContextType.Search, "chart:$id", d.chart.name)
        if (d.tracks.isEmpty()) item { EmptyState(Ph.ChartBar, t("charts.empty")) }
        itemsIndexed(d.tracks.take(if (all) 200 else 20)) { i, x -> TrackRow(x, i + 1) { app.player.play(d.tracks, from, i) } }
        if (!all && d.tracks.size > 20) item { SoftButton(t("charts.more", "n" to d.tracks.size), Modifier.padding(horizontal = pad, vertical = 12.dp)) { all = true } }
        if (d.albums.isNotEmpty()) item { Shelf(t("charts.albums"), d.albums) { x, size -> AlbumCard(x, size) } }
        if (d.artists.isNotEmpty()) item { Shelf(t("charts.artists"), d.artists) { x, _ -> ArtistCard(x, if (LocalWide.current) 148.dp else 120.dp) } }
    }
}
val ChartSummary.name get() = "charts.name.$id".let { if (Words.has(it)) t(it) else title }

/** Содержимое посередине пустого экрана. */
@Composable fun Fill(content: @Composable () -> Unit) = Box(Modifier.fillMaxWidth().heightIn(min = 320.dp), Alignment.Center) { content() }

/** Выгрузка: файл качает ядро, дальше — системное «Поделиться». */
@Composable fun ExportRows(path: String, name: String, context: android.content.Context) = listOf("csv" to "csvHint", "m3u8" to "m3u8Hint", "json" to "jsonHint").forEach { (f, hint) ->
    MenuRow(Ph.FileArrowDown, "${t("export.action")} · ${f.uppercase()}", t("export.$hint")) { export(context, "$path?format=$f", "$name.$f") }
}
fun export(context: android.content.Context, path: String, name: String) {
    app.core.scope.launchOr({ app.show(if ((it as? CoreError)?.status == 429) "export.busy" else "export.failed", error = true) }) {
        app.show("export.started")
        val file = shareFile(context, name)
        app.core.data("download", obj("path" to path, "to" to file.path))
        share(context, file)
    }
}
