package rest.daly.wave.ui

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay
import kotlinx.coroutines.launch
import rest.daly.wave.api.TrackAnalysis
import rest.daly.wave.api.obj
import rest.daly.wave.app.*
import rest.daly.wave.core.Steps
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.fullTitle
import rest.daly.wave.core.t
import rest.daly.wave.system.Push
import kotlin.coroutines.cancellation.CancellationException

@Composable fun Root() {
    val size = LocalWindowInfo.current.containerSize
    val width = with(LocalDensity.current) { size.width.toDp() }
    CompositionLocalProvider(LocalWide provides (width >= 600.dp)) {
        if (!booted) return@CompositionLocalProvider Box(Modifier.fillMaxSize().background(androidx.compose.ui.res.colorResource(rest.daly.wave.R.color.night)), Alignment.Center) { Mark(64.dp, androidx.compose.ui.graphics.Color(0xFFF3F5F9)) }
        DalyTheme {
            val view = LocalView.current
            val dark = !LocalLight.current || app.router.player || app.router.top.let { it is Route.Discover || it is Route.Rewind || it is Route.Party }
            SideEffect { (view.context as? Activity)?.window?.let { w -> WindowCompat.getInsetsController(w, view).run { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark } } }
            Rhythm()
            val here = if (app.phase != Phase.ready) app.phase.name else if (app.router.player) "player" else app.router.top.kind
            LaunchedEffect(here) { Steps.screen(here) }
            LaunchedEffect(app.phase) { if (app.phase == Phase.ready) Push.ready() }
            Box(Modifier.fillMaxSize().background(Ink.ink1)) {
                AnimatedContent(app.phase, transitionSpec = { fadeIn(tween(300)) togetherWith fadeOut(tween(200)) }) { phase ->
                    when (phase) {
                        Phase.starting -> Box(Modifier.fillMaxSize(), Alignment.Center) { Mark(64.dp) }
                        Phase.server -> ServerScreen()
                        Phase.login -> LoginScreen()
                        Phase.waiting -> WaitingScreen()
                        Phase.ready -> Shell(width >= 1000.dp)
                        Phase.broken -> Box(Modifier.fillMaxSize(), Alignment.Center) { EmptyState(Ph.Warning, t("common.crashed"), app.broken) }
                    }
                }
                if (app.phase != Phase.ready) Toasts(Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 12.dp))
                SheetHost(); AskHost()
            }
        }
    }
}

/** Волна живёт в такт играющему треку, а не только на громкое. */
@Composable private fun Rhythm() {
    val player = app.player
    LaunchedEffect(player.isPlaying) { WaveEngine.playing = player.isPlaying }
    LaunchedEffect(player.now.wave.settings.mood) { WaveEngine.setMood(player.now.wave.settings.mood?.raw ?: "any") }
    LaunchedEffect(player.track?.id) {
        WaveEngine.grid = null
        val a = runCatching { app.core.call<TrackAnalysis?>("analysis", obj("trackId" to (player.track?.id ?: return@LaunchedEffect))) }.getOrNull() ?: return@LaunchedEffect
        a.bpm?.let { WaveEngine.grid = WaveEngine.Grid(it, (a.downbeatsMs.firstOrNull() ?: a.beatsMs.firstOrNull() ?: 0).toDouble(), player::positionMs) }
    }
}

/** Приложение после входа: разделы, мини-плеер и полный плеер поверх. */
@Composable private fun Shell(side: Boolean) {
    val wide = LocalWide.current
    val router = app.router
    val hasTrack = app.player.track != null
    val full = router.top.let { it is Route.Discover || it is Route.Rewind || it is Route.Party }
    val typing = WindowInsets.isImeVisible
    val column = side && Prefs.sidePlayer && hasTrack && !full
    val nav = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    // Последние строки списка и сообщения не должны прятаться под клавиатурой
    val keys = WindowInsets.imeAnimationTarget.asPaddingValues().calculateBottomPadding()
    val dock = if (typing) keys else if (full) 0.dp else if (wide) (if (hasTrack && !column) 84.dp else 0.dp) + nav else Dock.height(hasTrack) + nav
    Box(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxSize()) {
            if (wide && !full) Sidebar()
            Box(Modifier.weight(1f).fillMaxHeight()) {
                CompositionLocalProvider(LocalBottom provides dock) { Stacks() }
                Column(Modifier.align(Alignment.BottomCenter), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
                    Toasts()
                    if (full || typing) Spacer(Modifier.navigationBarsPadding().imePadding().height(1.dp)) else if (!wide) Dock.Content(hasTrack) else if (hasTrack && !column) PlayerBar(Modifier.navigationBarsPadding().padding(bottom = 12.dp)) else Spacer(Modifier.navigationBarsPadding())
                }
            }
            if (column) SidePlayer()
        }
        PlayerOverlay()
    }
}

/** У каждой вкладки свой стек экранов; вернулись на вкладку — всё там же. */
@Composable private fun Stacks() {
    val holder = rememberSaveableStateHolder()
    val router = app.router
    if (router.tab != Tab.home && router.stack().size == 1) BackHandler { router.tab = Tab.home }
    holder.SaveableStateProvider(router.tab) {
        NavDisplay(
            router.stack(), Modifier.fillMaxSize(), onBack = router::back,
            transitionSpec = { fadeIn(tween(220)) + slideInHorizontally(tween(260)) { it / 12 } togetherWith fadeOut(tween(120)) },
            popTransitionSpec = { fadeIn(tween(200)) togetherWith fadeOut(tween(160)) + slideOutHorizontally(tween(220)) { it / 12 } },
            entryProvider = { route -> NavEntry(route) { Box(Modifier.fillMaxSize().background(Ink.ink1)) { Screen(it) } } },
        )
    }
}
@Composable private fun Screen(r: Route) = when (r) {
    is Route.Root -> when (r.tab) { Tab.home -> HomeScreen(); Tab.library -> LibraryScreen(); Tab.friends -> FriendsScreen(); Tab.search -> SearchScreen() }
    is Route.Album -> AlbumScreen(r.id)
    is Route.Artist -> ArtistScreen(r.id)
    is Route.Playlist -> PlaylistScreen(r.id)
    is Route.Friend -> FriendScreen(r.id)
    is Route.Folder -> FolderScreen(r.id)
    is Route.Chart -> ChartScreen(r.id)
    is Route.Describe -> DescribeScreen(r.text)
    is Route.Rewind -> RewindScreen(r.year)
    is Route.JoinPlaylist -> JoinPlaylistScreen(r.code)
    is Route.AddFriend -> AddFriendScreen(r.code)
    is Route.Settings -> SettingsScreen(r.page)
    Route.Liked -> LikedScreen()
    Route.Recent -> RecentScreen()
    Route.Soon -> UpcomingScreen()
    Route.History -> HistoryScreen()
    Route.Taste -> TasteScreen()
    Route.Notifications -> NotificationsScreen()
    Route.Reserve -> ReserveScreen()
    Route.Imports -> ImportScreen()
    Route.Discover -> DiscoverScreen()
    Route.Party -> PartyScreen()
    is Route.Jam -> JamVisitScreen(r.code)
    is Route.Tv -> TvScreen(r.code)
}

private class Item(val tab: Tab, val title: String, val icon: Ph, val on: Ph)
private fun items() = listOf(Item(Tab.home, t("nav.home"), Ph.House, Ph.HouseFill), Item(Tab.library, t("nav.library"), Ph.Books, Ph.BooksFill), Item(Tab.friends, t("friends.title"), Ph.Users, Ph.UsersFill), Item(Tab.search, t("nav.search"), Ph.MagnifyingGlass, Ph.MagnifyingGlass))

/** Низ телефона по макету: мини-плеер и под ним четыре раздела на одной подложке. */
object Dock {
    private val bar = 64.dp
    fun height(player: Boolean) = bar + if (player) 64.dp else 0.dp
    private val tone @Composable @ReadOnlyComposable get() = ink(0xFF111319, 0xFFF4F4F6)

    @Composable fun Content(hasTrack: Boolean) = Column(Modifier.fillMaxWidth().background(tone).pointerInput(Unit) {}) {
        if (hasTrack) MiniPlayer()
        Row(Modifier.fillMaxWidth().navigationBarsPadding().height(bar).padding(horizontal = 8.dp).semantics { contentDescription = t("nav.main") }, verticalAlignment = Alignment.CenterVertically) { items().forEach { Tab(it, Modifier.weight(1f)) } }
    }
    @Composable private fun Tab(x: Item, modifier: Modifier) {
        val on = app.router.tab == x.tab
        val badge = if (x.tab == Tab.friends) app.friends.list.incoming.size else 0
        val wide by animateDpAsState(if (on) 60.dp else 36.dp, spring(0.8f, 500f))
        Column(modifier.fillMaxHeight().tap(role = Role.Tab, shape = RoundedCornerShape(16.dp)) { app.router.select(x.tab) }.semantics { selected = on; if (badge > 0) stateDescription = badge.toString() }.padding(top = 10.dp), Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally) {
            Box(Modifier.size(60.dp, 32.dp), Alignment.Center) {
                if (on) Box(Modifier.size(wide, 32.dp).clip(CircleShape).background(accent().copy(alpha = 0.2f)))
                Glyph(if (on) x.on else x.icon, 24.dp, if (on) lerp(accent(), if (LocalLight.current) androidx.compose.ui.graphics.Color.Black else androidx.compose.ui.graphics.Color.White, if (LocalLight.current) 0.25f else 0.55f) else Ink.text2)
                if (badge > 0) Box(Modifier.align(Alignment.TopEnd).padding(top = 3.dp, end = 15.dp).size(8.dp).clip(CircleShape).background(accent()))
            }
            // Панель не растёт, поэтому подпись увеличивается только пока помещается
            val screen = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(screen.density, screen.fontScale.coerceAtMost(1.2f))) { Label(x.title, 12, Medium, if (on) Ink.text1 else Ink.text2) }
        }
    }
}

/** Разделы слева на планшете и раскрытом складном: вкладки, плейлисты и человек внизу. */
@Composable private fun Sidebar() = Column(Modifier.width(252.dp).fillMaxHeight().background(Ink.sideBg).statusBarsPadding().navigationBarsPadding().padding(horizontal = 12.dp)) {
    val router = app.router
    Row(Modifier.height(58.dp).padding(horizontal = 10.dp).silent(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) { Mark(22.dp); Label("DalyWave", 15, SemiBold) }
    LazyColumn(Modifier.weight(1f)) {
        items(items()) { x ->
            val on = router.tab == x.tab
            Side(x.title, on, { Glyph(if (on) x.on else x.icon, 20.dp, if (on) Ink.text1 else Ink.text2) }, if (x.tab == Tab.friends) app.friends.list.incoming.size else 0) { router.select(x.tab) }
        }
        item { Label(t("pages.library.filter.playlists"), 12, Medium, Ink.text3, Modifier.padding(start = 12.dp, top = 20.dp, bottom = 6.dp).header()) }
        item { Side(t("nav.liked"), router.top == Route.Liked, { LikedCover(28.dp, 6.dp) }) { router.go(Route.Liked) } }
        fun line(p: rest.daly.wave.api.PlaylistSummary, inside: Boolean) = item(p.id) { val context = androidx.compose.ui.platform.LocalContext.current; Side(p.name, router.top == Route.Playlist(p.id), { PlaylistCover(p, size = 28.dp, radius = 6.dp) }, inside = inside, onLong = { playlistMenu(p, context) }) { router.go(Route.Playlist(p.id)) } }
        app.library.nodes().forEach { n ->
            n.list?.let { line(it, false) }
            n.folder?.let { f ->
                item(f.id) { Side(f.title, false, { Glyph(if (f.collapsed) Ph.FolderSimple else Ph.FolderOpen, 20.dp, Ink.text2, t(if (f.collapsed) "folder.expand" else "folder.collapse")) }, onLong = { folderMenu(f) }) { app.library.fold(f) } }
                if (!f.collapsed) app.library.nodes(f.id).forEach { line(it.list!!, true) }
            }
        }
    }
    Side(app.user?.name.orEmpty(), router.top is Route.Settings, { Avatar(app.user?.name.orEmpty(), app.user?.avatarUrl, 28.dp) }, height = 58.dp) { router.go(Route.Settings()) }
}
@Composable private fun Side(title: String, on: Boolean, art: @Composable () -> Unit, badge: Int = 0, height: androidx.compose.ui.unit.Dp = 42.dp, inside: Boolean = false, onLong: (() -> Unit)? = null, onClick: () -> Unit) =
    Row(Modifier.fillMaxWidth().height(height).clip(RoundedCornerShape(10.dp)).background(if (on) Ink.sideActive else androidx.compose.ui.graphics.Color.Transparent).tap(onLong = onLong, onClick = onClick).semantics { selected = on }.padding(start = if (inside) 30.dp else 12.dp, end = 12.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Box(Modifier.width(28.dp), Alignment.Center) { art() }
        Label(title, 15, if (on) Medium else androidx.compose.ui.text.font.FontWeight.Normal, if (on) Ink.text1 else Ink.text2, Modifier.weight(1f))
        if (badge > 0) Label(badge, 13, Medium, accent())
    }
@Composable private fun Label(n: Int, size: Int, weight: androidx.compose.ui.text.font.FontWeight, color: androidx.compose.ui.graphics.Color) = Label(n.toString(), size, weight, color)

/** Полный плеер выезжает снизу; тянуть вниз или жест «назад» — свернуть. */
@Composable private fun PlayerOverlay() {
    val router = app.router
    val open = router.player && app.player.track != null
    val shown = remember { Animatable(if (open) 1f else 0f) }
    val scope = rememberCoroutineScope()
    val height = LocalWindowInfo.current.containerSize.height.toFloat()
    LaunchedEffect(open) { shown.animateTo(if (open) 1f else 0f, spring(0.95f, 420f)) }
    if (!open && shown.value <= 0.001f) return
    val drag = rememberDraggableState { d -> scope.launch { shown.snapTo((shown.value - d / height).coerceIn(0f, 1f)) } }
    PredictiveBackHandler(open) { back ->
        try { back.collect { shown.snapTo(1 - it.progress * 0.12f) }; router.player = false } catch (_: CancellationException) { scope.launch { shown.animateTo(1f) } }
    }
    Box(
        Modifier.fillMaxSize().graphicsLayer { translationY = (1 - shown.value) * size.height; val r = ((1 - shown.value) * 200).coerceAtMost(28f); shape = RoundedCornerShape(r.dp); clip = r > 0 }
            .draggable(drag, Orientation.Vertical, onDragStopped = { v -> if (v > 1200 || shown.value < 0.75f) router.player = false; shown.animateTo(if (router.player) 1f else 0f, spring(0.95f, 420f)) }),
    ) {
        FullPlayer()
        Toasts(Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 8.dp))
    }
}

/** Окно снизу поверх всего: меню, устройства, настройки волны. */
@Composable private fun SheetHost() {
    val sheet = app.router.sheet ?: return
    // Меню трека сменяется другим окном без закрытия: содержимое меняется, подложка остаётся
    val state = rememberModalBottomSheetState(skipPartiallyExpanded = sheet !is Sheet.Menu && sheet !is Sheet.AddToPlaylist)
    ModalBottomSheet({ app.router.sheet = null }, sheetState = state, sheetMaxWidth = 560.dp, containerColor = Ink.sheetSolid, contentColor = Ink.text1, scrimColor = Ink.scrim, contentWindowInsets = { WindowInsets(0) }) {
        CompositionLocalProvider(LocalBottom provides 0.dp, LocalPad provides 24.dp) {
            Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).navigationBarsPadding().imePadding().padding(bottom = 16.dp)) { key(sheet) { SheetBody(sheet) } }
        }
    }
}
@Composable private fun SheetBody(s: Sheet) = when (s) {
    is Sheet.Menu -> TrackMenu(s)
    is Sheet.Items -> { s.title?.let { SheetTitle(it) }; s.content() }
    is Sheet.AddToPlaylist -> AddToPlaylistSheet(s.tracks)
    is Sheet.Credits -> CreditsSheet(s.track)
    is Sheet.Why -> WhySheet(s.track)
    is Sheet.Report -> ReportSheet(s.track)
    Sheet.Problem -> ProblemSheet()
    is Sheet.Story -> StorySheet(s.track)
    is Sheet.People -> PeopleSheet(s.playlist)
    is Sheet.BuildSet -> BuildSetSheet(s.playlist)
    is Sheet.Embed -> EmbedSheet(s)
    is Sheet.Link -> LinkSheet(s.url)
    Sheet.Devices -> DevicesSheet()
    Sheet.Wave -> WaveSettingsSheet()
    Sheet.Sleep -> SleepSheet()
    Sheet.NewPlaylist -> NewPlaylistSheet()
    Sheet.NewFolder -> NewFolderSheet()
    Sheet.Invite -> InviteSheet()
    Sheet.Jam -> JamSheet()
}
@Composable fun SheetTitle(text: String, note: String? = null) = Column(Modifier.padding(horizontal = 24.dp).padding(bottom = 12.dp)) { Label(text, 20, Bold, modifier = Modifier.header(), lines = 2); note?.let { Note(it, Modifier.padding(top = 4.dp), lines = 8) } }

@Composable private fun AskHost() {
    val ask = app.router.ask ?: return
    var text by remember(ask) { mutableStateOf(ask.field.orEmpty()) }
    val close = { app.router.ask = null }
    val go = { if (ask.field == null || text.isNotBlank()) { close(); ask.act(text.trim()) } }
    AlertDialog(
        close, containerColor = Ink.sheetSolid, title = { Label(ask.title, 19, SemiBold, lines = 3) },
        text = if (ask.text == null && ask.field == null) null else ({ Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { ask.text?.let { Label(it, 15, color = Ink.text2, lines = 8) }; if (ask.field != null) Field(text, ask.hint.orEmpty(), onDone = go) { text = it } } }),
        confirmButton = { TextButton(ask.yes, color = if (ask.danger) Ink.danger else accent(), enabled = ask.field == null || text.isNotBlank(), onClick = go) },
        dismissButton = { TextButton(t("common.cancel"), onClick = close) },
    )
}
