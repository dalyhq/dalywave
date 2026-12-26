package rest.daly.wave.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.TimeZone
import kotlin.math.roundToInt

// Мои экраны: история, вкус, уведомления.

@Composable fun HistoryScreen() {
    var items by remember { mutableStateOf(emptyList<HistoryItem>()) }
    var cursor by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<CoreError?>(null) }
    var query by remember { mutableStateOf("") }
    var until by remember { mutableStateOf<LocalDate?>(null) }
    val days = remote<HistoryDays>("/api/me/history/days?offsetMin=${TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000}").value?.days
    // «По день» включает и сам день
    fun path(c: String?) = "/api/me/history?limit=50" + (if (query.isBlank()) "" else "&q=${query.trim().query}") + until?.plusDays(1)?.atStartOfDay(ZoneId.systemDefault())?.format(DateTimeFormatter.ISO_OFFSET_DATE_TIME)?.let { "&before=${it.query}" }.orEmpty() + c?.let { "&cursor=${it.query}" }.orEmpty()
    suspend fun load() { try { app.core.get<HistoryPage>(path(null)).let { items = it.items; cursor = it.nextCursor; error = null } } catch (e: CoreError) { error = e }; loaded = true }
    LaunchedEffect(query, until) { if (loaded) delay(250); load() }
    fun hide(x: HistoryItem) { val was = items; items = items - x; app.core.scope.launchOr({ items = was; app.show("pages.history.hideFailed", error = true) }) { app.core.run("DELETE", "/api/me/history/${x.id}"); app.show("pages.history.hidden") } }
    fun menu() {
        app.router.sheet = Sheet.Items(t("pages.history.title")) {
            MenuRow(Ph.CalendarBlank, t("pages.history.jump"), close = false) { app.router.sheet = Sheet.Items(t("pages.history.jump")) { DayPicker(days.orEmpty()) { until = it } } }
            MenuRow(Ph.Trash, t("pages.history.clear"), tint = Ink.danger) {
                app.router.ask = Ask(t("pages.history.clearTitle"), t("pages.history.clearText"), t("pages.history.clear"), true) { launch("pages.history.clearFailed") { app.core.run("DELETE", "/api/me/history"); items = emptyList(); cursor = null; app.show("pages.history.cleared") } }
            }
        }
    }
    Pull(::load) {
        Page(t("pages.history.title"), actions = { if (items.isNotEmpty() || until != null) IconButton(Ph.DotsThreeVertical, t("common.more"), onClick = ::menu) }) {
            if (loaded && items.isEmpty() && query.isBlank() && until == null && error == null) { item { EmptyState(Ph.ClockCounterClockwise, t("pages.history.empty"), t("pages.history.emptyText")) { SoftButton(t("wave.title")) { app.player.startWave() } } }; return@Page }
            item {
                SearchField(query, t("pages.history.search"), Modifier.padding(horizontal = pad)) { query = it }
                until?.let { d -> SoftButton(t("pages.history.until", "day" to Format.day(d)), Modifier.padding(start = pad, top = 10.dp), Ph.X) { until = null } }
            }
            if (items.isEmpty()) item { Fill { error?.let { ErrorView(it, ::load) } ?: if (loaded) EmptyState(Ph.MagnifyingGlass, t("pages.history.nothing"), t("pages.history.nothingFor", "q" to query).takeIf { query.isNotBlank() }) else Spinner() } }
            items.groupBy { Format.date(it.startedAt)?.toLocalDate() ?: LocalDate.now() }.forEach { (day, list) ->
                item("d$day") { Section(when (day) { LocalDate.now() -> t("pages.history.today"); LocalDate.now().minusDays(1) -> t("pages.history.yesterday"); else -> Format.day(day) }, Modifier.padding(top = 18.dp)) }
                itemsIndexed(list, { _, x -> x.id }) { i, x ->
                    TrackRow(x.track, subtitle = listOfNotNull(x.track.artistLine, x.contextTitle?.takeIf { it.isNotEmpty() }?.let { t("pages.history.ctx.from", "title" to it) }).joinToString(" · "), menu = Sheet.Menu(x.track) { MenuRow(Ph.EyeSlash, t("pages.history.hide")) { hide(x) } }) { app.player.play(list.map { it.track }, PlayFrom(id = "history", title = t("pages.history.title")), i) }
                }
            }
            cursor?.let { c -> item("more$c") { LaunchedEffect(c) { runCatching { app.core.get<HistoryPage>(path(c)) }.onSuccess { if (cursor == c) { items = items + it.items; cursor = it.nextCursor } } }; Spinner(Modifier.fillMaxWidth().padding(24.dp).wrapContentWidth()) } }
        }
    }
}
@Composable private fun DayPicker(days: List<HistoryDay>, pick: (LocalDate) -> Unit) {
    val first = days.minOfOrNull { it.day }?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: LocalDate.now().minusYears(5)
    val state = rememberDatePickerState(LocalDate.now().toEpochDay() * 86_400_000, yearRange = first.year..LocalDate.now().year, selectableDates = object : SelectableDates {
        override fun isSelectableDate(utcTimeMillis: Long) = Instant.ofEpochMilli(utcTimeMillis).atZone(ZoneOffset.UTC).toLocalDate().let { it >= first && it <= LocalDate.now() }
    })
    DatePicker(state, title = null, headline = null, showModeToggle = false, colors = DatePickerDefaults.colors(containerColor = Color.Transparent))
    SolidButton(t("pages.history.jump"), Modifier.padding(horizontal = 24.dp)) { state.selectedDateMillis?.let { pick(LocalDate.ofEpochDay(it / 86_400_000)) }; app.router.sheet = null }
}

private val tones = listOf(0xFF8B7BFF, 0xFFFF6F9C, 0xFFFFB057, 0xFF4FC3B0, 0xFF5AA7FF, 0xFFC98BFF).map { Color(it) }

@Composable fun TasteScreen() {
    var version by remember { mutableIntStateOf(0) }
    val refused = remote<BlockedList>("/api/library/blocked", version)
    fun run(method: String, path: String, body: JsonElement = JsonNull, done: String, vararg args: Pair<String, Any?>) = launch("pages.taste.failed") { app.core.run(method, path, body); version++; app.show(done, *args) }
    RemoteView<TasteOverview>("/api/taste", version) { o, _ ->
        Page(t("pages.taste.title")) {
            if (o.facets.isEmpty()) item { EmptyState(Ph.Waveform, t("pages.taste.emptyTitle"), t("pages.taste.emptyText")) }
            else item {
                Row(Modifier.fillMaxWidth().padding(horizontal = pad).padding(top = 8.dp, bottom = 14.dp).height(12.dp), Arrangement.spacedBy(3.dp)) {
                    o.facets.forEachIndexed { i, f -> Box(Modifier.weight(f.share.toFloat().coerceAtLeast(0.01f)).fillMaxHeight().clip(RoundedCornerShape(3.dp)).background(tones[i % tones.size].copy(alpha = 1 - f.damped.toFloat() * 0.7f))) }
                }
            }
            itemsIndexed(o.facets, { _, f -> f.id }) { i, f ->
                Line(f.label, f.artists.take(3).joinToString { it.name }, Modifier.alpha(if (f.damperId == null) 1f else 0.55f), trailing = {
                    Label("${(f.share * 100).roundToInt()}%", 15, Medium, Ink.text2)
                    IconButton(Ph.DotsThreeVertical, t("common.more"), 20.dp, 36.dp, Ink.text3) {
                        app.router.sheet = Sheet.Items(f.label) {
                            f.examples.firstOrNull()?.let { x -> MenuRow(Ph.Play, t("components.taste.FacetCard.listen")) { app.player.startWave(seed = obj("type" to "track", "id" to x.id), title = f.label) } }
                            f.damperId?.let { d -> MenuRow(Ph.ArrowCounterClockwise, t("components.taste.FacetCard.undo")) { run("DELETE", "/api/taste/dampers/$d", done = "pages.taste.undoDone") } }
                                ?: MenuRow(Ph.MinusCircle, t("components.taste.FacetCard.lessBtn")) { run("POST", "/api/taste/facets/${f.id}/less", done = "pages.taste.lessDone", args = arrayOf("label" to f.label)) }
                        }
                    }
                }) {
                    Box(contentAlignment = Alignment.BottomEnd) { Cover(f.examples.firstOrNull()?.album?.image, size = 56.dp); Box(Modifier.offset(3.dp, 3.dp).size(15.dp).clip(CircleShape).background(Ink.ink1).padding(2.5.dp).clip(CircleShape).background(tones[i % tones.size])) }
                }
            }
            month(o.stats)
            item { Section(t("pages.taste.blocked"), Modifier.padding(top = 24.dp)) }
            val list = refused.value?.items.orEmpty()
            if (list.isEmpty()) item { Note(t("pages.taste.blockedEmpty"), Modifier.padding(horizontal = pad), lines = 3) }
            items(list, { "${it.kind}${it.id}" }) { b ->
                val name = b.track?.title ?: b.artist?.name.orEmpty()
                Line(name, b.track?.artistLine ?: t("pages.taste.artist"), height = 60.dp, trailing = { IconButton(Ph.X, t("pages.taste.unblock"), 18.dp, tint = Ink.text3) { run("DELETE", "/api/library/blocked/${b.kind.raw}/${b.id}", done = "pages.taste.unblocked", args = arrayOf("name" to name)) } }) { Cover(b.track?.album?.image ?: b.artist?.image, size = 44.dp, radius = 8.dp, round = b.kind == BlockedKind.Artist) }
            }
            item { TextButton(t("pages.taste.reset"), Modifier.padding(start = pad - 12.dp, top = 16.dp), Ink.danger) { app.router.ask = Ask(t("pages.taste.resetSure"), t("pages.taste.resetDesc"), t("pages.taste.resetBtn"), true) { run("POST", "/api/taste/reset", obj("confirm" to true), "pages.taste.resetDone") } } }
        }
    }
}
private fun LazyListScope.month(s: ListeningStats) {
    if (s.plays == 0) { item { Note(t("pages.taste.noPlays"), Modifier.padding(horizontal = pad, vertical = 20.dp)) }; return }
    item {
        Column(Modifier.padding(horizontal = pad).padding(top = 28.dp), Arrangement.spacedBy(2.dp)) {
            val name = (Format.date(s.since)?.plusDays(2) ?: java.time.ZonedDateTime.now()).month.getDisplayName(TextStyle.FULL_STANDALONE, Words.locale)
            Label(name.replaceFirstChar { it.uppercase(Words.locale) }, 20, SemiBold, modifier = Modifier.header())
            Label("${s.minutes / 60} ${t("pages.taste.h")} ${s.minutes % 60} ${t("pages.taste.min")}", 38, Bold); Note("${Format.count(s.tracks, "track")} · ${Format.count(s.artists, "artist")}")
        }
    }
    if (s.topArtists.isNotEmpty()) item { Shelf(t("pages.taste.topArtists"), s.topArtists) { x, _ -> ArtistCard(x.artist, if (LocalWide.current) 148.dp else 120.dp) } }
    if (s.topGenres.isNotEmpty()) {
        item { Section(t("pages.taste.topGenres"), Modifier.padding(top = 20.dp)) }
        items(s.topGenres) { g -> Row(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 8.dp)) { Label(genre(g.id).takeIf { it != g.id } ?: g.name, 16, modifier = Modifier.weight(1f)); Label("${(g.share * 100).roundToInt()}%", 15, color = Ink.text3) } }
    }
}

@Composable fun NotificationsScreen() {
    var items by remember { mutableStateOf(emptyList<AppNotification>()) }
    var next by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<CoreError?>(null) }
    val open = remember { mutableStateListOf<String>() }
    suspend fun load() { try { app.core.get<NotificationPage>("/api/notifications?limit=30").let { items = it.items; next = it.next; app.unread = it.unread; error = null } } catch (e: CoreError) { error = e }; loaded = true }
    fun read(ids: List<String>?) {
        val now = Instant.now().toString()
        items = items.map { if (it.readAt == null && ids?.contains(it.id) != false) it.copy(readAt = now) else it }
        app.core.scope.launchOr({ app.show("notify.readFailed", error = true); launch(null) { load() } }) { app.unread = app.core.api<NotificationsRead>("POST", "/api/notifications/read", obj("ids" to ids)).unread }
    }
    LaunchedEffect(Unit) { load(); app.live.collect { if (it is ServerEvent.NotificationNew) load() } }
    Pull(::load) {
        Page(t("notify.title"), actions = {
            if (app.unread > 0) IconButton(Ph.Checks, t("notify.readAll")) { read(null) }
            if (!app.isDemo) IconButton(Ph.SlidersHorizontal, t("notify.kinds")) { app.router.go(Route.Settings(SettingsPage.notifications)) }
        }) {
            if (items.isEmpty()) item { Fill { error?.let { ErrorView(it, ::load) } ?: if (loaded) EmptyState(Ph.Bell, t("notify.empty"), t("notify.emptyText")) else Spinner() } }
            items(items, { it.id }) { n ->
                val unread = t("notify.unread", "n" to 1)
                Row(Modifier.fillMaxWidth().tap {
                    if (n.readAt == null) read(listOf(n.id))
                    if (n.items.size > 1) { if (!open.remove(n.id)) open += n.id } else n.link?.takeIf { it.startsWith("/") }?.let(app.router::open)
                }.padding(horizontal = pad, vertical = 10.dp), Arrangement.spacedBy(14.dp)) {
                    Picture(n.image, 48, when (n.kind) { NotificationKind.Release -> Ph.Sparkle; NotificationKind.Import -> Ph.DownloadSimple; NotificationKind.Rewind -> Ph.Gift; NotificationKind.Friends -> Ph.Users; NotificationKind.SharedPlaylist -> Ph.Playlist; NotificationKind.Review -> Ph.Warning; NotificationKind.Sources -> Ph.Broadcast; else -> Ph.Bell })
                    Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) { Label(n.title, 15, Medium, lines = 2); if (n.body.isNotEmpty()) Label(n.body, 14, color = Ink.text2, lines = 2); Note(Format.ago(n.createdAt)) }
                    if (n.readAt == null) Box(Modifier.padding(top = 6.dp).size(8.dp).clip(CircleShape).background(accent()).semantics { contentDescription = unread })
                }
                AnimatedVisibility(n.id in open) {
                    Column { n.items.forEach { x -> Row(Modifier.fillMaxWidth().tap { x.link?.let(app.router::open) }.padding(start = pad + 62.dp, end = pad).padding(vertical = 5.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Picture(x.image, 40, Ph.MusicNote); Column { Label(x.title, 15); x.subtitle?.let { Note(it) } } } } }
                }
            }
            next?.let { c -> item("more$c") { LaunchedEffect(c) { runCatching { app.core.get<NotificationPage>("/api/notifications?limit=30&before=${c.query}") }.onSuccess { if (next == c) { items = items + it.items; next = it.next } } }; Spinner(Modifier.fillMaxWidth().padding(24.dp).wrapContentWidth()) } }
        }
    }
}
@Composable private fun Picture(url: String?, size: Int, icon: Ph) = Box(Modifier.size(size.dp).clip(RoundedCornerShape(10.dp)).background(Ink.fill2), Alignment.Center) { if (url != null) RemoteImage(app.url(url), Modifier.fillMaxSize()) else Glyph(icon, 22.dp, Ink.text2) }
