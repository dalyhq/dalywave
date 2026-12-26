package rest.daly.wave.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.animation.core.spring
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*
import rest.daly.wave.system.Output

/** Верх и низ списка сходят на нет. */
fun Modifier.fadeEdges(top: Float = 0.04f, bottom: Float = 0.06f) = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent(); drawRect(Brush.verticalGradient(0f to Color.Transparent, top to Color.Black, 1 - bottom to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
}

/** Перестановка строк за ручку: пока тащат, соседние строки уступают место; отпустили — порядок уходит наружу. */
class Reorder(private val list: LazyListState, private val scope: CoroutineScope, private val haptic: HapticFeedback) {
    var key by mutableStateOf<Any?>(null); private set
    private var top by mutableFloatStateOf(0f)
    private fun row(k: Any?) = list.layoutInfo.visibleItemsInfo.firstOrNull { it.key == k }

    /** Взятая строка идёт за пальцем поверх остальных. */
    fun row(scope: LazyItemScope, k: Any): Modifier = if (key == k) Modifier.zIndex(1f).graphicsLayer { translationY = row(k)?.let { top - it.offset } ?: 0f } else with(scope) { Modifier.animateItem(null, spring(0.9f, 600f), null) }

    /** [swap] меняет местами две строки, если вторая тоже переставляется. */
    // Ручку придержали — это ещё не долгое нажатие на строку
    fun handle(k: Any, swap: (Any, Any) -> Boolean, done: () -> Unit) = Modifier.pointerInput(k) { awaitEachGesture { awaitFirstDown(false).consume() } }.pointerInput(k) {
        fun settle() {
            val me = row(key) ?: return
            val middle = top + me.size / 2
            val over = list.layoutInfo.visibleItemsInfo.firstOrNull { it.key != key && middle >= it.offset && middle < it.offset + it.size } ?: return
            // Список держится за верхнюю строку: без этого он поехал бы вместе с ней
            val keep = list.firstVisibleItemIndex.takeIf { it == me.index || it == over.index }
            if (swap(me.key, over.key)) { keep?.let { list.requestScrollToItem(it, list.firstVisibleItemScrollOffset) }; haptic.performHapticFeedback(HapticFeedbackType.SegmentTick) }
        }
        detectDragGestures(
            onDragStart = {
                key = k; top = row(k)?.offset?.toFloat() ?: 0f
                haptic.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                scope.launch {
                    // У края список листается сам
                    while (key == k) {
                        val me = row(k); val v = list.layoutInfo
                        val by = if (me == null) 0f else (top - v.viewportStartOffset - 60).coerceAtMost(0f) + (top + me.size + 60 - v.viewportEndOffset).coerceAtLeast(0f)
                        if (by != 0f) { list.scrollBy(by / 8); settle() }
                        withFrameNanos {}
                    }
                }
            },
            onDragEnd = { key = null; done() }, onDragCancel = { key = null; done() },
        ) { change, d -> change.consume(); top += d.y; settle() }
    }
}
@Composable fun rememberReorder(list: LazyListState): Reorder { val scope = rememberCoroutineScope(); val haptic = LocalHapticFeedback.current; return remember(list) { Reorder(list, scope, haptic) } }

/** Ручка строки: тянуть пальцем, а в TalkBack — действия «выше» и «ниже». */
@Composable fun Handle(order: Reorder, key: Any, label: String, swap: (Any, Any) -> Boolean, step: (Int) -> Unit, done: () -> Unit) {
    // Список под рукой могли перечитать: жест берёт то, что на экране сейчас, а не с чем строка появилась
    val swapNow by rememberUpdatedState(swap)
    val doneNow by rememberUpdatedState(done)
    Box(order.handle(key, { a, b -> swapNow(a, b) }) { doneNow() }.size(44.dp, 60.dp).semantics {
        contentDescription = label
        customActions = listOf(CustomAccessibilityAction(t("queue.up")) { step(-1); true }, CustomAccessibilityAction(t("queue.down")) { step(1); true })
    }, Alignment.Center) { Glyph(Ph.DotsSixVertical, 20.dp, Ink.text3) }
}
/** Поменять местами в своём списке. */
fun <T> MutableList<T>.swap(a: Int, b: Int): Boolean { if (a !in indices || b !in indices) return false; add(b, removeAt(a)); return true }

/** Очередь: добавленное вручную и что будет дальше. */
@Composable fun QueueView(side: Dp = 24.dp) {
    val q = app.player.queue
    val list = rememberLazyListState()
    val order = rememberReorder(list)
    val manual = remember(q.manual) { q.manual.toMutableStateList() }
    if (manual.isEmpty() && q.upcoming.isEmpty()) return Box(Modifier.fillMaxSize(), Alignment.Center) { EmptyState(Ph.Queue, t("queue.empty"), t("queue.emptyHint")) }
    fun at(k: Any) = manual.indexOfFirst { it.uid == k }
    LazyColumn(Modifier.fillMaxSize().fadeEdges(), list, inset(8.dp, 16.dp)) {
        if (manual.isNotEmpty()) item("manual") { Row(verticalAlignment = Alignment.CenterVertically) { Label(t("queue.manual"), 13, Medium, Ink.text3, Modifier.weight(1f).padding(start = side).header()); TextButton(t("queue.clear"), Modifier.padding(end = (side - 12.dp).coerceAtLeast(0.dp))) { app.player.clearManual() } } }
        items(manual, { it.uid }) { e ->
            Entry(e, side, order.row(this, e.uid).background(if (order.key == e.uid) Ink.ink3 else Color.Transparent)) {
                Handle(order, e.uid, t("pl.drag", "title" to e.track.title), { a, b -> manual.swap(at(a), at(b)) }, { app.player.run { val i = at(e.uid); if (i + it in manual.indices) move(i, i + it) } }) {
                    val from = q.manual.indexOf(e)
                    val to = at(e.uid)
                    if (from != to && from >= 0) app.player.move(from, to)
                }
            }
        }
        if (q.upcoming.isNotEmpty()) item("next") {
            val wave = app.player.now.wave.active
            Row(Modifier.heightIn(42.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(t(if (wave) "queue.fromWave" else "queue.fromContext"), 13, Medium, Ink.text3, Modifier.weight(1f).padding(start = side).header())
                // Волна не сохраняется сама — то, что в очереди сейчас, можно забрать в плейлист
                if (wave) TextButton(t("queue.saveAsPlaylist"), Modifier.padding(end = (side - 12.dp).coerceAtLeast(0.dp))) { saveQueue() }
            }
        }
        items(q.upcoming, { it.uid }) { e -> Entry(e, side, end = if (!e.suggested) null else ({ IconButton(Ph.Plus, t("player.suggestAdd"), 20.dp, 44.dp, Ink.text2) { app.player.keep(e) } })) }
        if (q.upcomingTotal > q.upcoming.size) item { Note(t("queue.andMore", "n" to q.upcomingTotal - q.upcoming.size), Modifier.padding(horizontal = side, vertical = 12.dp)) }
    }
}
@Composable private fun LazyItemScope.Entry(e: Entry, side: Dp, modifier: Modifier = Modifier, end: (@Composable () -> Unit)? = null) {
    val swipe = rememberSwipeToDismissBoxState()
    LaunchedEffect(swipe.currentValue) { if (swipe.currentValue == SwipeToDismissBoxValue.EndToStart) app.player.remove(e) }
    SwipeToDismissBox(swipe, { Box(Modifier.fillMaxSize().padding(end = side), Alignment.CenterEnd) { if (swipe.dismissDirection == SwipeToDismissBoxValue.EndToStart) Glyph(Ph.Trash, 22.dp, Ink.danger) } }, modifier, enableDismissFromStartToEnd = false) {
        val who = app.jam.addedBy(e.track.id)
        Row(
            Modifier.fillMaxWidth().tap(onLong = { app.router.sheet = Sheet.Menu(e.track, true) { app.player.remove(e) } }) { app.player.jump(e) }
                .semantics { customActions = listOf(CustomAccessibilityAction(t("track.removeFromQueue")) { app.player.remove(e); true }) }.heightIn(60.dp).padding(horizontal = side),
            Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
        ) {
            Cover(e.track.album?.image, size = 44.dp, radius = 10.dp)
            Column(Modifier.weight(1f)) { Label(e.track.fullTitle, 15, Medium); Note(if (e.suggested) "${t("player.suggested")} · ${e.track.artistLine}" else (if (who != null) t("jam.addedBy", "name" to who) else why(e.reason)).let { if (it == null) e.track.artistLine else "${e.track.artistLine} · $it" }) }
            Note(Format.clock(e.track.durationMs)); end?.let { Box(Modifier.offset(x = 12.dp)) { it() } }
        }
    }
}
private fun saveQueue() = launch("queue.saveFailed") {
    val q = app.player.queue
    val title = "${t("wave.title")} — ${java.time.LocalDate.now().format(java.time.format.DateTimeFormatter.ofPattern("d MMMM", Words.locale))}"
    app.core.api<PlaylistDetail>("POST", "/api/playlists", obj("title" to title, "trackIds" to (listOfNotNull(app.player.now.current) + q.manual + q.upcoming).map { it.track.id }.distinct()))
    app.library.load(); app.show("queue.saved", "title" to title)
}
/** Почему волна поставила трек: сервер присылает подпись по-русски (crates/server/src/reco/rank.rs). */
fun why(reason: String?): String? {
    if (reason.isNullOrEmpty() || Words.code == "ru") return reason?.ifEmpty { null }
    whyFixed[reason]?.let { return t("wave.why.$it") }
    // Незнакомая подпись на другом языке хуже, чем никакой
    val (start, key, arg) = whyNamed.firstOrNull { reason.startsWith(it.first) } ?: return null
    return t("wave.why.$key", arg to reason.removePrefix(start).removeSuffix(if (key == "query") "»" else ""))
}
private val whyFixed = mapOf("Давно не слушали" to "forgotten", "Новинка из подписок" to "newFollowed", "Вы часто слушаете" to "often", "Из любимого" to "favorite", "Популярное у слушателей" to "popular", "Редкая находка" to "rare", "Новое для тебя" to "newToYou")
private val whyNamed = listOf(Triple("Новинка: ", "newRelease", "name"), Triple("По запросу «", "query", "text"), Triple("Ещё ", "more", "name"), Triple("Похоже на ", "like", "name"))

// Устройства

fun deviceIcon(kind: ConnectKind?) = when (kind) { ConnectKind.Phone -> Ph.DeviceMobile; ConnectKind.Tablet -> Ph.DeviceTablet; ConnectKind.Laptop -> Ph.Laptop; ConnectKind.Desktop -> Ph.Desktop; ConnectKind.Tv -> Ph.Television; ConnectKind.Watch -> Ph.Watch; else -> Ph.Globe }

/** «Где играть»: свои устройства и вывод звука этого. */
@Composable fun DevicesSheet() {
    val context = LocalContext.current
    val now = app.player.now
    SheetTitle(t("devices.title"))
    app.player.devices.filter { !it.remote }.forEach { d ->
        val tint = if (d.active) accent() else Ink.text1
        Row(verticalAlignment = Alignment.CenterVertically) {
            Line(if (d.current) "${d.name} · ${t("devices.thisDevice")}" else d.name, t(if (d.active) (if (d.online) "connect.playingNow" else "connect.activeOffline") else if (d.online) "devices.onlineOne" else "devices.offline"), Modifier.weight(1f), 64.dp, 24.dp, tint, onClick = { app.player.select(d); app.router.sheet = null }) { Glyph(deviceIcon(d.kind), 24.dp, tint) }
            IconButton(Ph.DotsThreeVertical, t("devices.settings"), 22.dp, tint = Ink.text3, modifier = Modifier.padding(end = 12.dp)) {
                app.router.sheet = Sheet.Items(d.name) {
                    val fresh = app.player.devices.find { it.id == d.id } ?: d
                    Toggle(t("devices.mediaPlayer"), fresh.mediaPlayer, t("devices.mediaPlayerHint")) { app.player.update(d, "mediaPlayer" to it) }
                    Note(t(if (d.current) "devices.choiceHere" else "devices.choiceThere"), Modifier.padding(horizontal = 24.dp, vertical = 6.dp), lines = 3)
                    for ((c, key) in listOf(PlayChoice.Auto to "devices.choiceAuto", PlayChoice.Here to if (d.current) "devices.choiceSelf" else "devices.choiceOn", PlayChoice.There to "devices.choiceActive")) MenuRow(null, t(key), checked = fresh.choice == c, close = false) { app.player.update(d, "choice" to c) }
                }
            }
        }
    }
    if (now.device.mirrored && now.device.volume) Row(Modifier.padding(horizontal = 24.dp, vertical = 4.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Glyph(Ph.SpeakerHigh, 24.dp, Ink.text2)
        var drag by remember { mutableStateOf<Float?>(null) }
        Slider(drag ?: now.volume.toFloat(), { drag = it; app.player.volume(it.toDouble()) }, Modifier.weight(1f).semantics { contentDescription = t("player.volume") }, onValueChangeFinished = { drag = null }, colors = sliderColors())
    }
    // Как Jam в списке устройств Spotify: позвать друзей — рядом с выбором, где играть
    val jam = app.jam.jam
    val chevron: @Composable RowScope.() -> Unit = { Glyph(Ph.CaretRight, 18.dp, Ink.text3) }
    Line(t("jam.title"), jam?.guests?.size.let { n -> if (n == null) t("jam.hint") else if (n == 0) t("jam.running") else t("jam.withGuests", "n" to n) }, height = 64.dp, side = 24.dp, lines = 2, onClick = { app.router.sheet = Sheet.Jam }, trailing = chevron) { Glyph(Ph.UsersThree, 24.dp, if (jam != null) accent() else Ink.text1) }
    val party = app.party.active
    Line(t("party.title"), t(if (party) "party.running" else "party.hint"), height = 64.dp, side = 24.dp, lines = 2, onClick = { app.router.sheet = null; app.router.player = false; app.router.go(Route.Party) }, trailing = chevron) { Glyph(Ph.Confetti, 24.dp, if (party) accent() else Ink.text1) }
    Line(t("devices.outputs"), Output.name ?: t("devices.routesHint"), height = 64.dp, side = 24.dp, onClick = { Output.pick(context) }) { Glyph(Ph.Headphones, 24.dp) }
}
@Composable fun sliderColors() = SliderDefaults.colors(thumbColor = Ink.text1, activeTrackColor = Ink.text1, inactiveTrackColor = Ink.fill3, activeTickColor = Color.Transparent, inactiveTickColor = Color.Transparent)

@Composable fun SleepSheet() {
    val s = app.player.sleep
    SheetTitle(t("sound.sleep"), if (s.timer == "track") t("sound.endOfTrack") else s.endsAtMs?.let { t("format.duration.minutes", "m" to ((it - System.currentTimeMillis()) / 60_000).toInt().coerceAtLeast(1)) })
    listOf(5, 10, 15, 30, 45, 60, 90).forEach { m -> MenuRow(null, t("format.duration.minutes", "m" to m)) { app.player.sleep(obj("mode" to "minutes", "ms" to m * 60_000)) } }
    MenuRow(null, t("sound.endOfTrack"), checked = s.timer == "track") { app.player.sleep(obj("mode" to "track")) }
    if (s.timer != null) MenuRow(null, t("sound.sleepOff"), tint = Ink.danger) { app.player.sleep() }
}

// Текст песни

/** Текст песни сценой: текущая строка яркая, слова загораются по очереди, нажатие перематывает. */
@Composable fun LyricsView(side: Dp = 24.dp, size: Int = 27) {
    val id = app.player.track?.id ?: return
    val r = remote<TrackLyrics>("/api/tracks/$id/lyrics")
    val l = r.value
    val items = remember(l, app.player.duration) { l?.lines?.let { LyricItem.build(it, app.player.duration) } ?: emptyList() }
    Box(Modifier.fillMaxSize().semantics { contentDescription = t("components.music.LyricsView.region") }, Alignment.Center) {
        if (l == null) { r.error?.let { ErrorView(it) { r.load() } } ?: Spinner() }
        else if (l.kind == LyricsKind.Instrumental) EmptyState(Ph.Waveform, t("components.music.LyricsView.instrumental"))
        else if (l.kind == LyricsKind.Synced && items.isNotEmpty()) key(id) { Synced(items, side, size) }
        else if (!l.plain.isNullOrBlank()) Plain(l.plain, side)
        else EmptyState(Ph.MicrophoneStage, t("components.music.LyricsView.none"))
    }
}

@Composable private fun Synced(items: List<LyricItem>, side: Dp, size: Int) {
    val list = rememberLazyListState()
    val still = reduceMotion()
    val context = LocalContext.current
    var current by remember { mutableIntStateOf(-1) }
    // Человек листает сам: лента стоит до этого момента
    var handsOff by remember { mutableLongStateOf(0) }
    var free by remember { mutableStateOf(false) }
    LaunchedEffect(list) { list.interactionSource.interactions.collect { if (it is DragInteraction.Start) { handsOff = Long.MAX_VALUE; free = true } else if (it is DragInteraction.Stop || it is DragInteraction.Cancel) handsOff = System.currentTimeMillis() + 6000 } }
    LaunchedEffect(items) {
        var first = true
        while (true) {
            val next = items.indexOfLast { it.start <= app.player.positionMs() + LyricItem.LEAD }
            val back = free && System.currentTimeMillis() > handsOff
            if (back) free = false
            if (next != current || back) {
                current = next
                if (!free) (-list.layoutInfo.viewportSize.height * 26 / 100).let { top -> if (first || still) list.scrollToItem(next.coerceAtLeast(0), top) else list.animateScrollToItem(next.coerceAtLeast(0), top) }
                first = false
            }
            delay(80)
        }
    }
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize().fadeEdges(0.08f, 0.14f), list, PaddingValues(side, 90.dp, side, 240.dp), verticalArrangement = Arrangement.spacedBy((size * 0.8f).dp)) {
            itemsIndexed(items) { i, x -> Line(x, size, i == current, { if (x.kind == LyricItem.Kind.Line) lineMenu(x.main, context) }) { handsOff = 0; free = false; current = -1; app.player.seek(x.start.toInt()) } }
        }
        AnimatedVisibility(free && current >= 0, Modifier.align(Alignment.BottomCenter).padding(bottom = 10.dp), fadeIn(), fadeOut()) { SoftButton(t("components.music.LyricsView.back")) { handsOff = 0 } }
    }
}
/** Долгое нажатие на строку: отправить её вместе с песней или скопировать. */
private fun lineMenu(line: String, context: android.content.Context) {
    val x = app.player.track ?: return
    val text = "«$line»\n${x.fullTitle} — ${x.artistLine}\n${app.url("/track/${x.id}")}"
    app.router.sheet = Sheet.Items("«$line»") {
        MenuRow(Ph.ShareNetwork, t("components.music.LyricsView.shareLine")) { shareText(context, text) }
        MenuRow(Ph.CopySimple, t("components.music.LyricsView.copyLine")) { copy(context, text, "share.textCopied") }
    }
}
@Composable private fun Line(x: LyricItem, size: Int, on: Boolean, onLong: () -> Unit, onClick: () -> Unit) {
    val light by animateFloatAsState(if (on) 1f else 0.34f, tween(350))
    val scale by animateFloatAsState(if (on) 1f else 0.97f, tween(350))
    Column(Modifier.fillMaxWidth().tap(shape = RoundedCornerShape(10.dp), onLong = onLong, onClick = onClick).graphicsLayer { scaleX = scale; scaleY = scale; transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0f, 0.5f) }) {
        when (x.kind) {
            LyricItem.Kind.Line -> {
                val height = androidx.compose.ui.unit.TextUnit(1.2f, androidx.compose.ui.unit.TextUnitType.Em)
                if (on && x.words.isNotEmpty()) {
                    val ms = position(40).toDouble()
                    Label(buildAnnotatedString { x.words.forEachIndexed { i, w -> withStyle(SpanStyle(Color.White.copy(alpha = 0.38f + 0.62f * w.progress(ms)))) { append(if (i == 0) w.text else " ${w.text}") } } }, size, Bold, lines = 12, height = height)
                } else Label(x.main, size, Bold, Color.White.copy(alpha = light), lines = 12, height = height)
                if (x.backing.isNotEmpty()) Label(x.backing, size * 0.68f, SemiBold, Color.White.copy(alpha = light * 0.7f), Modifier.padding(top = 6.dp), 6)
            }
            LyricItem.Kind.Pause -> {
                // Проигрыш: три точки наполняются до следующей строки
                val part = if (on) ((position(50) - x.start) / (x.end - x.start).coerceAtLeast(1.0)).toFloat().coerceIn(0f, 1f) else 0f
                Row(Modifier.height(26.dp).alpha(if (on) 1f else 0.35f).semantics { contentDescription = t("components.music.LyricsView.break") }, Arrangement.spacedBy(9.dp), Alignment.CenterVertically) { for (i in 0..2) Box(Modifier.size(11.dp).clip(CircleShape).background(Color.White.copy(alpha = 0.25f + 0.75f * (part * 3 - i).coerceIn(0f, 1f)))) }
            }
            LyricItem.Kind.End -> Spacer(Modifier.height(1.dp))
        }
    }
}
@Composable private fun Plain(text: String, side: Dp) = LazyColumn(Modifier.fillMaxSize().fadeEdges(), contentPadding = PaddingValues(side, 24.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
    val seen = mutableSetOf<String>()
    text.replace("\r", "").split(Regex("\n\\s*\n")).map { s -> s.lines().map { it.trim() }.filter { it.isNotEmpty() } }.filter { it.isNotEmpty() }.forEach { lines ->
        // Повтор припева свёрнут в одно слово
        val again = !seen.add(lines.joinToString("").lowercase().filter { it.isLetterOrDigit() }) && lines.size > 1
        item { if (again) Label(t("components.music.LyricsView.chorus"), 15, Medium, Ink.text3) else Label(lines.joinToString("\n"), 21, SemiBold, Color.White.copy(alpha = 0.88f), lines = 60) }
    }
}
