package rest.daly.wave.ui

import android.content.Intent
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import rest.daly.wave.api.*
import rest.daly.wave.app.*
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.fullTitle
import rest.daly.wave.core.t

/** Отдать ссылку сервера системному «Поделиться». */
fun shareLink(context: android.content.Context, path: String) = shareText(context, app.url(path))
fun shareText(context: android.content.Context, text: String) = context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))

@Composable fun MenuHead(title: String, subtitle: String, end: @Composable () -> Unit = {}, art: @Composable () -> Unit) = Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 10.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
    art(); Column(Modifier.weight(1f)) { Label(title, 16, SemiBold); Note(subtitle) }; end()
}

/** Меню трека: одно и то же в строке, в плеере и по долгому нажатию. */
@Composable fun TrackMenu(m: Sheet.Menu) {
    val x = m.track
    val context = LocalContext.current
    val liked = app.library.isLiked(x)
    var blocking by remember { mutableStateOf(false) }
    val hook = app.hook
    var keep by remember { mutableStateOf(false) }
    MenuHead(x.fullTitle, x.artistLine, { if (hook.track?.id == x.id && !hook.loading) PlayingBars(true) }) { Cover(x.album?.image, size = 52.dp) }
    val other = app.player.track?.id != x.id
    // Долгое нажатие заодно даёт послушать припев: закрыли меню — прежняя музыка продолжается
    if (m.listen && other) {
        LaunchedEffect(x.id) { delay(180); hook.start(x, quiet = true) }
        DisposableEffect(x.id) { onDispose { if (!keep && hook.track?.id == x.id) hook.stop() } }
    }
    if (blocking) {
        MenuRow(Ph.MusicNote, x.title) { block("track", x.id, "track.blocked", "title" to x.title) }
        x.artists.forEach { a -> MenuRow(Ph.User, a.name) { block("artist", a.id, "track.blockedArtist", "name" to a.name) } }
        return
    }
    if (!m.inPlayer) {
        MenuRow(Ph.Queue, t("track.playNext")) { app.player.playNext(x) }
        MenuRow(Ph.ListPlus, t("track.enqueue")) { app.player.enqueue(listOf(x), x.title) }
        MenuRow(if (liked) Ph.HeartFill else Ph.Heart, t(if (liked) "player.unlike" else "player.like")) { app.player.like(x) }
    }
    MenuRow(Ph.Plus, t("track.toPlaylist"), close = false) { app.router.sheet = Sheet.AddToPlaylist(listOf(x)) }
    if (!m.inPlayer && other) MenuRow(Ph.Ear, t("hook.listen")) { keep = true; hook.start(x) }
    MenuRow(Ph.Broadcast, t("track.radio")) { app.player.startWave(seed = obj("type" to "track", "id" to x.id), title = x.title) }
    if (m.inPlayer) {
        val now = app.player.now
        if (now.wave.active) {
            MenuRow(Ph.ClockCounterClockwise, t("player.notNowLabel")) { app.player.notNow() }
            MenuRow(Ph.Sparkle, t("player.moreLike")) { app.player.more() }
        }
        MenuRow(Ph.UsersThree, t("jam.title"), close = false) { app.router.sheet = Sheet.Jam }
        MenuRow(Ph.MoonStars, t("sound.sleep"), close = false) { app.router.sheet = Sheet.Sleep }
        MenuRow(Ph.Intersect, t("transition.title"), t("transition.${now.transition}"), close = false) {
            app.router.sheet = Sheet.Items(t("transition.title")) { transitions().forEach { mode -> MenuRow(null, t("transition.$mode"), checked = app.player.now.transition == mode) { app.player.transition(mode) } } }
        }
        now.versions?.let { v ->
            MenuRow(Ph.Gauge, t("versions.label"), t("versions.${v.kind.raw}"), close = false) {
                app.router.sheet = Sheet.Items(t("versions.label")) { v.options.forEach { k -> MenuRow(null, t("versions.${k.raw}"), checked = v.kind == k) { app.player.version(k) } } }
            }
        }
    }
    val pinned = app.library.pin(Kind.track, x.id) != null
    MenuRow(if (pinned) Ph.Trash else Ph.ArrowCircleDown, t(if (pinned) "offline.remove" else "track.download")) { app.library.pin(Kind.track, x.id, !pinned) }
    m.remove?.let { MenuRow(Ph.MinusCircle, t(if (m.inPlayer) "track.removeFromQueue" else "pl.removeFrom"), onClick = it) }
    m.extra()
    if (x.artists.isNotEmpty()) MenuRow(Ph.User, t("track.goArtist"), close = x.artists.size == 1) { goArtist(x) }
    x.album?.let { a -> MenuRow(Ph.VinylRecord, t("track.goAlbum")) { app.router.go(Route.Album(a.id)) } }
    MenuRow(Ph.Info, t("track.about"), close = false) { app.router.sheet = Sheet.Credits(x) }
    MenuRow(Ph.Question, t("track.why"), close = false) { app.router.sheet = Sheet.Why(x) }
    MenuRow(Ph.ShareNetwork, t("share.action")) { shareLink(context, "/track/${x.id}") }
    MenuRow(Ph.FilmStrip, t("components.music.StoryShare.title"), close = false) { app.router.sheet = Sheet.Story(x) }
    if (app.motion.hasClip(x)) MenuRow(Ph.EyeSlash, t("track.hideClip")) { app.motion.hide(x) }
    MenuRow(Ph.Prohibit, t("track.block"), close = false) { blocking = true }
    MenuRow(Ph.Warning, t("track.wrongRecording"), close = false) { app.router.sheet = Sheet.Report(x) }
}
/** Артистов несколько — сначала спросить, к кому. */
fun goArtist(x: Track) {
    if (x.artists.size > 1) app.router.sheet = Sheet.Items(t("track.goArtist")) { x.artists.forEach { a -> MenuRow(Ph.User, a.name) { app.router.go(Route.Artist(a.id)) } } }
    else x.artists.firstOrNull()?.let { app.router.go(Route.Artist(it.id)) }
}
/** «Слушать» и «Перемешать» прямо из меню карточки. */
@Composable fun PlayRows(from: PlayFrom, tracks: suspend () -> List<Track>) = listOf(false to "common.play", true to "common.shuffle").forEach { (mix, key) -> MenuRow(if (mix) Ph.Shuffle else Ph.Play, t(key)) { launch("pl.failed") { app.player.play(tracks(), from, shuffle = mix) } } }
fun artistMenu(a: ArtistSummary) {
    app.router.sheet = Sheet.Items {
        val context = LocalContext.current
        val followed = app.library.isOn(Kind.artist, a.id, a.followed)
        MenuHead(a.name, t("pages.artist._id.title")) { Cover(a.image, size = 52.dp, round = true, icon = Ph.User) }
        PlayRows(PlayFrom(ContextType.Artist, a.id, a.name)) { app.core.get<ArtistDetail>("/api/artists/${a.id}").topTracks }
        MenuRow(Ph.Broadcast, t("home.waveByArtist")) { app.player.startWave(seed = obj("type" to "artist", "id" to a.id), title = a.name) }
        MenuRow(if (followed) Ph.MinusCircle else Ph.PlusCircle, t(if (followed) "pages.library.unfollow" else "pages.artist._id.follow")) { app.library.mark(Kind.artist, a.id, a.name, !followed) }
        MenuRow(Ph.ShareNetwork, t("share.action")) { shareLink(context, "/artist/${a.id}") }
    }
}
fun transitions() = listOf("gapless", "smooth", "smart") + if (app.player.now.device.dj) listOf("dj") else emptyList()

private fun block(kind: String, id: String, key: String, arg: Pair<String, String>) {
    val path = "/api/library/blocked/$kind/$id"
    launch("track.blockFailed") { app.core.run("PUT", path); app.show(key, arg) { launch(null) { app.core.run("DELETE", path) } } }
}

fun albumMenu(a: AlbumSummary) {
    app.router.sheet = Sheet.Items {
        val context = LocalContext.current
        val saved = app.library.isOn(Kind.album, a.id, a.saved)
        val pinned = app.library.pin(Kind.album, a.id) != null
        MenuHead(a.title, a.artist.name) { Cover(a.image, size = 52.dp) }
        PlayRows(PlayFrom(ContextType.Album, a.id, a.title)) { app.core.get<AlbumDetail>("/api/albums/${a.id}").tracks }
        MenuRow(if (saved) Ph.MinusCircle else Ph.PlusCircle, t(if (saved) "pages.album._id.unsave" else "pages.album._id.save")) { app.library.mark(Kind.album, a.id, a.title, !saved) }
        MenuRow(if (pinned) Ph.Trash else Ph.ArrowCircleDown, t(if (pinned) "offline.remove" else "offline.downloadAll")) { app.library.pin(Kind.album, a.id, !pinned) }
        MenuRow(Ph.Broadcast, t("record.radio")) { app.player.startWave(seed = obj("type" to "album", "id" to a.id), title = a.title) }
        MenuRow(Ph.User, t("pages.album._id.toArtist")) { app.router.go(Route.Artist(a.artist.id)) }
        MenuRow(Ph.ShareNetwork, t("share.action")) { shareLink(context, "/album/${a.id}") }
        MenuRow(Ph.Code, t("embed.title"), close = false) { app.router.sheet = Sheet.Embed("album", a.id, a.title) }
    }
}

/** Файл, который можно отдать другому приложению. */
fun shareFile(context: android.content.Context, name: String) = java.io.File(context.cacheDir, "share").apply { mkdirs() }.resolve(name.replace(Regex("""[/\\:*?"<>|]"""), "_").take(90))
fun share(context: android.content.Context, file: java.io.File) {
    val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", file)
    val type = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension) ?: "application/octet-stream"
    context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION).apply { clipData = android.content.ClipData.newRawUri(null, uri) }, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}
fun copy(context: android.content.Context, text: String, done: String, secret: Boolean = false) {
    val clip = android.content.ClipData.newPlainText(null, text)
    if (secret) clip.description.extras = android.os.PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
    context.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(clip)
    // С Android 13 система сама показывает, что скопировано
    if (android.os.Build.VERSION.SDK_INT < 33) app.show(done)
}
