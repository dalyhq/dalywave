package rest.daly.wave.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import rest.daly.wave.BuildConfig
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import kotlin.math.roundToInt

// Окна про один трек: кто его сделал, почему он, что с ним не так, чужая ссылка, код для сайта.

@Composable fun CreditsSheet(track: Track) { MenuHead(track.fullTitle, track.artistLine) { Cover(track.album?.image, size = 60.dp) }; TrackAbout(track) }

/** Длительность, темп, авторы и лейбл: окном, а в плеере шире телефона — отдельной вкладкой. */
@Composable fun TrackAbout(track: Track) {
    var credits by remember(track.id) { mutableStateOf<TrackCredits?>(null) }
    var bpm by remember(track.id) { mutableStateOf<Double?>(null) }
    LaunchedEffect(track.id) {
        bpm = runCatching { app.core.call<TrackAnalysis?>("analysis", obj("trackId" to track.id)) }.getOrNull()?.bpm
        // Авторов сервер ищет сам: пока ищет — переспросим
        repeat(4) {
            runCatching { app.core.get<TrackCredits>("/api/tracks/${track.id}/credits") }.onSuccess { credits = it }
            if (credits?.resolving != true) return@LaunchedEffect
            delay(5000)
        }
    }
    Column(Modifier.padding(horizontal = 24.dp, vertical = 8.dp), Arrangement.spacedBy(2.dp)) {
        Fact(t("about.duration"), Format.clock(track.durationMs))
        track.trackPosition?.let { Fact(t("about.position"), "$it") }
        bpm?.let { Fact(t("about.tempo"), "${it.roundToInt()} BPM") }
        app.player.now.file?.takeIf { app.player.track?.id == track.id }?.let { f -> f.codec?.let { Fact(t("about.quality"), listOfNotNull(it.uppercase(), f.bitrateKbps?.takeIf { f.lossless != true }?.toString()).joinToString(" ")) } }
        credits?.let { c ->
            (c.writing + c.production).forEach { p -> Fact(p.roles.joinToString { t("components.music.TrackCredits.role.${it.raw}", 1) }, p.name, p.artistId) }
            c.label?.let { Fact(t("components.music.TrackCredits.label"), it) }
            c.year?.let { Fact(t("components.music.TrackCredits.year"), "$it") }
        }
    }
}
@Composable private fun Fact(name: String, value: String, artist: String? = null) = Row(Modifier.fillMaxWidth().then(if (artist != null) Modifier.clip(CircleShape).tap { app.router.go(Route.Artist(artist)) } else Modifier).padding(vertical = 6.dp), Arrangement.spacedBy(20.dp)) {
    Label(name, 15, color = Ink.text3, lines = 2, modifier = Modifier.weight(0.9f)); Label(value, 15, lines = 3, align = TextAlign.End, modifier = Modifier.weight(1.1f))
}

@Composable fun WhySheet(track: Track) {
    var why by remember { mutableStateOf<WhyTrack?>(null) }
    var failed by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { try { why = app.core.get("/api/wave/why?trackId=${track.id}" + app.player.now.wave.session?.let { "&sessionId=${it.query}" }.orEmpty()) } catch (_: CoreError) { failed = true } }
    SheetTitle(t("components.music.WhyTrack.title"))
    MenuHead(track.fullTitle, track.artistLine) { Cover(track.album?.image, size = 56.dp) }
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 6.dp), Arrangement.spacedBy(16.dp)) {
        why?.lines?.forEach { l ->
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Glyph(when (l.kind) { WhyKind.Artist -> Ph.User; WhyKind.Recent -> Ph.ClockCounterClockwise; WhyKind.Facet, WhyKind.Learned -> Ph.Waveform; WhyKind.Familiar -> Ph.Heart; WhyKind.New, WhyKind.Release, WhyKind.Explore -> Ph.Sparkle; WhyKind.Seed -> Ph.Broadcast; else -> Ph.Clock }, 20.dp, accent())
                Label(l.text, 16, lines = 5)
            }
        } ?: if (failed) Label(t("components.music.WhyTrack.failed"), 15, color = Ink.text2, lines = 2) else Spinner(Modifier.align(Alignment.CenterHorizontally).padding(20.dp))
    }
}

@Composable fun ReportSheet(track: Track) {
    var reason by remember { mutableStateOf<WrongRecordingReason?>(null) }
    var comment by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    val key = "components.music.ReportRecording."
    SheetTitle(t(key + "title"), "${track.fullTitle} — ${track.artistLine}")
    listOf(WrongRecordingReason.WrongSong, WrongRecordingReason.WrongVersion, WrongRecordingReason.BadQuality, WrongRecordingReason.Cut).forEach { r -> MenuRow(null, t(key + "reason.${r.raw}"), checked = reason == r, close = false) { reason = r } }
    Column(Modifier.padding(horizontal = 24.dp, vertical = 10.dp), Arrangement.spacedBy(14.dp)) {
        Field(comment, t(key + "comment"), lines = 4) { comment = it }
        SolidButton(t(key + "send"), enabled = reason != null, busy = busy) {
            busy = true
            app.core.scope.launchOr({ busy = false; app.show(key + if ((it as? CoreError)?.status == 409) "notReady" else "failed", error = true) }) {
                app.core.run("POST", "/api/tracks/${track.id}/wrong-recording", obj("reason" to reason, "comment" to comment.trim().take(500).ifEmpty { null }))
                app.router.sheet = null; app.show(key + "thanks")
            }
        }
    }
}

/** «Сообщить о проблеме»: старый сервер и демо такого не умеют — строки в «О приложении» нет. */
@Composable fun ProblemSheet() {
    var text by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    val key = "components.settings.Problem."
    SheetTitle(t(key + "title"))
    Column(Modifier.padding(horizontal = 24.dp, vertical = 10.dp), Arrangement.spacedBy(14.dp)) {
        Field(text, t(key + "hint"), lines = 8) { text = it }
        Note(t(key + if (app.me?.problems == ProblemReaders.Developers && app.account?.shareProblems != false) "toDevelopers" else "toAdmin"), lines = 6)
        SolidButton(t(key + "send"), enabled = text.isNotBlank(), busy = busy) {
            busy = true
            app.core.scope.launchOr({ busy = false; app.show(key + "failed", error = true) }) {
                app.core.run("POST", "/api/problems", obj("text" to text.trim().take(2000), "app" to BuildConfig.VERSION_NAME, "system" to "Android ${android.os.Build.VERSION.RELEASE}"))
                app.router.sheet = null; app.show(key + "sent")
            }
        }
    }
}

/** Ссылка из Spotify, Apple Music, YouTube и других: нашли у себя — слушаем. */
@Composable fun LinkSheet(url: String) {
    var found by remember { mutableStateOf<ResolvedLink?>(null) }
    var problem by remember { mutableStateOf<String?>(null) }
    val key = "components.music.SharedLink."
    LaunchedEffect(url) {
        try {
            if (url.startsWith("/track/")) { found = ResolvedLink(track = app.core.get("/api/tracks/" + url.removePrefix("/track/").substringBefore('?'))); return@LaunchedEffect }
            val l = app.core.api<ResolvedLink>("POST", "/api/resolve-link", obj("url" to url))
            // Артист и плейлист открываются сразу: в окне им показывать нечего
            if (l.track != null || l.album != null) found = l
            else l.artist?.let { app.router.go(Route.Artist(it.id)) } ?: l.playlistId?.let { app.router.go(Route.Playlist(it)) } ?: run { problem = "not_found" }
        } catch (e: CoreError) { problem = e.code?.takeIf { it == "unsupported_link" || it == "not_found" } ?: if (e.status == 404) "not_found" else "network" }
    }
    SheetTitle(t(key + "title"))
    val x = found?.track
    val a = found?.album
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp), Arrangement.spacedBy(14.dp)) {
        if (x != null || a != null) Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            Cover(x?.album?.image ?: a?.image, size = 88.dp)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) { Label(x?.fullTitle ?: a!!.title, 20, SemiBold, lines = 2); Label(x?.artistLine ?: a!!.artist.name, 15, color = Ink.text2) }
        }
        if (x != null) {
            SolidButton(t(key + "play"), icon = Ph.PlayFill) { app.player.play(listOf(x), PlayFrom(ContextType.Search, title = x.title)); app.router.sheet = null }
            val liked = app.library.isLiked(x)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                SoftButton(t(key + if (liked) "liked" else "like"), Modifier.weight(1f), if (liked) Ph.HeartFill else Ph.Heart, height = 48.dp) { app.player.like(x) }
                SoftButton(t(key + "toPlaylist"), Modifier.weight(1f), Ph.Plus, height = 48.dp) { app.router.sheet = Sheet.AddToPlaylist(listOf(x)) }
            }
        } else if (a != null) SolidButton(t(key + "openAlbum")) { app.router.go(Route.Album(a.id)) }
        else problem?.let { EmptyState(Ph.Link, t(key + "error.$it"), t(key + "errorText.$it")) } ?: Row(Modifier.align(Alignment.CenterHorizontally).padding(32.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) { Spinner(); Label(t(key + "looking"), 16, color = Ink.text2) }
    }
}

/** Код плеера для чужого сайта. */
@Composable fun EmbedSheet(s: Sheet.Embed) {
    val context = LocalContext.current
    var large by remember { mutableStateOf(s.kind != "track") }
    var light by remember { mutableStateOf(false) }
    val rule = "/api/playlists/${s.id}/embed"
    var allowed by remember { mutableStateOf(s.kind != "playlist") }
    if (s.kind == "playlist") remote<EmbedSettings>(rule).value.let { r -> LaunchedEffect(r) { r?.let { allowed = it.embeddable } } }
    SheetTitle(t("embed.title"), s.title)
    if (s.kind == "playlist") Toggle(t("embed.allow"), allowed, t("embed.allowDesc")) { on -> allowed = on; app.core.scope.launchOr({ allowed = !on; app.show("embed.failed", error = true) }) { app.core.run("PUT", rule, obj("embeddable" to on)) } }
    Segments(t("embed.size"), listOf(false to t("embed.compact"), true to t("embed.large")), large) { large = it }
    Segments(t("embed.theme"), listOf(false to t("embed.dark"), true to t("embed.light")), light) { light = it }
    SolidButton(t("embed.copy"), Modifier.padding(horizontal = 24.dp).padding(top = 12.dp), Ph.CopySimple, enabled = allowed) {
        fun safe(v: String) = v.replace("&", "&amp;").replace("\"", "&quot;").replace("<", "&lt;").replace(">", "&gt;")
        val src = app.url("/embed/${s.kind}/${s.id}?theme=${if (light) "light" else "dark"}" + Words.code.let { if (it == "ru") "" else "&lang=$it" })
        copy(context, """<iframe src="${safe(src)}" width="100%" height="${if (large) 352 else 152}" frameborder="0" loading="lazy" allow="autoplay; encrypted-media" style="border:0;border-radius:12px" title="${safe("${s.title} — DalyWave")}"></iframe>""", "embed.copied")
        app.router.sheet = null
    }
}
/** Подпись и несколько вариантов в строку. */
@Composable fun <T> Segments(title: String, items: List<Pair<T, String>>, selected: T, side: androidx.compose.ui.unit.Dp = 24.dp, select: (T) -> Unit) = Column(Modifier.padding(horizontal = side, vertical = 8.dp), Arrangement.spacedBy(10.dp)) {
    Label(title, 16, modifier = Modifier.header()); Choices { items.forEach { (v, name) -> Choice(name, v == selected) { select(v) } } }
}
