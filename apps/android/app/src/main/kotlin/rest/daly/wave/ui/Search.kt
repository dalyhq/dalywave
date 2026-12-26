package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.query
import rest.daly.wave.core.t

private enum class What { all, tracks, albums, artists, lyrics, sound }

/** Поле поиска: 56 высотой на своей вкладке, 44 — внутри экранов. */
@Composable fun SearchField(value: String, hint: String, modifier: Modifier = Modifier, height: Dp = 46.dp, back: (() -> Unit)? = null, focus: FocusRequester? = null, change: (String) -> Unit) {
    val keys = LocalFocusManager.current
    Row(modifier.fillMaxWidth().heightIn(height).clip(RoundedCornerShape(28.dp)).background(ink(0xFF1B1E26, 0xFFECEDF0)).padding(start = if (back != null) 4.dp else 18.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (back != null) IconButton(Ph.CaretLeft, t("nav.back"), 22.dp, onClick = back) else { Glyph(Ph.MagnifyingGlass, 20.dp, Ink.text3); Spacer(Modifier.width(10.dp)) }
        BasicTextField(
            value, change, Modifier.weight(1f).then(if (focus != null) Modifier.focusRequester(focus) else Modifier).semantics { contentDescription = hint }, textStyle = TextStyle(Ink.text1, 16.sp, fontFamily = Onest), cursorBrush = SolidColor(accent()), singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions { keys.clearFocus() },
        ) { inner -> Box(contentAlignment = Alignment.CenterStart) { if (value.isEmpty()) Label(hint, 16, color = Ink.text3, modifier = Modifier.silent()); inner() } }
        if (value.isNotEmpty()) IconButton(Ph.X, t("pages.describe.clear"), 20.dp) { change("") }
    }
}

@Composable fun SearchScreen() {
    val router = app.router
    val q = router.query.trim()
    var what by rememberSaveable { mutableStateOf(What.all) }
    /** Искать только у себя: без каталога «везде» и «в медиатеке» — одно и то же, и выбора нет. */
    var mine by rememberSaveable { mutableStateOf(false) }
    var found by remember { mutableStateOf<SearchResults?>(null) }
    var lyrics by remember { mutableStateOf<List<LyricsHit>?>(null) }
    var sound by remember { mutableStateOf<SoundSearchResults?>(null) }
    var asked by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<CoreError?>(null) }
    val focus = remember { FocusRequester() }
    val keys = LocalFocusManager.current
    LaunchedEffect(router.focusSearch) { if (router.focusSearch > 0) focus.requestFocus() }
    suspend fun search() {
        if (q.isEmpty()) { found = null; lyrics = null; sound = null; asked = ""; error = null; return }
        try {
            when (what) {
                What.lyrics -> lyrics = app.core.get<LyricsSearchResults>("/api/lyrics/search?q=${q.query}&limit=30").items
                What.sound -> sound = app.core.api("POST", "/api/search/sound", obj("text" to q, "limit" to 24))
                else -> found = app.core.get("/api/search?q=${q.query}&limit=${if (what == What.all) 24 else 50}" + if (mine) "&scope=library" else "")
            }
            asked = q; error = null
        } catch (e: CoreError) { error = e }
    }
    LaunchedEffect(q, what, mine) { if (q.isNotEmpty() && q != asked) delay(220); search() }
    val start = searchStart { mine = false; router.query = it }
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        SearchField(router.query, t("search.placeholder"), Modifier.padding(horizontal = pad).padding(top = 6.dp, bottom = 4.dp).widthIn(max = 620.dp), 56.dp, if (q.isEmpty()) null else ({ router.query = ""; keys.clearFocus() }), focus) {
            // Вставили ссылку из другого сервиса — найти эту песню, а не слова из адреса
            val link = Regex("""^\s*(https?://\S+)\s*$""").find(it)
            if (link != null) { router.query = ""; app.share(link.groupValues[1]) } else router.query = it
        }
        fun own(on: Boolean) { mine = on; found = null; if (on && (what == What.lyrics || what == What.sound)) what = What.all }
        val tabs = listOf(What.all to "components.search.Filters.type.all", What.tracks to "components.search.Filters.type.tracks", What.albums to "components.search.Filters.type.albums", What.artists to "components.search.Filters.type.artists", What.lyrics to "components.search.Filters.type.lyrics", What.sound to "components.search.Filters.type.sound")
        val chip = @Composable { if (app.config?.deezer == true) Box(Modifier.padding(start = 6.dp)) { Choice(t("components.search.Filters.library"), mine, if (mine) Ph.Check else Ph.Books) { own(!mine) } } }
        // Слова песен и звучание ищутся по всему сразу
        if (q.isNotEmpty()) TextTabs(tabs.filter { !mine || it.first != What.lyrics && it.first != What.sound }.map { it.first to t(it.second) }, what, lead = chip) { what = it }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = inset(top = 6.dp, bottom = LocalBottom.current + 24.dp)) {
            if (q.isEmpty()) { start(); return@LazyColumn }
            val from = PlayFrom(ContextType.Search, q, title = t("pages.search.resultsFor", "q" to q))
            fun nothing(title: String, text: String? = null) = item { EmptyState(Ph.MagnifyingGlass, if (mine) t("pages.search.nothingMine") else title, text) { if (mine) SoftButton(t("pages.search.searchEverywhere")) { own(false) } } }
            fun none(empty: Boolean, key: String) { if (empty && asked == q) nothing(t("pages.search.noneOf.$key")) }
            val f = found
            error?.let { item { Fill { ErrorView(it, ::search) } }; return@LazyColumn }
            if (when (what) { What.lyrics -> lyrics == null; What.sound -> sound == null; else -> f == null }) { item { Fill { Spinner() } }; return@LazyColumn }
            when (what) {
                What.all -> if (!everything(f!!, q, mine, from) { what = it } && asked == q) nothing(t("pages.search.nothing"), t("pages.search.nothingFor", "q" to q))
                What.tracks -> { tracks(f!!.tracks, from); none(f.tracks.isEmpty(), "tracks") }
                What.albums -> { items(f!!.albums, { it.id }) { AlbumLine(it, it.kindLine) }; none(f.albums.isEmpty(), "albums") }
                What.artists -> { items(f!!.artists, { it.id }) { ArtistLine(it) }; none(f.artists.isEmpty(), "artists") }
                What.lyrics -> { val hits = lyrics!!; tracks(hits.map { it.track }, from, subtitle = { "«${hits[it].line}»" }); none(hits.isEmpty(), "tracks") }
                What.sound -> sound!!.let { s ->
                    val ctx = PlayFrom(ContextType.Search, q, title = t("components.search.SoundResults.ctx", "q" to q))
                    if (s.catalog.isNotEmpty()) { item { Section(t("components.search.SoundResults.catalog")) }; tracks(s.catalog, ctx, "c") }
                    if (s.library.isNotEmpty()) { item { Section(t("components.search.SoundResults.library"), Modifier.padding(top = 14.dp)) }; tracks(s.library, ctx, "l") }
                    if (s.catalog.isEmpty() && s.library.isEmpty() && asked == q) item { EmptyState(Ph.Waveform, t("components.search.SoundResults.none"), t("components.search.SoundResults.noneText")) }
                }
            }
        }
    }
}

/** Всё сразу; нашлось ли хоть что-то. */
private fun LazyListScope.everything(f: SearchResults, q: String, mine: Boolean, from: PlayFrom, open: (What) -> Unit): Boolean {
    val key = plain(q)
    val playlists = app.library.playlists.items.filter { key.isNotEmpty() && key in plain(it.name) }
    f.suggestion?.let { hint ->
        item { Box(Modifier.fillMaxWidth().tap { app.router.query = hint }.heightIn(44.dp).padding(horizontal = pad), Alignment.CenterStart) { val dim = Ink.text3; Label(buildAnnotatedString { withStyle(SpanStyle(dim)) { append(t("pages.search.didYouMean") + " ") }; append(hint) }, 15) } }
    }
    // Что искали: слово сервера, потом точное совпадение имени или альбома
    val artist = f.artists.find { it.id == f.top?.id } ?: f.artists.find { plain(it.name) == key }.takeIf { f.albums.none { a -> a.id == f.top?.id } }
    val album = if (artist != null) null else f.albums.find { it.id == f.top?.id } ?: f.albums.find { plain(it.title) == key }
    if (artist != null) item {
        val on = app.library.isOn(Kind.artist, artist.id, artist.followed)
        Best(artist.name, t("record.artist") + if (on) " · ${t("pages.artist._id.following").lowercase()}" else "", "artist", artist.id, Route.Artist(artist.id)) { Cover(artist.image, size = 72.dp, round = true, icon = Ph.User) }
    } else if (album != null) item { Best(album.title, album.kindLine, "album", album.id, Route.Album(album.id)) { Cover(album.image, size = 72.dp) } }
    tracks(f.tracks.take(6), from)
    if (f.albums.isNotEmpty()) item { Shelf(t("components.search.Filters.type.albums"), f.albums, { open(What.albums) }) { x, size -> AlbumCard(x, size) } }
    if (f.artists.size > 1) item { Shelf(t("pages.search.artists"), f.artists, { open(What.artists) }) { x, _ -> ArtistCard(x, if (LocalWide.current) 148.dp else 120.dp) } }
    if (playlists.isNotEmpty()) { item { Section(t("pages.search.playlists"), Modifier.padding(top = 20.dp)) }; items(playlists, { it.id }) { PlaylistLine(it) } }
    if (' ' in q && !mine) item { Line(t("components.search.DescribeRow.build"), modifier = Modifier.padding(top = 10.dp), onClick = { app.router.go(Route.Describe(q)) }) { Tile(Ph.Sparkle) } }
    return f.tracks.isNotEmpty() || f.albums.isNotEmpty() || f.artists.isNotEmpty() || playlists.isNotEmpty()
}
/** Лучшее совпадение по макету: крупная картинка, имя и кнопка «играть». */
@Composable private fun Best(title: String, subtitle: String, kind: String, id: String, route: Route, art: @Composable () -> Unit) =
    Row(Modifier.fillMaxWidth().tap { keep(app.router.query); app.router.go(route) }.heightIn(96.dp).padding(horizontal = pad), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        art()
        Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) { Label(title, 19, SemiBold); Note(subtitle) }
        val mine = app.player.now.context?.let { it.type.raw == kind && it.id == id } == true
        PlayButton(mine && app.player.isPlaying, width = 44.dp, height = 44.dp, radius = 16.dp, icon = 20.dp) { keep(app.router.query); if (mine) app.player.toggle() else app.core.scope.launchOr({ app.show("common.loadFailed", error = true) }) { app.perform(kind, id) } }
    }
/** Что искали недавно — только на этом устройстве. */
private fun keep(q: String) { val s = q.trim(); if (s.length > 1) Prefs.searches = (listOf(s) + Prefs.searches.filter { plain(it) != plain(s) }).take(12) }

/** Поиск, пока ничего не ввели: недавнее, «Открытия», чарты и свои артисты. */
@Composable private fun searchStart(genre: (String) -> Unit): LazyListScope.() -> Unit {
    val charts = remote<ChartList>("/api/charts").value?.items.orEmpty()
    val artists = remote<FollowedArtistPage>("/api/library/artists?limit=20", app.library.version).value?.items.orEmpty().map { it.artist }
    return {
        if (Prefs.searches.isNotEmpty()) {
            item { Row(verticalAlignment = Alignment.CenterVertically) { Section(t("components.search.Recent.title"), Modifier.weight(1f)); TextButton(t("components.search.Recent.clear"), Modifier.padding(end = pad - 12.dp), Ink.text3) { Prefs.searches = emptyList() } } }
            items(Prefs.searches.take(5)) { q ->
                Row(Modifier.fillMaxWidth().tap { app.router.query = q }.heightIn(48.dp).padding(start = pad, end = pad - 12.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                    Glyph(Ph.ClockCounterClockwise, 20.dp, Ink.text3); Label(q, 16, modifier = Modifier.weight(1f)); IconButton(Ph.X, t("components.search.Recent.remove"), 16.dp, tint = Ink.text3) { Prefs.searches -= q }
                }
            }
        }
        item { Line(t("components.music.DiscoverTile.title"), t("components.music.DiscoverTile.sub"), Modifier.padding(top = 6.dp), onClick = { app.router.go(Route.Discover) }) { Tile(Ph.Cards) } }
        if (charts.isNotEmpty()) item { Shelf(t("charts.title"), charts) { c, size -> Card(c.name, t("charts.kicker"), size, onClick = { app.router.go(Route.Chart(c.id)) }) { Cover(c.image, size = size) } } }
        item { Browse(genre) }
        if (artists.isNotEmpty()) item { Shelf(t("pages.search.yourArtists"), artists) { x, _ -> ArtistCard(x, if (LocalWide.current) 148.dp else 120.dp) } }
    }
}
