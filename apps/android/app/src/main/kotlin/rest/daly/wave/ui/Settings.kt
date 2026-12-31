package rest.daly.wave.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.verticalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Slider
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.TimeZone
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.BuildConfig
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import rest.daly.wave.system.AppUpdate
import rest.daly.wave.system.Push

// Настройки: короткий список, подробности — на своих страницах.

/** Строка настроек: значок, подпись, значение справа. */
@Composable private fun Row(title: String, value: String? = null, icon: Ph? = null, hint: String? = null, tint: androidx.compose.ui.graphics.Color = Ink.text1, end: Ph? = null, onClick: (() -> Unit)? = null) =
    Row(Modifier.fillMaxWidth().then(if (onClick != null) Modifier.tap(onClick = onClick) else Modifier).heightIn(56.dp).padding(horizontal = pad, vertical = 8.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        icon?.let { Glyph(it, 23.dp, Ink.text2) }
        Column(Modifier.weight(1f)) { Label(title, 16, color = tint, lines = 2); hint?.let { Note(it, lines = 4) } }
        value?.let { Label(it, 15, color = Ink.text3, align = TextAlign.End, modifier = Modifier.widthIn(max = 200.dp)) }
        end?.let { Glyph(it, 18.dp, Ink.text3) }
    }
/** Выбор из нескольких: значение видно в строке, варианты — окном. */
@Composable private fun <T> Pick(title: String, items: List<Pair<T, String>>, selected: T, hint: String? = null, select: (T) -> Unit) = Row(title, items.find { it.first == selected }?.second, hint = hint) {
    app.router.sheet = Sheet.Items(title) { items.forEach { (v, name) -> MenuRow(null, name, checked = v == selected) { select(v) } } }
}
private fun LazyListScope.gap() = item { Spacer(Modifier.height(20.dp)) }
private fun LazyListScope.caption(key: String) = item { Caption(t(key), Modifier.padding(top = 24.dp, bottom = 6.dp)) }

@Composable fun SettingsScreen(page: SettingsPage?) = when (page) {
    null -> Index()
    SettingsPage.signIn -> SignIn()
    SettingsPage.privacy -> Friendly()
    SettingsPage.playback -> Playback()
    SettingsPage.equalizer -> Equalizer()
    SettingsPage.quality -> Quality()
    SettingsPage.downloads -> Downloads()
    SettingsPage.wave -> WavePage()
    SettingsPage.appearance -> Appearance()
    SettingsPage.notifications -> Notify()
    SettingsPage.library -> Transfer()
    SettingsPage.broadcast -> Broadcast()
    SettingsPage.about -> About()
}

/** Вышла новая версия: одна строка, и весь ход — в ней же. */
@Composable private fun UpdateRow() {
    val u = app.updates
    val v = u.found?.version ?: return
    val key = "components.shell.AppUpdateRow."
    val note = when (u.stage) {
        AppUpdate.Stage.Idle -> null
        AppUpdate.Stage.Loading -> "${t(key + "downloading", "version" to v)} · ${u.percent} %"
        AppUpdate.Stage.Installing -> t(key + "installing")
        AppUpdate.Stage.Closed -> t(key + "allow")
        AppUpdate.Stage.Failed -> t(key + "installFailed")
        AppUpdate.Stage.Full -> t(key + "noSpace")
    }
    val busy = u.stage == AppUpdate.Stage.Loading || u.stage == AppUpdate.Stage.Installing
    Row(t(key + if (u.ready) "ready" else "available", "version" to v), if (busy) null else t(key + "update"), Ph.ArrowCircleDown, note, onClick = if (busy) null else u::run)
}

@Composable private fun Index() = Page(t("pages.settings.title")) {
    item { UpdateRow() }
    fun page(key: String, icon: Ph, p: SettingsPage) = item(key) { Row(t(key), icon = icon) { app.router.go(Route.Settings(p)) } }
    item {
        Row(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 12.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            Avatar(app.user?.name.orEmpty(), app.user?.avatarUrl, 60.dp)
            Column { Label(app.user?.name.orEmpty(), 20, SemiBold); (if (app.isDemo) t("pages.settings.demo") else app.user?.email)?.let { Note(it) } }
        }
        if (app.isDemo) Note(t("pages.settings.demoNote"), Modifier.padding(horizontal = pad), lines = 3)
    }
    item { Row(t("pages.history.title"), icon = Ph.ClockCounterClockwise) { app.router.go(Route.History) } }
    item { Row(t("pages.taste.title"), icon = Ph.Waveform) { app.router.go(Route.Taste) } }
    item { Row(t("notify.title"), app.unread.takeIf { it > 0 }?.toString(), Ph.Bell) { app.router.go(Route.Notifications) } }
    // Итоги прошлых лет — и нынешнего, когда его карточку уже посмотрели
    item {
        val years = remote<RewindYears>("/api/rewind").value?.let { r -> r.years.filter { it.minutes > 0 && (it.year != r.current || r.open) }.map { it.year }.sortedDescending() }.orEmpty()
        if (years.isNotEmpty()) Row(t("components.rewind.Card.kicker"), icon = Ph.Gift) { if (years.size == 1) app.router.go(Route.Rewind(years[0])) else app.router.sheet = Sheet.Items(t("components.rewind.Card.kicker")) { years.forEach { y -> MenuRow(null, y.toString()) { app.router.go(Route.Rewind(y)) } } } }
    }
    gap()
    page("pages.settings.playback", Ph.PlayCircle, SettingsPage.playback)
    page("pages.settings.quality", Ph.Gauge, SettingsPage.quality)
    page("components.settings.Downloads.title", Ph.ArrowCircleDown, SettingsPage.downloads)
    page("pages.settings.wave", Ph.WaveSine, SettingsPage.wave)
    page("pages.settings.appearance", Ph.CircleHalf, SettingsPage.appearance)
    if (!app.isDemo) page("notify.kinds", Ph.BellRinging, SettingsPage.notifications)
    gap()
    page("pages.settings.library", Ph.Books, SettingsPage.library)
    page("pages.friends.index.privacy", Ph.Eye, SettingsPage.privacy)
    page("components.settings.Overlay.group", Ph.Broadcast, SettingsPage.broadcast)
    item { Row(t("pages.tv.title"), icon = Ph.Television) { app.router.go(Route.Tv()) } }
    if (!app.isDemo) page("components.settings.SignIn.title", Ph.Key, SettingsPage.signIn)
    page("pages.settings.about", Ph.Info, SettingsPage.about)
    gap()
    if (app.isAdmin) item { Row(t("nav.admin"), icon = Ph.SlidersHorizontal, end = Ph.ArrowUpRight) { app.site("/admin") } }
    item { Row(t("pages.settings.logout"), tint = Ink.danger, icon = Ph.SignOut) { app.router.ask = Ask("${t("pages.settings.logout")}?", yes = t("pages.settings.logout"), danger = true) { launch { app.signOut() } } } }
}

@Composable private fun Playback() {
    val now = app.player.now
    var bold by remember(now.expressiveness) { mutableFloatStateOf(now.expressiveness.toFloat()) }
    Page(t("pages.settings.playback")) {
        item {
            Row(t("sound.eq"), t("sound.preset.${app.eq.preset}")) { app.router.go(Route.Settings(SettingsPage.equalizer)) }
            Toggle(t("pages.settings.normalize"), now.normalize) { app.player.normalize(it) }
            Pick(t("pages.settings.scrubber"), ScrubberKind.entries.map { it to t("components.music.ScrubberStylePicker.$it") }, Prefs.scrubber) { Prefs.scrubber = it }
            Toggle(t("pages.settings.explicit"), app.account?.hideExplicit == true, t("pages.settings.explicitDesc")) { app.setAccount("hideExplicit" to it) }
        }
        caption("transition.title")
        items(transitions()) { m -> CompositionLocalProvider(LocalPad provides pad) { Chosen(t("transition.$m"), t("transition.${m}Desc"), now.transition == m) { app.player.transition(m) } } }
        if (now.transition == "dj") item {
            Column(Modifier.padding(horizontal = pad, vertical = 8.dp)) {
                val name = t("transition.expressiveness")
                Row { Label(name, 16, modifier = Modifier.weight(1f)); Label(t("transition." + if (bold < 0.34) "subtle" else if (bold < 0.67) "set" else "bold"), 15, color = Ink.text3) }
                Slider(bold, { bold = it }, Modifier.semantics { contentDescription = name }, colors = sliderColors(), onValueChangeFinished = { app.player.expressiveness(bold.toDouble()) })
            }
        }
        caption("components.settings.Handoff.group")
        item {
            Pick(t("components.settings.Handoff.title"), listOf(HandoffMode.Off to t("sound.preset.off"), HandoffMode.Suggest to t("components.settings.Handoff.ask"), HandoffMode.Auto to t("devices.choiceAuto")), app.account?.handoff ?: HandoffMode.Suggest, t("components.settings.Handoff.desc")) { app.setAccount("handoff" to it) }
        }
    }
}
@Composable private fun Chosen(title: String, hint: String?, on: Boolean, onClick: () -> Unit) = Row(Modifier.fillMaxWidth().tap(role = Role.RadioButton, onClick = onClick).semantics { selected = on }.heightIn(54.dp).padding(horizontal = pad, vertical = 7.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
    Column(Modifier.weight(1f)) { Label(title, 16); hint?.let { Note(it, lines = 3) } }; if (on) Glyph(Ph.Check, 20.dp, accent())
}

/** Те же усиления, что в ядре (crates/client/audio/src/eq.rs). */
private val presets = mapOf(
    "off" to List(10) { 0.0 }, "bass-boost" to listOf(6.0, 5.5, 4.5, 2.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0), "bass-cut" to listOf(-6.0, -5.5, -4.5, -2.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0),
    "vocal" to listOf(-2.0, -2.0, -1.5, 0.0, 2.0, 3.5, 3.5, 2.0, 0.0, -1.0), "acoustic" to listOf(3.0, 3.0, 2.5, 1.0, 1.0, 0.5, 1.5, 2.5, 2.5, 2.0),
    "electronic" to listOf(4.5, 4.0, 1.5, 0.0, -1.5, 1.0, 0.5, 1.5, 4.0, 4.5), "loudness" to listOf(5.0, 4.0, 2.0, 0.0, -1.0, -1.0, 0.0, 1.0, 3.0, 4.0),
)
@Composable private fun Equalizer() {
    val eq = app.eq
    val gains = if (eq.preset == "custom" && eq.gains.size == 10) eq.gains else presets[eq.preset] ?: presets.getValue("off")
    Page(t("sound.eq")) {
        item {
            Row(Modifier.fillMaxWidth().widthIn(max = 640.dp).height(230.dp).padding(horizontal = pad - 6.dp, vertical = 12.dp)) {
                listOf("31", "62", "125", "250", "500", "1", "2", "4", "8", "16").forEachIndexed { i, n ->
                    val name = if (i < 5) n else t("sound.khz", "n" to n)
                    Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp), Alignment.CenterHorizontally) {
                        Band(gains[i], if (i < 5) "$n ${t("sound.hz")}" else name, Modifier.weight(1f)) { v -> app.tune(EqState("custom", gains.toMutableList().apply { set(i, v) })) }
                        Label(name, 11, color = Ink.text3, modifier = Modifier.silent())
                    }
                }
            }
        }
        items(presets.keys + if (eq.preset == "custom") listOf("custom") else emptyList()) { p -> Chosen(t("sound.preset.$p"), null, eq.preset == p) { app.tune(EqState(p, if (p == "custom") gains else emptyList())) } }
    }
}
private operator fun Set<String>.plus(b: List<String>) = toList() + b
/** Вертикальный ползунок полосы: ±12 дБ, у нуля прилипает. */
@Composable private fun Band(value: Double, name: String, modifier: Modifier, change: (Double) -> Unit) {
    val set by rememberUpdatedState(change)
    val (line, back) = Ink.text1 to Ink.fill3
    val said = "$value ${t("sound.db")}"
    Canvas(modifier.fillMaxWidth().semantics { contentDescription = name; stateDescription = said; progressBarRangeInfo = ProgressBarRangeInfo(value.toFloat(), -12f..12f, 47); setProgress { set((it * 2).roundToInt() / 2.0); true } }.pointerInput(Unit) {
        awaitEachGesture {
            fun at(y: Float) { val half = size.height / 2f; val v = ((half - y) / (half - 8.dp.toPx()) * 12).toDouble(); set(if (abs(v) < 0.7) 0.0 else (v.coerceIn(-12.0, 12.0) * 2).roundToInt() / 2.0) }
            val d = awaitFirstDown(); d.consume(); at(d.position.y)
            verticalDrag(d.id) { it.consume(); at(it.position.y) }
        }
    }) {
        val w = 4.dp.toPx(); val mid = size.height / 2; val y = mid - (value / 12).toFloat() * (mid - 8.dp.toPx()); val x = center.x - w / 2; val r = CornerRadius(w / 2)
        drawRoundRect(back, Offset(x, 0f), Size(w, size.height), r); drawRoundRect(line, Offset(x, minOf(y, mid)), Size(w, abs(y - mid)), r); drawCircle(line, 8.dp.toPx(), Offset(center.x, y))
    }
}

@Composable private fun Quality() = Page(t("pages.settings.quality")) {
    val a = app.account
    fun name(x: Raw) = x to t("pages.settings.q.${x.raw}")
    item {
        Pick(t("pages.settings.qualityWifi"), listOf(name(WifiQuality.High), name(WifiQuality.Normal)), a?.qualityWifi ?: WifiQuality.High) { app.setAccount("qualityWifi" to it) }
        Pick(t("pages.settings.qualityCellular"), listOf(name(CellularQuality.Normal), name(CellularQuality.Saver)), a?.qualityCellular ?: CellularQuality.Normal) { app.setAccount("qualityCellular" to it) }
        Pick(t("pages.settings.qualityDownload"), listOf(name(DownloadQuality.High), name(DownloadQuality.Normal)), a?.qualityDownload ?: DownloadQuality.High) { app.setAccount("qualityDownload" to it) }
    }
}

private const val GB = 1_073_741_824.0
/** 1–64 ГБ; ползунок идёт по ступеням — мелкие значения важнее крупных. */
private val steps = listOf(1, 2, 4, 8, 12, 16, 24, 32, 48, 64)
@Composable private fun Downloads() {
    val o = app.library.offline
    val u = o.usage
    val key = "components.settings.Downloads."
    var limit by remember(o.settings.limitBytes) { mutableFloatStateOf(steps.indexOfFirst { it * GB >= o.settings.limitBytes - 1 }.let { if (it < 0) steps.lastIndex else it }.toFloat()) }
    val left = o.downloads.active + o.downloads.queued
    fun many(k: String, n: Int) = t("${key}state.$k", "n" to Format.count(n, "track"))
    val state = when {
        o.settings.forceOffline -> t("${key}state.forced")
        left > 0 && !o.online -> t("${key}state.offline")
        o.downloads.waitingForWifi -> t("${key}state.wifi")
        left > 0 -> many("downloading", left)
        o.downloads.overLimit > 0 -> many("overLimit", o.downloads.overLimit)
        o.downloads.failed > 0 -> many("failed", o.downloads.failed)
        else -> t("${key}state.done")
    }
    Page(t(key + "title")) {
        item {
            Column(Modifier.padding(horizontal = pad, vertical = 10.dp), Arrangement.spacedBy(12.dp)) {
                Label(t(key + "used", "used" to Format.bytes(u.totalBytes), "limit" to Format.bytes(o.settings.limitBytes)), 17, SemiBold, lines = 2)
                Row(Modifier.fillMaxWidth().height(8.dp).clip(CircleShape).background(Ink.fill3), Arrangement.spacedBy(2.dp)) {
                    val all = maxOf(o.settings.limitBytes, u.totalBytes, 1).toFloat()
                    listOf(u.pinnedBytes to Ink.text1, u.reserveBytes to Ink.text2, u.cacheBytes to Ink.text3).forEach { (n, c) -> if (n > 0) Box(Modifier.weight(n / all).fillMaxHeight().background(c)) }
                    (1 - u.totalBytes / all).takeIf { it > 0.001f }?.let { Spacer(Modifier.weight(it)) }
                }
                Note(state, lines = 3)
            }
            Column(Modifier.padding(horizontal = pad, vertical = 6.dp)) {
                val name = t(key + "limit")
                Row { Label(name, 16, modifier = Modifier.weight(1f)); Label(Format.bytes((steps[limit.roundToInt()] * GB).toLong()), 15, color = Ink.text3) }
                Slider(limit, { limit = it }, Modifier.semantics { contentDescription = name }, valueRange = 0f..steps.lastIndex.toFloat(), steps = steps.size - 2, colors = sliderColors(), onValueChangeFinished = { app.library.setOffline("limitBytes" to (steps[limit.roundToInt()] * GB).toLong()) })
            }
            Toggle(t(key + "wifi"), o.settings.wifiOnly, t(key + "wifiDesc")) { app.library.setOffline("wifiOnly" to it) }
            Toggle(t(key + "reserve"), o.settings.reserveEnabled, t(key + "reserveDesc")) { app.library.setOffline("reserveEnabled" to it) }
            if (o.settings.reserveEnabled) Row(t(key + "reserveCount", "ready" to o.reserve.ready, "total" to o.reserve.tracks), end = Ph.CaretRight) { app.router.go(Route.Reserve) }
            Toggle(t(key + "forceOffline"), o.settings.forceOffline, t(key + "forceOfflineDesc")) { app.library.setOffline("forceOffline" to it) }
            if (u.files > 0) Row(t(key + "remove"), tint = Ink.danger) { app.router.ask = Ask("${t(key + "remove")}?", yes = t("pl.delete"), danger = true) { launch("offline.failed") { app.core.data("offline.clear"); app.show("offline.cleared") } } }
        }
    }
}
/** Что лежит в умном запасе. */
@Composable fun ReserveScreen() {
    var tracks by remember { mutableStateOf<List<Track>?>(null) }
    LaunchedEffect(Unit) {
        val ids = runCatching { app.core.call<JsonArray>("offline.reserve") }.getOrNull().orEmpty().mapNotNull { it["trackId"].string }
        tracks = ids.chunked(500).flatMap { part -> runCatching { app.core.api<TrackList>("POST", "/api/tracks/lookup", obj("ids" to part)).items }.getOrDefault(emptyList()) }
    }
    Page(t("pages.downloads.reserve.title")) {
        val list = tracks
        if (list.isNullOrEmpty()) item { Fill { if (list == null) Spinner() else EmptyState(Ph.Waveform, t("pages.downloads.reserve.empty"), t("pages.downloads.reserve.emptyText")) } }
        else tracks(list, PlayFrom(id = "reserve", title = t("pages.downloads.reserve.title")))
    }
}

@Composable private fun WavePage() = Page(t("pages.settings.wave")) {
    item {
        Row(t("pages.settings.taste"), hint = t("pages.settings.tasteDesc"), end = Ph.CaretRight) { app.router.go(Route.Taste) }
        Row(t("pages.settings.waveRow"), hint = WaveWords.line(app.player.now.wave.settings), end = Ph.CaretRight) { app.router.sheet = Sheet.Wave }
        Row(t("pages.settings.waveResetBtn")) { app.player.setWave(WaveSettings()); app.show("pages.settings.waveReset") }
    }
}

@Composable private fun Appearance() = Page(t("pages.settings.appearance")) {
    item {
        Pick(t("pages.settings.theme"), listOf(ThemeChoice.dark to t("pages.settings.themeDark"), ThemeChoice.light to t("pages.settings.themeLight"), ThemeChoice.system to t("pages.settings.themeSystem")), Prefs.theme) { Prefs.theme = it }
        Pick(t("pages.settings.language"), listOf(null to t("pages.settings.themeSystem")) + Words.available, Words.choice) { Words.choice = it }
        if (LocalWide.current) Toggle(t("pages.settings.sidePlayer"), Prefs.sidePlayer, t("pages.settings.sidePlayerDesc")) { Prefs.sidePlayer = it }
        Spacer(Modifier.height(20.dp))
        Toggle(t("pages.settings.motion"), Prefs.motion, t("pages.settings.motionDesc")) { Prefs.motion = it }
        if (Prefs.motion) {
            Pick(t("pages.settings.clipStyle"), ClipStyle.entries.map { it to t("components.music.ClipStylePicker.$it") }, Prefs.clip) { Prefs.clip = it }
            Toggle(t("pages.settings.motionWifi"), Prefs.motionWifi) { Prefs.motionWifi = it }
        }
    }
}

@Composable private fun Notify() {
    var s by remember { mutableStateOf<NotificationSettings?>(null) }
    val path = "/api/notifications/settings"
    LaunchedEffect(Unit) { s = runCatching { app.core.get<NotificationSettings>(path) }.getOrNull() }
    LifecycleResumeEffect(Unit) { Push.refresh(); onPauseOrDispose {} }
    fun patch(vararg p: Pair<String, Any?>) = app.core.scope.launchOr({ app.show("settingsSync.failed", error = true); launch(null) { s = app.core.get(path) } }) { s = app.core.api("PATCH", path, obj(*p)) }
    fun quiet(q: QuietHours) { s = s?.copy(quiet = q); patch("quiet" to q.json(), "utcOffsetMin" to TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000) }
    Page(t("notify.title")) {
        if (Push.available) item {
            Toggle(t("notify.device"), Push.on) { Push.turn(it) }
            if (Push.on) Row(t("notify.test")) { app.core.scope.launchOr({ app.show("notify.testFailed", error = true) }) { app.core.run("POST", "/api/notifications/test"); app.show("notify.testSent") } }
        }
        val v = s ?: return@Page
        caption("notify.kinds")
        items(v.kinds.filter { it.kind != NotificationKind.Unknown && it.kind != NotificationKind.Test }, { it.kind.raw }) { k ->
            Toggle(t("notify.kind.${k.kind.raw}"), k.enabled) { on -> s = v.copy(kinds = v.kinds.map { if (it.kind == k.kind) it.copy(enabled = on) else it }); patch("kinds" to listOf(k.copy(enabled = on)).json()) }
        }
        item {
            Spacer(Modifier.height(20.dp))
            Toggle(t("notify.quiet"), v.quiet.enabled, t("notify.quietDesc")) { quiet(v.quiet.copy(enabled = it)) }
            if (v.quiet.enabled) { Time(t("notify.from"), v.quiet.from) { quiet(v.quiet.copy(from = it)) }; Time(t("notify.to"), v.quiet.to) { quiet(v.quiet.copy(to = it)) } }
        }
    }
}
@Composable private fun Time(title: String, at: Int, change: (Int) -> Unit) = Row(title.replaceFirstChar { it.uppercase() }, "%02d:%02d".format(at / 60, at % 60)) {
    app.router.sheet = Sheet.Items(title.replaceFirstChar { it.uppercase() }) {
        val state = rememberTimePickerState(at / 60, at % 60, true)
        TimePicker(state, Modifier.fillMaxWidth(), TimePickerDefaults.colors(clockDialColor = Ink.fill3, selectorColor = accent()))
        // Сервер сверяет тихие часы раз в четверть часа
        SolidButton(t("pl.done"), Modifier.padding(horizontal = pad)) { change((state.hour * 60 + (state.minute + 7) / 15 * 15) % 1440); app.router.sheet = null }
    }
}

@Composable private fun Transfer() = Page(t("pages.settings.library")) {
    item {
        val key = "components.settings.Export."
        val context = LocalContext.current
        var history by remember { mutableStateOf(false) }
        fun save(f: String) = export(context, "/api/export/library?format=$f&history=$history", "DalyWave.$f")
        Row(t("pages.settings.import"), hint = t("pages.settings.importDesc"), end = Ph.CaretRight) { app.router.go(Route.Imports) }
        Caption(t(key + "title"), Modifier.padding(top = 24.dp, bottom = 6.dp))
        Row(t(key + "zip"), hint = t(key + "zipDesc")) { save("zip") }
        Row(t(key + "json"), hint = t(key + "jsonDesc")) { save("json") }
        Toggle(t(key + "history"), history) { history = it }
    }
}

@Composable private fun Friendly() {
    val r = remote<Privacy>("/api/friends/privacy")
    LaunchedEffect(r.value) { r.value?.let { app.friends.privacy = it } }
    Page(t("pages.friends.index.privacy")) {
        val p = app.friends.privacy ?: return@Page
        item {
            Toggle(t("friends.share"), p.shareListening, t("components.settings.Friends.shareOff").takeIf { !p.shareListening }) { on -> launch("settingsSync.failed") { app.friends.privacy = app.core.api<Privacy>("PATCH", "/api/friends/privacy", obj("shareListening" to on)) } }
            if (p.privateSession) {
                Row(t("friends.private"), p.privateUntil?.let(Format::date)?.let { t("friends.privateUntil", "time" to it.format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).withLocale(Words.locale))) })
                Row(t("friends.privateStop")) { app.friends.hide("off") }
            } else Row(t("friends.private"), hint = t("friends.privateHint")) {
                app.router.sheet = Sheet.Items(t("friends.private")) { MenuRow(Ph.Clock, t("friends.private6h")) { app.friends.hide("hours6") }; MenuRow(Ph.LockSimple, t("friends.privateUntilOff")) { app.friends.hide("until_off") } }
            }
        }
    }
}

@Composable private fun SignIn() {
    val key = "components.settings.SignIn."
    val r = remote<Account>("/api/auth/account")
    var username by remember { mutableStateOf("") }
    var current by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var failure by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    Page(t(key + "title")) {
        val a = r.value ?: return@Page
        items(a.identities, { it.id }) { x ->
            Line(x.title, x.email, height = 60.dp, trailing = { SoftButton(t(key + "unlink")) { app.core.scope.launchOr({ app.show(key + if ((it as? CoreError)?.code == "last_sign_in_method") "lastMethod" else "failed", error = true) }) { app.core.run("DELETE", "/api/auth/account/identities/${x.id}"); r.load() } } })
        }
        items(a.linkable, { "l${it.id}" }) { x -> Line(x.title, height = 60.dp, trailing = { SoftButton(t(key + "link")) { launch { app.connect(x.id, "link"); r.load() } } }) }
        if (a.local) item {
            Caption(t(key + if (a.hasPassword) "changeTitle" else "setTitle"), Modifier.padding(top = 24.dp, bottom = 10.dp))
            Column(Modifier.padding(horizontal = pad).widthIn(max = 460.dp), Arrangement.spacedBy(10.dp)) {
                val plain = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Ascii)
                val secret = KeyboardOptions(KeyboardCapitalization.None, false, KeyboardType.Password)
                a.username?.let { Label("${t(key + "username")}: $it", 15, color = Ink.text2) } ?: Field(username, t(key + "username"), keyboard = plain) { username = it }
                if (a.hasPassword) Field(current, t(key + "current"), keyboard = secret, secret = true) { current = it }
                Field(password, t(key + "new"), keyboard = secret, secret = true) { password = it }
                failure?.let { Label(t(key + it), 14, color = Ink.danger, lines = 3) }
                SolidButton(t(key + "save"), busy = busy, enabled = password.isNotEmpty() && (!a.hasPassword || current.isNotEmpty()) && (a.username != null || username.isNotBlank())) {
                    busy = true; failure = null
                    app.core.scope.launchOr({ e ->
                        busy = false; e as CoreError
                        failure = when { e.status == 401 -> "wrong"; e.code == "weak_password" -> "weak"; e.code == "bad_username" -> "badUsername"; e.code == "username_taken" -> "taken"; e.status == 429 -> "rateLimited"; else -> "failed" }
                    }) {
                        app.core.run("POST", "/api/auth/account/password", obj("current" to current.takeIf { a.hasPassword }, "password" to password, "username" to username.trim().takeIf { a.username == null }))
                        current = ""; password = ""; busy = false; app.show(key + "saved"); r.load()
                    }
                }
            }
        }
        item {
            Spacer(Modifier.height(24.dp))
            Row(t("pages.settings.deleteAccount"), tint = Ink.danger) {
                app.router.ask = Ask(t("pages.settings.deleteTitle"), t("pages.settings.deleteText"), t("pages.settings.deleteConfirm"), true) {
                    app.core.scope.launchOr({ app.show("pages.settings." + if ((it as? CoreError)?.code == "last_admin") "deleteLastAdmin" else "deleteFailed", error = true) }) { app.core.run("DELETE", "/api/auth/me"); app.signOut() }
                }
            }
        }
    }
}

@Serializable private data class StreamLink(val url: String, val hidePrivate: Boolean = true)
@Serializable private data class StreamInfo(val link: StreamLink? = null)
/** «Оверлей для стрима»: секретная ссылка для OBS и вид плашки; вид — параметры самой ссылки. */
@Composable private fun Broadcast() {
    val key = "components.settings.Overlay."
    val context = LocalContext.current
    val r = remote<StreamInfo>("/api/overlay")
    val (look, side, size) = Prefs.overlay.split(' ')
    fun link(l: StreamLink) = l.url + (if (look == "card") "" else "&style=$look") + (if (side == "left") "" else "&side=$side") + (if (size == "m") "" else "&size=$size")
    fun run(act: suspend () -> Unit) = launch(key + "failed", act)
    fun create() = run { val l = app.core.api<StreamLink>("POST", "/api/overlay/link"); r.edit { StreamInfo(l) }; copy(context, link(l), key + "copied", true) }
    Page(t(key + "group")) {
        val info = r.value ?: return@Page
        val l = info.link
        if (l == null) item { Row(t(key + "title"), hint = t(key + "desc")); SolidButton(t(key + "create"), Modifier.padding(horizontal = pad, vertical = 8.dp), Ph.Link) { create() }; return@item }
        else item {
            Plate(look, side, size)
            Segments(t(key + "look"), listOf("line" to t(key + "line"), "card" to t(key + "card")), look, pad) { Prefs.overlay = "$it $side $size" }
            Segments(t(key + "side"), listOf("left" to t(key + "left"), "right" to t(key + "right")), side, pad) { Prefs.overlay = "$look $it $size" }
            Segments(t(key + "size"), listOf("s" to "S", "m" to "M", "l" to "L"), size, pad) { Prefs.overlay = "$look $side $it" }
            Toggle(t(key + "private"), l.hidePrivate) { on -> run { val x = app.core.api<StreamInfo>("PATCH", "/api/overlay", obj("hidePrivate" to on)); r.edit { x } } }
            SolidButton(t(key + "copy"), Modifier.padding(horizontal = pad, vertical = 10.dp), Ph.CopySimple) { copy(context, link(l), key + "copied", true) }
            Note(t(key + "linkDesc"), Modifier.padding(horizontal = pad))
            Row(t(key + "rotate")) { app.router.ask = Ask(t(key + "rotateTitle"), t(key + "rotateText"), t(key + "rotate")) { create() } }
            Row(t(key + "off"), tint = Ink.danger) { app.router.ask = Ask(t(key + "offTitle"), t(key + "offText"), t(key + "off"), true) { run { app.core.run("DELETE", "/api/overlay"); r.edit { StreamInfo() } } } }
        }
    }
}
/** Та же плашка на шахматке прозрачности с тем, что играет сейчас. */
@Composable private fun Plate(look: String, side: String, size: String) {
    val x = app.player.track
    val u = when (size) { "s" -> 0.8f; "l" -> 1.2f; else -> 1f }
    val cell = Ink.fill3
    val card = look == "card"
    val name = t("components.settings.Overlay.preview")
    Box(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 8.dp).clip(RoundedCornerShape(16.dp)).drawBehind { val c = 12.dp.toPx(); for (i in 0..(this.size.width / c).toInt()) for (j in 0..(this.size.height / c).toInt()) if ((i + j) % 2 == 0) drawRect(cell, Offset(i * c, j * c), Size(c, c)) }.semantics(true) { contentDescription = name }.padding(20.dp), if (side == "left") Alignment.CenterStart else Alignment.CenterEnd) {
        Row(Modifier.clip(RoundedCornerShape((if (card) 18 else 14).dp * u)).background(androidx.compose.ui.graphics.Color(0xF0111319)).padding(10.dp * u), Arrangement.spacedBy(12.dp * u), Alignment.CenterVertically) {
            Cover(x?.album?.image, size = (if (card) 64 else 36).dp * u, radius = 10.dp * u)
            val white = androidx.compose.ui.graphics.Color.White
            if (card) Column(Modifier.width(150.dp * u), Arrangement.spacedBy(2.dp)) { Label(x?.title ?: "Float", (16 * u).toInt(), SemiBold, white); Label(x?.artistLine ?: "DalyWave", (13 * u).toInt(), color = white.copy(alpha = 0.6f)); Progress(0.4f, Modifier.padding(top = 6.dp), white, 3.dp) }
            else Label("${x?.title ?: "Float"} — ${x?.artistLine ?: "DalyWave"}", (14 * u).toInt(), Medium, white, Modifier.widthIn(max = 220.dp * u))
        }
    }
}

/** Подключить телевизор: код с его экрана; у телевизора будет своя сессия, её можно отозвать. */
/** Заглавные и дефис посередине только видны: правка самого текста сбивала бы курсор и теряла быстро набранное. */
private val TvCodeLook = VisualTransformation { s ->
    val code = s.text.uppercase()
    if (code.length <= 4) return@VisualTransformation TransformedText(AnnotatedString(code), OffsetMapping.Identity)
    TransformedText(AnnotatedString("${code.take(4)}-${code.drop(4)}"), object : OffsetMapping {
        override fun originalToTransformed(offset: Int) = if (offset > 4) offset + 1 else offset
        override fun transformedToOriginal(offset: Int) = if (offset > 4) offset - 1 else offset
    })
}

@Composable fun TvScreen(first: String) {
    fun clean(s: String) = s.filter { it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' }.take(8)
    var code by remember { mutableStateOf(clean(first)) }
    var login by remember { mutableStateOf<TvLogin?>(null) }
    var done by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    fun run(act: suspend () -> Unit) { busy = true; error = null; app.core.scope.launchOr({ busy = false; login = null; error = "unknown" }) { act(); busy = false } }
    fun check() { if (code.length == 8) run { login = app.core.get("/api/auth/tv/$code") } else error = "short" }
    LaunchedEffect(Unit) { if (code.length == 8) check() }
    Page(t("pages.tv.title")) {
        item {
            Column(Modifier.fillMaxWidth().widthIn(max = 460.dp).padding(horizontal = pad, vertical = 24.dp), Arrangement.spacedBy(16.dp)) {
                val l = login
                when {
                    done -> EmptyState(Ph.Television, t("pages.tv.doneTitle"), t("pages.tv.doneHint")) { SoftButton(t("pages.tv.home")) { app.router.open("/") } }
                    l != null -> {
                        Label(t("pages.tv.confirmTitle", "name" to l.deviceName), 22, Bold, lines = 2); Label(l.userCode, 34, Bold); Label(t("pages.tv.confirmHint"), 15, color = Ink.text2, lines = 3)
                        SolidButton(t("pages.tv.approve"), busy = busy) { run { app.core.run("POST", "/api/auth/tv/approve", obj("userCode" to l.userCode)); done = true } }
                        SoftButton(t("pages.tv.cancel"), Modifier.fillMaxWidth(), height = 52.dp) { login = null; code = "" }
                    }
                    else -> {
                        Label(t("pages.tv.hint"), 16, color = Ink.text2, lines = 3)
                        Field(code, "XXXX-XXXX", Modifier.semantics { contentDescription = t("pages.tv.code") }, keyboard = KeyboardOptions(KeyboardCapitalization.Characters, false, KeyboardType.Ascii, ImeAction.Done), look = TvCodeLook, onDone = ::check) { code = clean(it); error = null }
                        error?.let { Label(t("pages.tv.$it"), 14, color = Ink.danger, lines = 2) }
                        SolidButton(t("pages.tv.next"), busy = busy, enabled = code.isNotEmpty()) { check() }
                    }
                }
            }
        }
    }
}

@Composable private fun About() = Page(t("pages.settings.about")) {
    item {
        Row(t("pages.settings.version"), BuildConfig.VERSION_NAME)
        UpdateRow()
        Row(t("pages.settings.server"), host(app.server.url))
        app.config?.let { Row("${it.name} · ${t("pages.settings.version").lowercase()}", it.version) }
        Row(t("pages.server.change")) { app.leaveServer() }
        if (app.me?.problems != null) Row(t("components.settings.Problem.title")) { app.router.sheet = Sheet.Problem }
        if (app.me?.problems == ProblemReaders.Developers) Toggle(t("components.settings.Problem.share"), app.account?.shareProblems != false, t("components.settings.Problem." + if (app.me?.errors == true) "shareErrors" else "shareNote")) { app.setAccount("shareProblems" to it) }
        Row(t("pages.settings.privacy"), end = Ph.ArrowUpRight) { app.browse(app.url("/privacy")) }
        // Что нажимали и что играло: без ссылок и ключей, сам никуда не уходит
        val context = LocalContext.current
        Row(t("pages.settings.journal")) {
            app.core.scope.launchOr({ app.show("export.failed", error = true) }) { share(context, kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { context.dataDir.resolve("logs/DalyWave.log").copyTo(shareFile(context, "DalyWave.log"), true) }) }
        }
    }
}
