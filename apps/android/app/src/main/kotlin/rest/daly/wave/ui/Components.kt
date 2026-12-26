package rest.daly.wave.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asComposePath
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.app.PlayFrom
import rest.daly.wave.app.Route
import rest.daly.wave.app.Sheet
import rest.daly.wave.app.app
import rest.daly.wave.core.*

// Состояния: пусто, ошибка, ожидание

/** Быстрый ответ приходит раньше, чем колесо успеет мелькнуть. */
@Composable fun Spinner(modifier: Modifier = Modifier) {
    var visible by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { delay(350); visible = true }
    Box(modifier.size(32.dp)) { if (visible) CircularProgressIndicator(Modifier.fillMaxSize(), Ink.text3, 2.5.dp) }
}
@Composable fun EmptyState(icon: Ph, title: String, text: String? = null, action: @Composable () -> Unit = {}) =
    Column(Modifier.fillMaxWidth().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Glyph(icon, 36.dp, Ink.text3)
        Label(title, 18, SemiBold, modifier = Modifier.padding(top = 12.dp).widthIn(max = 340.dp), lines = 3, align = TextAlign.Center)
        if (text != null) Label(text, 15, color = Ink.text2, modifier = Modifier.padding(top = 6.dp).widthIn(max = 340.dp), lines = 8, align = TextAlign.Center)
        Spacer(Modifier.height(16.dp)); action()
    }
@Composable fun ErrorView(e: CoreError, retry: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    EmptyState(
        if (e.isNetwork) Ph.WifiSlash else Ph.WarningCircle, t(if (e.status == 404) "common.notFound" else if (e.isNetwork) "common.offline" else "common.loadFailed"),
        if (e.isNetwork) null else t(if (e.status == 404) "common.notFoundText" else "common.loadFailedText"),
    ) { if (e.status != 404) SoftButton(t("common.retry")) { scope.launch { retry() } } }
}

// Устройство экрана

/** Экран списком: заголовок, действия справа и содержимое под панелью. */
@Composable fun Page(title: String?, back: Boolean = true, state: LazyListState = rememberLazyListState(), actions: @Composable RowScope.() -> Unit = {}, content: LazyListScope.() -> Unit) =
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        Bar(title, back, actions)
        LazyColumn(Modifier.fillMaxSize(), state, inset(bottom = LocalBottom.current + 24.dp), content = content)
    }
@Composable fun Bar(title: String?, back: Boolean = true, actions: @Composable RowScope.() -> Unit = {}) =
    Row(Modifier.fillMaxWidth().heightIn(56.dp).padding(start = if (back) 4.dp else pad, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (back) IconButton(Ph.CaretLeft, t("nav.back")) { app.router.back() }
        Label(title.orEmpty(), 20, Bold, modifier = Modifier.weight(1f).padding(start = 4.dp).header())
        actions()
    }
/** Большой заголовок вкладки по макету. */
@Composable fun BigTitle(text: String, actions: @Composable RowScope.() -> Unit = {}) =
    Row(Modifier.fillMaxWidth().statusBarsPadding().heightIn(56.dp).padding(start = pad, end = pad - 8.dp), verticalAlignment = Alignment.CenterVertically) { Label(text, 34, Bold, modifier = Modifier.weight(1f).header()); actions() }

/** Заголовок раздела; со стрелкой, если ведёт дальше. */
@Composable fun Section(title: String, modifier: Modifier = Modifier, onClick: (() -> Unit)? = null) =
    Row(modifier.fillMaxWidth().then(if (onClick != null) Modifier.tap(onClick = onClick) else Modifier).padding(horizontal = pad, vertical = 6.dp).header(), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Label(title, 20, Bold); if (onClick != null) Glyph(Ph.CaretRightBold, 14.dp, Ink.text3)
    }
/** Мелкий заголовок группы. */
@Composable fun Caption(text: String, modifier: Modifier = Modifier) = Label(text, 13, Medium, Ink.text3, modifier.padding(horizontal = pad).header())

/** Полка: заголовок и карточки в ряд, края карточек уходят за экран. */
@Composable fun <T> Shelf(title: String, items: List<T>, onClick: (() -> Unit)? = null, item: @Composable LazyItemScope.(T, Dp) -> Unit) = Column(Modifier.padding(top = 20.dp)) {
    Section(title, onClick = onClick)
    val wide = LocalWide.current
    LazyRow(contentPadding = inset(side = pad), horizontalArrangement = Arrangement.spacedBy(if (wide) 20.dp else 14.dp), modifier = Modifier.padding(top = 6.dp)) { itemsIndexed(items) { _, x -> item(x, if (wide) 164.dp else 148.dp) } }
}
/** Сетка карточек: на телефоне две в ряд, шире — сколько поместится. */
fun <T> LazyListScope.grid(items: List<T>, card: @Composable (T) -> Unit) = item {
    BoxWithConstraints(Modifier.padding(horizontal = pad)) {
        val gap = if (LocalWide.current) 20.dp else 14.dp
        val n = if (LocalWide.current) ((maxWidth + gap) / (158.dp + gap)).toInt().coerceAtLeast(2) else 2
        Column(verticalArrangement = Arrangement.spacedBy(20.dp)) {
            items.chunked(n).forEach { line -> Row(horizontalArrangement = Arrangement.spacedBy(gap)) { line.forEach { Box(Modifier.weight(1f)) { card(it) } }; repeat(n - line.size) { Spacer(Modifier.weight(1f)) } } }
        }
    }
}

/** Карточка: обложка и две строки. */
@Composable fun Card(title: String, subtitle: String, size: Dp? = null, centered: Boolean = false, onLong: (() -> Unit)? = null, onClick: () -> Unit, art: @Composable () -> Unit) =
    Column((if (size != null) Modifier.width(size) else Modifier.fillMaxWidth()).tap(shape = RoundedCornerShape(12.dp), onLong = onLong, onClick = onClick), horizontalAlignment = if (centered) Alignment.CenterHorizontally else Alignment.Start) {
        art()
        Label(title, 14, Medium, modifier = Modifier.padding(top = 9.dp))
        Note(subtitle)
    }
@Composable fun AlbumCard(a: AlbumSummary, size: Dp? = null, subtitle: String? = null) = Card(a.title, subtitle ?: a.artist.name, size, onLong = { albumMenu(a) }, onClick = { app.router.go(Route.Album(a.id)) }) { Cover(a.image, size = size) }
@Composable fun ArtistCard(a: ArtistSummary, size: Dp? = null) = Card(a.name, t("pages.artist._id.title"), size, true, onLong = { artistMenu(a) }, onClick = { app.router.go(Route.Artist(a.id)) }) { Cover(a.image, size = size, round = true, icon = Ph.User) }
@Composable fun PlaylistCard(p: PlaylistSummary, size: Dp? = null, context: android.content.Context = androidx.compose.ui.platform.LocalContext.current) = Card(p.name, p.kindLine, size, onLong = { playlistMenu(p, context) }, onClick = { app.router.go(Route.Playlist(p.id)) }) { PlaylistCover(p, size = size) }
@Composable fun TrackCard(x: Track, size: Dp? = null) = Card(x.title, x.artistLine, size, onLong = { app.router.sheet = Sheet.Menu(x) }, onClick = { app.player.play(listOf(x), PlayFrom(title = x.title)) }) { Cover(x.album?.image, size = size) }
@Composable fun ShelfCard(item: ShelfItem, size: Dp) = when (item) {
    is ShelfItem.Album -> AlbumCard(item.v, size); is ShelfItem.Artist -> ArtistCard(item.v, size); is ShelfItem.Playlist -> PlaylistCard(item.v, size); is ShelfItem.Track -> TrackCard(item.v, size); is ShelfItem.Unknown -> {}
}

/** Имя подборки переводится: сервер присылает его по-русски. */
val PlaylistSummary.name get() = mixTitle(title)
val PlaylistSummary.kindLine get() = t(when (kind) { PlaylistKind.User, PlaylistKind.System -> "pages.library.kind.playlist"; PlaylistKind.Smart -> "pages.library.kind.smart"; else -> "pages.library.kind.mix" })
val PlaylistSummary.line get() = "$kindLine · ${Format.count(tracksCount, "track")}"
fun mixTitle(title: String): String {
    if (Words.code == "ru") return title
    Regex("""^Микс дня (\d+)$""").find(title)?.let { return t("utils.mixTitles.dailyMix", "n" to it.groupValues[1]) }
    return when (title) { "Открытия недели" -> t("utils.mixTitles.title.discover_weekly"); "На повторе" -> t("utils.mixTitles.title.on_repeat"); "Старые хиты на повторе" -> t("utils.mixTitles.title.repeat_rewind"); else -> title }
}

// Строки

/** Столбики у играющего трека. */
@Composable fun PlayingBars(playing: Boolean, color: Color = accent(), modifier: Modifier = Modifier) {
    val still = reduceMotion()
    var time by remember { mutableFloatStateOf(0f) }
    if (playing && !still) LaunchedEffect(Unit) { while (true) { withFrameNanos { time = it / 1_000_000 % 1_000_000 / 1000f }; delay(33) } }
    Canvas(modifier.size(14.dp)) {
        val w = 3.dp.toPx()
        listOf(5.1f, 6.7f, 4.3f).forEachIndexed { i, f ->
            val h = (if (playing) 4 + 10 * (0.5f + 0.5f * sin(time * f + i * 1.9f)) else 4f).dp.toPx()
            drawRoundRect(color, androidx.compose.ui.geometry.Offset(i * 5.5.dp.toPx(), size.height - h), androidx.compose.ui.geometry.Size(w, h), androidx.compose.ui.geometry.CornerRadius(w / 2))
        }
    }
}

/** Строка трека по макету: обложка 52 или номер, название, исполнитель, сердце и меню. */
@Composable fun TrackRow(x: Track, number: Int? = null, subtitle: String? = null, showTime: Boolean = false, side: Dp = pad, menu: Sheet = Sheet.Menu(x), picked: Boolean? = null, onClick: () -> Unit) {
    val playing = app.player.track?.id == x.id
    val offline = app.library.offline
    val saved = app.library.downloads[x.id]?.state
    val dim = app.library.status(x) == AudioStatus.Unavailable || (!offline.online && saved != "ready" && !offline.synced)
    val liked = app.library.isLiked(x)
    Row(
        Modifier.fillMaxWidth().alpha(if (dim) 0.45f else 1f).tap(onLong = if (picked != null) null else ({ app.router.sheet = if (menu is Sheet.Menu) menu.copy(listen = true) else menu }), onClick = onClick).heightIn(64.dp).padding(start = side).semantics { selected = picked ?: playing },
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        if (number != null) Box(Modifier.width(28.dp), Alignment.Center) { if (playing) PlayingBars(app.player.isPlaying) else Label(number.toString(), 15, color = Ink.text3) } else Cover(x.album?.image, size = 52.dp)
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(x.fullTitle, 15, Medium, if (playing) accent() else Ink.text1, Modifier.weight(1f, false))
                if (x.explicit) Explicit()
            }
            Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) {
                when (saved) { "ready" -> Glyph(Ph.ArrowCircleDownFill, 13.dp, Ink.success, t("offline.track.ready")); "downloading", "queued" -> Glyph(Ph.ArrowCircleDown, 13.dp, Ink.text3, t("offline.track.queued")) }
                Note(subtitle ?: x.artistLine)
            }
        }
        if (playing && number == null) PlayingBars(app.player.isPlaying)
        if (liked) Glyph(Ph.HeartFill, 18.dp, accent(), t("player.liked"))
        if (showTime || LocalWide.current) Note(Format.clock(x.durationMs))
        val end = Modifier.padding(end = (side - 9.dp).coerceAtLeast(0.dp))
        if (picked != null) Box(end.size(40.dp), Alignment.Center) { Glyph(if (picked) Ph.CheckCircleFill else Ph.Circle, 24.dp, if (picked) accent() else Ink.text3) }
        else IconButton(Ph.DotsThreeVertical, t("common.more"), 22.dp, 40.dp, Ink.text3, end) { app.router.sheet = menu }
    }
}
@Composable fun Explicit() = Box(Modifier.size(14.dp).clip(RoundedCornerShape(3.dp)).background(Ink.fill3).semantics { contentDescription = t("common.explicit") }, Alignment.Center) { Label("E", 9, Bold, Ink.text3, Modifier.silent()) }

/** Строка списка: картинка, две строки, что-нибудь справа. */
@Composable fun Line(title: String, subtitle: String? = null, modifier: Modifier = Modifier, height: Dp = 72.dp, side: Dp = pad, tint: Color = Ink.text1, lines: Int = 1, onLong: (() -> Unit)? = null, onClick: (() -> Unit)? = null, trailing: @Composable RowScope.() -> Unit = {}, art: @Composable () -> Unit = {}) =
    Row(modifier.fillMaxWidth().then(if (onClick != null) Modifier.tap(onLong = onLong, onClick = onClick) else Modifier).heightIn(height).padding(horizontal = side, vertical = 6.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        art()
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) { Label(title, 15, Medium, tint, lines = lines); if (!subtitle.isNullOrEmpty()) Note(subtitle, lines = lines) }
        trailing()
    }
@Composable fun AlbumLine(a: AlbumSummary, subtitle: String = a.artist.name) = Line(a.title, subtitle, onLong = { albumMenu(a) }, onClick = { app.router.go(Route.Album(a.id)) }) { Cover(a.image, size = 56.dp) }
@Composable fun ArtistLine(a: ArtistSummary, subtitle: String = t("pages.artist._id.title")) = Line(a.name, subtitle, onLong = { artistMenu(a) }, onClick = { app.router.go(Route.Artist(a.id)) }) { Cover(a.image, size = 56.dp, round = true, icon = Ph.User) }

/** Строка меню или настройки: значок, слово и что-нибудь справа. */
@Composable fun MenuRow(icon: Ph?, title: String, subtitle: String? = null, tint: Color = Ink.text1, checked: Boolean? = null, enabled: Boolean = true, close: Boolean = true, trailing: @Composable () -> Unit = {}, onClick: () -> Unit) =
    Row(Modifier.fillMaxWidth().alpha(if (enabled) 1f else 0.4f).tap(enabled = enabled) { if (close) app.router.sheet = null; onClick() }.heightIn(54.dp).padding(horizontal = 24.dp, vertical = 7.dp).then(if (checked != null) Modifier.semantics { selected = checked } else Modifier), Arrangement.spacedBy(18.dp), Alignment.CenterVertically) {
        icon?.let { Glyph(it, 23.dp, if (tint == Ink.text1) Ink.text2 else tint) }
        Column(Modifier.weight(1f)) { Label(title, 16, color = tint, lines = 2); subtitle?.let { Note(it, lines = 3) } }
        if (checked == true) Glyph(Ph.Check, 20.dp, accent())
        trailing()
    }
@Composable fun Toggle(title: String, on: Boolean, subtitle: String? = null, enabled: Boolean = true, change: (Boolean) -> Unit) =
    Row(Modifier.fillMaxWidth().tap(role = Role.Switch, enabled = enabled) { change(!on) }.semantics { toggleableState = if (on) ToggleableState.On else ToggleableState.Off }.heightIn(60.dp).padding(horizontal = pad, vertical = 8.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Label(title, 16, lines = 2); subtitle?.let { Note(it, lines = 6) } }
        Switch(on, null, Modifier.silent(), enabled = enabled, colors = SwitchDefaults.colors(checkedTrackColor = accent(), checkedThumbColor = Color.White, uncheckedTrackColor = Ink.fill3, uncheckedBorderColor = Color.Transparent, uncheckedThumbColor = Ink.text2))
    }

/** Вкладки словами: выбранная ярче, без подложек. */
@Composable fun <T> TextTabs(items: List<Pair<T, String>>, selected: T, side: Dp = pad, modifier: Modifier = Modifier, lead: @Composable () -> Unit = {}, select: (T) -> Unit) =
    Row(modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = side - 6.dp).height(48.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        lead()
        items.forEach { (v, name) ->
            val on = v == selected
            Box(Modifier.fillMaxHeight().tap(role = Role.Tab, shape = CircleShape) { select(v) }.semantics { this.selected = on }.padding(horizontal = 6.dp), Alignment.Center) { Label(name, 16, if (on) SemiBold else Medium.let { androidx.compose.ui.text.font.FontWeight.Normal }, if (on) Ink.text1 else Ink.text3) }
        }
    }

/** Выбор в настройках волны и похожих местах: капсула, выбранная — белая. */
@Composable fun Choice(text: String, on: Boolean, icon: Ph? = null, onLong: (() -> Unit)? = null, onClick: () -> Unit) =
    Row(Modifier.clip(CircleShape).background(if (on) Ink.text1 else Ink.fill3).tap(role = Role.RadioButton, onLong = onLong, onClick = onClick).semantics { selected = on }.heightIn(40.dp).padding(horizontal = 16.dp, vertical = 6.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        val ink = if (on) Ink.onLight else Ink.text1
        icon?.let { Glyph(it, 17.dp, ink) }; Label(text, 15, Medium, ink)
    }
@Composable fun Choices(modifier: Modifier = Modifier, content: @Composable () -> Unit) = FlowRow(modifier, Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) { content() }

/** Поле ввода: серая капсула без рамки. */
@Composable fun Field(value: String, hint: String, modifier: Modifier = Modifier, lines: Int = 1, keyboard: KeyboardOptions = KeyboardOptions.Default, secret: Boolean = false, look: VisualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None, onDone: (() -> Unit)? = null, change: (String) -> Unit) =
    BasicTextField(
        value, change, modifier.fillMaxWidth().clip(RoundedCornerShape(if (lines > 1) 18.dp else 26.dp)).background(Ink.fill3).heightIn(52.dp).padding(horizontal = 18.dp, vertical = 14.dp).semantics { contentDescription = hint },
        textStyle = TextStyle(Ink.text1, 16.sp, fontFamily = Onest), cursorBrush = SolidColor(accent()), singleLine = lines == 1, minLines = lines, maxLines = if (lines == 1) 1 else 12, keyboardOptions = keyboard,
        keyboardActions = onDone?.let { KeyboardActions { it() } } ?: KeyboardActions.Default,
        visualTransformation = look,
    ) { inner -> Box(contentAlignment = if (lines == 1) Alignment.CenterStart else Alignment.TopStart) { if (value.isEmpty()) Label(hint, 16, color = Ink.text3, lines = lines, modifier = Modifier.silent()); inner() } }

/** Полоса доли. */
@Composable fun Progress(part: Float, modifier: Modifier = Modifier, color: Color = Ink.text1, height: Dp = 4.dp) =
    Canvas(modifier.fillMaxWidth().height(height)) {
        val r = androidx.compose.ui.geometry.CornerRadius(size.height / 2)
        drawRoundRect(color.copy(alpha = 0.16f), cornerRadius = r)
        if (part > 0) drawRoundRect(color, size = size.copy(width = (size.width * part.coerceIn(0f, 1f)).coerceAtLeast(size.height)), cornerRadius = r)
    }

/** Уведомления внизу: коротко, с отменой или действием. */
@Composable fun Toasts(modifier: Modifier = Modifier) = Column(modifier.widthIn(max = 460.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(8.dp)) {
    HookBar()
    app.toasts.forEach { x ->
        key(x.id) {
            var seen by remember { mutableStateOf(false) }
            LaunchedEffect(Unit) { seen = true }
            AnimatedVisibility(seen, enter = fadeIn() + slideInVertically { it / 2 }, exit = fadeOut() + slideOutVertically { it / 2 }) {
                fun words(key: String, args: Map<String, kotlinx.serialization.json.JsonElement>?) = t(key, *args.orEmpty().map { it.key to it.value.text }.toTypedArray())
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Ink.sheetSolid).border(1.dp, Ink.line, RoundedCornerShape(16.dp)).tap(t("common.close")) { app.dismiss(x.id) }.semantics { liveRegion = LiveRegionMode.Polite }.padding(start = 18.dp, end = 6.dp).heightIn(52.dp), verticalAlignment = Alignment.CenterVertically) {
                    Label(words(x.key, x.args), 15, Medium, modifier = Modifier.weight(1f).padding(vertical = 10.dp), lines = 3)
                    x.action?.let { a -> TextButton(words(a.key, a.args), color = accent()) { app.act(a.id, x) } } ?: x.undo?.let { u -> TextButton(t("common.undo"), color = accent()) { app.act(u, x) } } ?: Spacer(Modifier.width(12.dp))
                }
            }
        }
    }
}

/** Плашка над плеером, пока звучит припев. */
@Composable private fun HookBar() {
    val x = app.hook.track ?: return
    val title = t("hook.title")
    var part by remember(x.id) { mutableFloatStateOf(0f) }
    LaunchedEffect(x.id) { while (true) withFrameNanos { part = app.hook.part() } }
    val color = accent()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Ink.sheetSolid).border(1.dp, Ink.line, RoundedCornerShape(18.dp)).pointerInput(Unit) {}
            .drawWithContent { drawContent(); drawRect(color, Offset(0f, size.height - 2.dp.toPx()), Size(size.width * part, 2.dp.toPx())) }
            .semantics { paneTitle = title }.padding(start = 10.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        Cover(x.album?.image, size = 44.dp, radius = 8.dp)
        Column(Modifier.weight(1f)) { Label(x.title, 15, Medium); Note(x.artistLine) }
        TextButton(t("hook.play")) { app.hook.listen() }
        IconButton(Ph.X, t("hook.close"), 18.dp, 40.dp, Ink.text3) { app.hook.stop() }
    }
}

/** Знак DalyWave: волна-«W». */
fun markPath(size: Float) = android.graphics.Path().apply {
    val s = size / 100
    moveTo(16 * s, 31 * s); cubicTo(18.83f * s, 37.33f * s, 27.33f * s, 67.33f * s, 33 * s, 69 * s); cubicTo(38.67f * s, 70.67f * s, 44.33f * s, 41 * s, 50 * s, 41 * s)
    cubicTo(55.67f * s, 41 * s, 61.33f * s, 70.67f * s, 67 * s, 69 * s); cubicTo(72.67f * s, 67.33f * s, 81.17f * s, 37.33f * s, 84 * s, 31 * s)
}
@Composable fun Mark(size: Dp, color: Color = Ink.text1, modifier: Modifier = Modifier) = Canvas(modifier.size(size)) {
    drawPath(markPath(this.size.minDimension).asComposePath(), color, style = Stroke(this.size.minDimension * 0.115f, cap = StrokeCap.Round))
}
