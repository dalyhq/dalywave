package rest.daly.wave.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.*

private const val K = "pages.jam._code."

/** «Слушать вместе» у друга: что играет у него, общая очередь, свои треки и тот же звук у себя. */
@Composable fun JamVisitScreen(code: String) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val visit = remember(code) { JamVisit(code, context.applicationContext, app, scope) }
    LaunchedEffect(visit) { visit.start() }
    DisposableEffect(visit) { onDispose { visit.close() } }
    // Включили свою музыку — чужая замолкает
    LaunchedEffect(app.player.isPlaying) { if (app.player.isPlaying && visit.listening != JamVisit.Listening.off) visit.silence() }
    val scroll = rememberScrollState()
    val inside = visit.phase == JamVisit.Phase.inside
    Column(Modifier.fillMaxSize().statusBarsPadding()) {
        Bar(if (inside) visit.view?.hostName ?: visit.invite?.hostName else null) { if (inside) TextButton(t(K + "leave")) { visit.leave { app.router.back() } } }
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = pad).padding(top = 8.dp, bottom = LocalBottom.current + 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            when (visit.phase) {
                JamVisit.Phase.loading -> Fill { Spinner() }
                JamVisit.Phase.ended -> Fill { EmptyState(Ph.Users, t(K + "endedTitle"), t(K + "endedText")) }
                JamVisit.Phase.removed -> Fill { EmptyState(Ph.Users, t(K + "removedTitle"), t(K + "removedText")) }
                JamVisit.Phase.join -> Join(visit)
                JamVisit.Phase.inside -> if (LocalWide.current) Row(horizontalArrangement = Arrangement.spacedBy(40.dp)) { Column(Modifier.width(300.dp)) { Now(visit) }; Column(Modifier.weight(1f)) { Queue(visit, scroll) } } else { Now(visit); Spacer(Modifier.height(24.dp)); Queue(visit, scroll) }
            }
        }
    }
}

@Composable private fun Join(visit: JamVisit) = Column(Modifier.widthIn(max = 400.dp).padding(top = 24.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) {
    val i = visit.invite
    var name by remember { mutableStateOf(i?.memberName ?: app.user?.name.orEmpty()) }
    val join = { if (name.isNotBlank()) visit.join(name) }
    Avatar(i?.hostName.orEmpty(), i?.hostAvatar, 96.dp)
    Label(t(K + "invite", "name" to i?.hostName.orEmpty()), 26, Bold, lines = 3, align = TextAlign.Center)
    Label(t(K + "inviteText"), 16, color = Ink.text2, lines = 4, align = TextAlign.Center)
    i?.current?.let { x -> JamLine(x) { PlayingBars(true) } }
    Field(name, t(K + "namePlaceholder"), onDone = join) { name = it.take(32) }
    SolidButton(t(K + "join"), busy = visit.busy, enabled = name.isNotBlank(), onClick = join)
}

@Composable private fun Now(visit: JamVisit) = Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
    val n = visit.now
    val x = n?.current?.track
    val skip = visit.view?.skip
    BoxWithConstraints(Modifier.widthIn(max = 300.dp).fillMaxWidth().aspectRatio(1f)) {
        Cover(x?.image, Modifier.fillMaxSize(), radius = 18.dp)
        visit.hearts.forEach { h -> key(h) { Heart(h, Modifier.align(Alignment.BottomStart).padding(start = maxWidth * h.x, bottom = 24.dp)) } }
    }
    Spacer(Modifier.height(16.dp))
    Label(x?.fullTitle ?: t(K + "silence"), 22, Bold, lines = 2, align = TextAlign.Center)
    Label(x?.artistLine ?: t(K + "silenceText", "name" to visit.view?.hostName.orEmpty()), 16, color = Ink.text2, lines = 2, align = TextAlign.Center)
    n?.current?.addedBy?.let { Note(t(K + "addedBy", "name" to it)) }
    if (n == null || x == null) return@Column
    var ms by remember { mutableIntStateOf(visit.positionMs()) }
    LaunchedEffect(n) { do { ms = visit.positionMs(); delay(500) } while (n.playing) }
    Progress(ms / n.durationMs.coerceAtLeast(1).toFloat(), Modifier.padding(top = 14.dp, bottom = 6.dp).semantics { contentDescription = t(K + "position") })
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) { Note(Format.clock(ms)); Note(if (!n.live) t(K + "hostAway") else if (!n.playing) t(K + "paused") else ""); Note(Format.clock(n.durationMs)) }
    Row(Modifier.fillMaxWidth().padding(top = 10.dp)) {
        Act(Ph.Heart, t(K + "like"), false) { visit.react() }
        Act(Ph.SkipForward, if (skip != null && skip.votes > 0) t(K + "skipVotes", "n" to skip.votes, "of" to skip.needed) else t(K + "skip"), skip?.voted == true, skip?.voted != true) { visit.skip() }
        if (visit.view?.settings?.guestsCanListen == true) Act(Ph.Headphones, t(K + when (visit.listening) { JamVisit.Listening.off -> "listenHere"; JamVisit.Listening.loading -> "connecting"; JamVisit.Listening.on -> "listeningHere"; JamVisit.Listening.unavailable -> "notReady" }), visit.listening != JamVisit.Listening.off) { visit.toggleListen() }
    }
}
@Composable private fun RowScope.Act(icon: Ph, title: String, on: Boolean, enabled: Boolean = true, act: () -> Unit) =
    Column(Modifier.weight(1f).heightIn(68.dp).tap(shape = RoundedCornerShape(16.dp), enabled = enabled, onClick = act), Arrangement.spacedBy(6.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
        val tint = if (on) accent() else Ink.text1
        Glyph(icon, 24.dp, tint); Note(title, color = tint, lines = 2, align = TextAlign.Center)
    }
/** Сердце с именем всплывает над обложкой. */
@Composable private fun Heart(h: JamVisit.Heart, modifier: Modifier) {
    val up = remember { Animatable(0f) }
    LaunchedEffect(h) { up.animateTo(1f, tween(2100)) }
    Column(modifier.graphicsLayer { translationY = -150.dp.toPx() * up.value }.alpha(1 - up.value).silent(), horizontalAlignment = Alignment.CenterHorizontally) { Glyph(Ph.HeartFill, 32.dp, Color.White); Label(h.name, 12, SemiBold, Color.White) }
}

@Composable private fun Queue(visit: JamVisit, scroll: ScrollState) {
    val v = visit.view ?: return
    var q by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<JamTrack>?>(null) }
    // Найденное — над клавиатурой: поле встаёт к верху экрана
    var y by remember { mutableFloatStateOf(0f) }
    var typing by remember { mutableStateOf(false) }
    val top = WindowInsets.statusBars.getTop(LocalDensity.current) + with(LocalDensity.current) { 56.dp.toPx() }
    LaunchedEffect(typing, found) { if (typing) { delay(350); scroll.animateScrollBy(y - top) } }
    LaunchedEffect(q) { if (q.trim().length < 2) { found = null; return@LaunchedEffect }; delay(350); visit.search(q.trim())?.let { found = it } }
    if (v.settings.guestsCanAdd) {
        Head("addTitle")
        SearchField(q, t(K + "searchPlaceholder"), Modifier.padding(vertical = 6.dp).onGloballyPositioned { y = it.positionInRoot().y }.onFocusChanged { typing = it.hasFocus }) { q = it }
        found?.let { list -> if (list.isEmpty()) Empty("nothingFound") else list.forEach { x -> JamLine(x) {
            when (visit.queued(x.id)) {
                true -> Note(t(K + "inQueue"))
                false -> Note(t(K + "waiting"))
                null -> IconButton(Ph.Plus, t(K + "add"), 20.dp, 44.dp, modifier = Modifier.offset(x = 12.dp), enabled = !visit.busy) { visit.add(x) }
            }
        } } }
    } else Empty("addingOff")
    val mine = v.mine.filter { it.status == JamRequestStatus.Pending }
    if (mine.isNotEmpty()) { Head("yourWaiting"); mine.forEach { JamLine(it.track, t(K + "waitingHost")) } }
    Head("next")
    val next = visit.now?.queue.orEmpty()
    if (next.isEmpty()) Empty("queueEmpty") else next.forEach { i -> JamLine(i.track, i.addedBy?.let { "${i.track.artistLine} · ${t(K + "addedBy", "name" to it)}" }) }
}
@Composable private fun Head(key: String) = Label(t(K + key), 20, Bold, modifier = Modifier.fillMaxWidth().padding(top = 14.dp, bottom = 4.dp).header())
@Composable private fun Empty(key: String) = Label(t(K + key), 15, color = Ink.text3, lines = 2, modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp))
@Composable private fun JamLine(x: JamTrack, text: String? = null, tail: @Composable () -> Unit = {}) = Line(x.fullTitle, text ?: x.artistLine, height = 60.dp, side = 0.dp, trailing = { tail() }) { Cover(x.image, size = 48.dp, radius = 8.dp) }
