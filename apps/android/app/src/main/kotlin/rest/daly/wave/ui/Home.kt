package rest.daly.wave.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember
import androidx.compose.foundation.lazy.rememberLazyListState
import kotlinx.serialization.json.JsonElement
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.Words
import rest.daly.wave.core.t

/** Главная: живая волна во весь верх, ниже — полки, порядок которых решает сервер. */
@Composable fun HomeScreen() {
    val home = remote<Home>("/api/home", app.library.version)
    Pull({ home.load(); app.library.load() }) {
        val list = rememberLazyListState()
        LazyColumn(Modifier.fillMaxSize(), list, inset(bottom = LocalBottom.current + 24.dp)) {
            item { WaveHero() }
            item { RewindCard() }
            val shelves = home.value?.shelves?.filter { it.items.isNotEmpty() }
            if (shelves == null) item { Box(Modifier.fillMaxWidth().heightIn(200.dp), Alignment.Center) { home.error?.let { ErrorView(it) { home.load() } } ?: Spinner() } }
            else if (shelves.isEmpty()) item { EmptyState(Ph.Waveform, t("pages.index.emptyTitle"), t("pages.index.emptyText")) { SoftButton(t("pages.index.find")) { app.router.tab = Tab.search } } }
            else items(shelves, { it.id }) { s ->
                if (s.kind == ShelfKind.RecentLikes) LikesShelf(s) else Shelf("home.shelf.${s.id}".let { if (Words.has(it)) t(it) else s.title }, s.items) { x, size -> ShelfCard(x, size) }
            }
        }
        // Волна уходит под часы, а полки — нет
        val low by remember { derivedStateOf { list.firstVisibleItemIndex > 0 } }
        if (low) Spacer(Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).background(Ink.ink1.copy(alpha = 0.92f)))
    }
}

/** Недавно понравилось — строками: карточки с обложкой альбома путали бы трек с альбомом. */
@Composable private fun LikesShelf(s: rest.daly.wave.api.Shelf) = Column(Modifier.padding(top = 20.dp)) {
    val tracks = s.items.mapNotNull { (it as? ShelfItem.Track)?.v }
    val wide = LocalWide.current
    Section(t("home.shelf.recent-likes")) { app.router.go(Route.Liked) }
    val play = { i: Int -> app.player.play(tracks, PlayFrom(id = "liked", title = t("pages.liked.title")), i) }
    if (!wide) tracks.take(5).forEachIndexed { i, x -> TrackRow(x) { play(i) } }
    else tracks.take(10).chunked(2).forEachIndexed { row, pair -> Row { pair.forEachIndexed { i, x -> Box(Modifier.weight(1f)) { TrackRow(x) { play(row * 2 + i) } } }; if (pair.size == 1) Spacer(Modifier.weight(1f)) } }
}

@Composable private fun WaveHero() {
    val wide = LocalWide.current
    val now = app.player.now
    val play = @Composable {
        PlayButton(now.wave.active && now.playing, now.wave.loading, label = if (now.wave.active && now.playing) null else "${t("common.play")}: ${t("wave.title")}") {
            if (now.wave.active) app.player.toggle() else { WaveEngine.start(); app.player.startWave() }
        }
    }
    val low = androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.height.let { with(androidx.compose.ui.platform.LocalDensity.current) { it.toDp() } } < 520.dp
    Box(Modifier.fillMaxWidth().height(if (low) 300.dp else if (wide) 430.dp else 478.dp)) {
        WaveView(if (wide) WaveLayout.Hero else WaveLayout.HeroPhone, Modifier.fillMaxSize(), active = !app.router.player)
        // Подпись читается на любой волне, а нижний край сходит в фон страницы
        val ink = Ink.ink1
        Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to ink.copy(alpha = 0.25f), 0.22f to ink.copy(alpha = 0f), 0.48f to ink.copy(alpha = 0f), 0.78f to ink.copy(alpha = 0.72f), 1f to ink)))
        if (!wide) Row(Modifier.fillMaxWidth().statusBarsPadding().padding(start = 16.dp, end = 10.dp, top = 2.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Mark(23.dp, modifier = Modifier.silent())
            Box(Modifier.size(48.dp).tap(shape = CircleShape) { app.router.go(Route.Settings()) }.semantics { contentDescription = t("nav.settings") }, Alignment.Center) {
                Avatar(app.user?.name.orEmpty(), app.user?.avatarUrl)
                if (app.unread > 0) Box(Modifier.align(Alignment.TopEnd).padding(5.dp).size(10.dp).clip(CircleShape).background(accent()).border(1.5.dp, Ink.ink1, CircleShape))
            }
        }
        Column(Modifier.align(Alignment.BottomStart).padding(bottom = 4.dp)) {
            Row(Modifier.fillMaxWidth().padding(horizontal = pad), Arrangement.spacedBy(if (wide) 22.dp else 16.dp), Alignment.CenterVertically) {
                if (wide) play()
                Column(Modifier.weight(1f)) { Label(t("wave.title"), if (wide) 56 else 40, Bold, height = androidx.compose.ui.unit.TextUnit(1.05f, androidx.compose.ui.unit.TextUnitType.Em), modifier = Modifier.header()); WaveLine() }
                if (!wide) play()
            }
            MoodBar()
        }
    }
}
/** Под заголовком: что волна делает или как настроена. */
@Composable private fun WaveLine() = Row(Modifier.padding(top = 6.dp).heightIn(24.dp), verticalAlignment = Alignment.CenterVertically) {
    val wave = app.player.now.wave
    val prep = wave.prep ?: return@Row Label(WaveWords.line(wave.settings), 15, color = Ink.text2, lines = 2)
    val of = if (prep.need > 1) " · " + t("components.music.WavePrepNote.of", "ready" to minOf(prep.ready, prep.need), "need" to prep.need) else ""
    Label(t("components.music.WavePrepNote.preparing", "name" to (wave.starting ?: t("wave.title"))) + of, 15, color = Ink.text2, modifier = Modifier.weight(1f, false))
    IconButton(Ph.XCircle, t("common.cancel"), 20.dp, 32.dp, Ink.text2) { app.core.send("wave.cancel") }
}

/** Настроения строкой и кнопка остальных настроек. */
@Composable private fun MoodBar() = Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
    val s = app.player.now.wave.settings
    val wide = LocalWide.current
    Row(Modifier.weight(1f, !wide).graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent { drawContent(); if (!wide) drawRect(Brush.horizontalGradient(0.86f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn) }.horizontalScroll(rememberScrollState()).padding(start = pad - 8.dp, end = 24.dp), Arrangement.spacedBy(4.dp)) {
        WaveWords.moods.forEach { m ->
            val on = (s.mood ?: WaveMood.Any) == m
            Row(Modifier.tap(role = Role.RadioButton, shape = CircleShape) { app.player.setWave(s.copy(mood = m)) }.semantics { selected = on }.heightIn(48.dp).padding(horizontal = 8.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
                MoodDot(m, 10.dp); Label(t("wave.mood.${m.raw}"), 15, if (on) Medium else androidx.compose.ui.text.font.FontWeight.Normal, if (on) Ink.text1 else Ink.text3)
            }
        }
    }
    IconButton(Ph.SlidersHorizontal, t("pages.index.settings"), 22.dp, tint = Ink.text2, modifier = Modifier.padding(end = 3.dp)) { app.router.sheet = Sheet.Wave }
}
@Composable fun MoodDot(m: WaveMood, size: Dp) {
    val c = MoodPalette.spectrum.getValue(m.raw.takeIf { it in MoodPalette.spectrum } ?: "any").map { Color(it) }
    Box(Modifier.size(size).clip(CircleShape).then(if (m == WaveMood.Any) Modifier.background(Brush.sweepGradient(c + c.first())) else Modifier.background(c[1])))
}

/** Слова настроек волны (apps/ui/app/utils/wave-options.ts). */
object WaveWords {
    val moods = listOf(WaveMood.Any, WaveMood.Energetic, WaveMood.Happy, WaveMood.Calm, WaveMood.Sad)
    val activities = WaveActivity.entries - WaveActivity.Unknown
    val characters = WaveCharacter.entries - WaveCharacter.Unknown
    val languages = WaveLanguage.entries - WaveLanguage.Unknown

    /** «Знакомое и новое, для работы»: настроение уже видно в строке ниже. */
    fun line(s: WaveSettings): String {
        val w = "utils.waveOptions.summary"
        val lang = s.language ?: WaveLanguage.Any
        return listOfNotNull(t("$w.character.${(s.character ?: WaveCharacter.Mix).raw}"), s.activity?.takeIf { it != WaveActivity.Any }?.let { t("$w.activity.${it.raw}") }, if (lang == WaveLanguage.Any) t("wave.language.anyLong").lowercase() else t("$w.language.${lang.raw}")).joinToString(", ").replaceFirstChar { it.uppercase() }
    }
    fun short(s: WaveSettings) = listOfNotNull(
        s.activity?.takeIf { it != WaveActivity.Any }?.let { t("utils.waveOptions.short.activity.${it.raw}") }, s.mood?.takeIf { it != WaveMood.Any }?.let { t("utils.waveOptions.short.mood.${it.raw}") },
        s.language?.takeIf { it != WaveLanguage.Any }?.let { t("utils.waveOptions.short.language.${it.raw}") }, s.character?.takeIf { it != WaveCharacter.Mix }?.let { t("utils.waveOptions.short.character.${it.raw}") },
    )
    fun same(a: WaveSettings, b: WaveSettings) = norm(a) == norm(b)
    private fun norm(s: WaveSettings) = listOf(s.mood ?: WaveMood.Any, s.activity ?: WaveActivity.Any, s.character ?: WaveCharacter.Mix, s.language ?: WaveLanguage.Any)
    fun icon(name: String) = when (name) { "laptop" -> Ph.Laptop; "car" -> Ph.Car; "moon-stars" -> Ph.MoonStars; "coffee" -> Ph.Coffee; "barbell" -> Ph.Barbell; "sun-horizon" -> Ph.SunHorizon; "confetti" -> Ph.Confetti; "headphones" -> Ph.Headphones; "waves" -> Ph.Waves; "lightning" -> Ph.Lightning; "cloud-rain" -> Ph.CloudRain; "heart" -> Ph.Heart; "book-open" -> Ph.BookOpen; else -> Ph.Sparkle }
    fun iconFor(a: WaveActivity?) = when (a) { WaveActivity.Wake -> "sun-horizon"; WaveActivity.Road -> "car"; WaveActivity.Work -> "laptop"; WaveActivity.Sport -> "barbell"; WaveActivity.Rest -> "coffee"; WaveActivity.Sleep -> "moon-stars"; WaveActivity.Party -> "confetti"; else -> "sparkle" }
    /** Три первых сочетания завёл сервер — их имена переводятся. */
    fun preset(name: String) = when (name) { "Работа" -> t("utils.mixTitles.preset.work"); "Дорога" -> t("utils.mixTitles.preset.road"); "Ночь" -> t("utils.mixTitles.preset.night"); else -> name }
}

/** Настройки волны: сохранённые сочетания и четыре группы. */
@Composable fun WaveSettingsSheet() {
    val s = app.player.now.wave.settings
    val presets = remote<WavePresetList>("/api/wave/presets")
    val k = "components.music.SavedCombos."
    fun change(method: String, path: String, body: JsonElement, done: String? = null, name: String = "") = launch(k + "failed") { app.core.run(method, path, body); done?.let { app.show(k + it, "name" to name) }; presets.load() }
    fun menu(p: WavePreset) {
        app.router.sheet = Sheet.Items(WaveWords.preset(p.name)) {
            MenuRow(Ph.PencilSimple, t(k + "rename")) { app.router.ask = Ask(t(k + "editTitle"), yes = t(k + "done"), field = p.name, hint = t("components.music.PresetEditor.name")) { n -> change("PATCH", "/api/wave/presets/${p.id}", obj("name" to n)) } }
            MenuRow(Ph.ArrowsClockwise, t(k + "update")) { change("PATCH", "/api/wave/presets/${p.id}", obj("settings" to app.player.now.wave.settings.json())) }
            MenuRow(Ph.Trash, t(k + "remove"), tint = Ink.danger) {
                launch(k + "failed") { app.core.run("DELETE", "/api/wave/presets/${p.id}"); app.show(k + "removed", "name" to p.name) { change("POST", "/api/wave/presets", obj("name" to p.name, "icon" to p.icon, "settings" to p.settings.json())) }; presets.load() }
            }
        }
    }
    Column(Modifier.padding(horizontal = 24.dp), Arrangement.spacedBy(22.dp)) {
        presets.value?.items?.let { items ->
            Group(t("wave.preset.saved")) {
                items.forEach { p -> Choice(WaveWords.preset(p.name), WaveWords.same(p.settings, s), WaveWords.icon(p.icon), { menu(p) }) { app.router.sheet = null; WaveEngine.start(); app.player.startWave(p.settings) } }
                if (items.size < 24 && items.none { WaveWords.same(it.settings, s) }) Choice(t(k + "save"), false, Ph.Plus) {
                    app.router.ask = Ask(t(k + "saveTitle"), yes = t(k + "done"), field = WaveWords.short(s).take(2).joinToString(" · ").ifEmpty { t("utils.waveOptions.myWave") }, hint = t("components.music.PresetEditor.name")) { n ->
                        change("POST", "/api/wave/presets", obj("name" to n.take(40), "icon" to WaveWords.iconFor(s.activity), "settings" to s.copy(seed = null, tempo = null).json()), "savedToast", n)
                    }
                }
            }
        }
        Group("mood", WaveWords.moods, s.mood ?: WaveMood.Any) { s.copy(mood = it) }
        Group("activity", WaveWords.activities, s.activity ?: WaveActivity.Any) { s.copy(activity = it) }
        Group("character", WaveWords.characters, s.character ?: WaveCharacter.Mix) { s.copy(character = it) }
        Group("language", WaveWords.languages, s.language ?: WaveLanguage.Any) { s.copy(language = it) }
    }
}
@Composable private fun Group(title: String, content: @Composable () -> Unit) = Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { Label(title, 13, Medium, Ink.text3, Modifier.header()); Choices { content() } }
@Composable private fun <V : Raw> Group(key: String, all: List<V>, current: V, set: (V) -> WaveSettings) = Group(t("wave.$key.label")) { all.forEach { v -> Choice(t("wave.$key.${v.raw}"), v == current) { app.player.setWave(set(v)) } } }
