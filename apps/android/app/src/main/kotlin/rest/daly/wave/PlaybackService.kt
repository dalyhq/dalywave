@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package rest.daly.wave

import android.app.PendingIntent
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Looper
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.DeviceInfo
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.session.CommandButton
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaLibraryService.MediaLibrarySession
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import rest.daly.wave.api.*
import rest.daly.wave.app.Entry
import rest.daly.wave.app.Player as AppPlayer
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.app.find
import rest.daly.wave.app.perform
import rest.daly.wave.core.artistLine
import rest.daly.wave.core.fullTitle
import rest.daly.wave.core.t
import rest.daly.wave.system.Covers
import rest.daly.wave.ui.name

/** Ядро глазами Android: экран блокировки, гарнитура, часы и машина видят обычный плеер Media3. */
private class CorePlayer : SimpleBasePlayer(Looper.getMainLooper()) {
    private val p: AppPlayer? get() = if (booted) app.player else null
    private fun entries(p: AppPlayer) = listOfNotNull(p.queue.history.lastOrNull()) + listOfNotNull(p.now.current) + (p.queue.manual + p.queue.upcoming).take(30)
    fun changed() = invalidateState()

    override fun getState(): State {
        val b = State.Builder().setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build())
        val commands = Player.Commands.Builder().addAll(COMMAND_PLAY_PAUSE, COMMAND_PREPARE, COMMAND_STOP, COMMAND_SET_MEDIA_ITEM, COMMAND_CHANGE_MEDIA_ITEMS, COMMAND_GET_CURRENT_MEDIA_ITEM, COMMAND_GET_METADATA, COMMAND_GET_TIMELINE, COMMAND_GET_AUDIO_ATTRIBUTES, COMMAND_GET_DEVICE_VOLUME)
        val p = p
        val current = p?.now?.current ?: return b.setAvailableCommands(commands.build()).setPlaybackState(STATE_IDLE).build()
        val now = p.now
        val list = entries(p)
        val at = list.indexOf(current)
        commands.addAll(COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, COMMAND_SEEK_TO_MEDIA_ITEM, COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM, COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, COMMAND_SEEK_BACK, COMMAND_SEEK_FORWARD, COMMAND_SEEK_TO_DEFAULT_POSITION, COMMAND_SET_REPEAT_MODE)
        if (!now.wave.active) commands.add(COMMAND_SET_SHUFFLE_MODE)
        if (now.device.mirrored && now.device.volume) commands.addAll(COMMAND_SET_DEVICE_VOLUME_WITH_FLAGS, COMMAND_ADJUST_DEVICE_VOLUME_WITH_FLAGS)
        return b.setAvailableCommands(commands.build())
            .setPlaylist(list.mapIndexed { i, e -> MediaItemData.Builder("$i ${e.uid}").setMediaItem(item(e)).setDurationUs((if (i == at) p.duration else e.track.durationMs) * 1000L).setIsSeekable(true).build() })
            .setCurrentMediaItemIndex(at)
            .setPlayWhenReady(now.playing, PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .setPlaybackState(if (now.playing && (now.buffering || now.pending != null)) STATE_BUFFERING else STATE_READY)
            .setContentPositionMs(p.positionMs().toLong().let { if (p.position.moving) PositionSupplier.getExtrapolating(it, 1f) else PositionSupplier.getConstant(it) })
            .setRepeatMode(when (now.repeat) { "one" -> REPEAT_MODE_ONE; "all" -> REPEAT_MODE_ALL; else -> REPEAT_MODE_OFF }).setShuffleModeEnabled(now.shuffle != "off")
            // Играет на другом устройстве: кнопки громкости крутят его
            .setDeviceInfo(if (now.device.mirrored) DeviceInfo.Builder(DeviceInfo.PLAYBACK_TYPE_REMOTE).setMinVolume(0).setMaxVolume(20).build() else DeviceInfo.Builder(DeviceInfo.PLAYBACK_TYPE_LOCAL).build())
            .setDeviceVolume(if (now.device.mirrored) (now.volume * 20).toInt() else 0)
            .build()
    }
    private fun item(e: Entry): MediaItem = MediaItem.Builder().setMediaId("track:${e.track.id}").setMediaMetadata(
        MediaMetadata.Builder().setTitle(e.track.fullTitle).setArtist(e.track.artistLine).setAlbumTitle(e.track.album?.title).setArtworkUri(e.track.album?.image?.large?.let { Uri.parse(app.url(it)) }).setIsPlayable(true).setIsBrowsable(false).build(),
    ).build()

    private fun done(f: (AppPlayer) -> Unit): ListenableFuture<*> { p?.let(f); return Futures.immediateVoidFuture() }
    override fun handleSetPlayWhenReady(playWhenReady: Boolean) = done { if (playWhenReady) { if (it.track == null) it.startWave() else it.play() } else it.pause() }
    override fun handlePrepare() = done {}
    override fun handleStop() = done { it.pause() }
    override fun handleRelease() = done {}
    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int) = done { p ->
        val list = entries(p)
        when (seekCommand) {
            COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> p.next()
            COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> p.previous()
            else -> list.getOrNull(mediaItemIndex).let { e -> if (e == null || e == p.now.current) p.seek(if (positionMs == C.TIME_UNSET) 0 else positionMs.toInt()) else p.jump(e) }
        }
    }
    override fun handleSetRepeatMode(repeatMode: Int) = done { it.loop(when (repeatMode) { REPEAT_MODE_ONE -> "one"; REPEAT_MODE_ALL -> "all"; else -> "off" }) }
    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean) = done { it.shuffle(shuffleModeEnabled) }
    override fun handleSetDeviceVolume(deviceVolume: Int, flags: Int) = done { it.volume(deviceVolume / 20.0) }
    override fun handleIncreaseDeviceVolume(flags: Int) = done { it.volume((it.now.volume + 0.05).coerceAtMost(1.0)) }
    override fun handleDecreaseDeviceVolume(flags: Int) = done { it.volume((it.now.volume - 0.05).coerceAtLeast(0.0)) }
    /** Выбрали в машине или попросили голосом: чем это играть, знает приложение. */
    override fun handleSetMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long) = done {
        val x = mediaItems.getOrNull(startIndex.coerceAtLeast(0)) ?: return@done
        val query = x.requestMetadata.searchQuery
        app.core.scope.launch { runCatching { app.perform(x.mediaId.substringBefore(':'), x.mediaId.substringAfter(':', ""), query) } }
    }
}

class PlaybackService : MediaLibraryService() {
    private val scope = MainScope()
    private val player = CorePlayer()
    private var session: MediaLibrarySession? = null

    override fun onCreate() {
        super.onCreate()
        setMediaNotificationProvider(DefaultMediaNotificationProvider(this, { 1001 }, "dalywave_playback", R.string.playing).apply { setSmallIcon(R.drawable.ic_stat_dalywave) })
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).putExtra("player", true), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        session = MediaLibrarySession.Builder(this, player, Callback()).setSessionActivity(open).build()
        scope.launch {
            while (!booted) delay(30)
            app.player.watch(::changed)
            changed()
        }
    }
    private var shown = ""
    private fun changed() {
        player.changed()
        // Сердце на экране блокировки, у волны рядом — «Не нравится»
        val x = app.player.track
        val liked = x != null && app.library.isLiked(x)
        val state = "${x?.id} $liked ${app.player.now.wave.active}"
        if (state == shown) return
        shown = state
        if (x == null) return
        fun button(icon: Int, name: String, command: String) = CommandButton.Builder(icon).setDisplayName(name).setSessionCommand(SessionCommand(command, Bundle.EMPTY)).setSlots(CommandButton.SLOT_OVERFLOW).build()
        session?.setMediaButtonPreferences(listOfNotNull(
            button(if (liked) CommandButton.ICON_HEART_FILLED else CommandButton.ICON_HEART_UNFILLED, t(if (liked) "player.liked" else "player.like"), LIKE),
            if (app.player.now.wave.active) button(CommandButton.ICON_THUMB_DOWN_UNFILLED, t("player.dislike"), DISLIKE) else null,
        ))
    }
    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session
    override fun onDestroy() { session?.release(); session = null; super.onDestroy() }

    private inner class Callback : MediaLibrarySession.Callback {
        override fun onConnect(s: MediaSession, c: MediaSession.ControllerInfo): MediaSession.ConnectionResult = MediaSession.ConnectionResult.AcceptedResultBuilder(s)
            .setAvailableSessionCommands(MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon().add(SessionCommand(LIKE, Bundle.EMPTY)).add(SessionCommand(DISLIKE, Bundle.EMPTY)).build()).build()
        override fun onCustomCommand(s: MediaSession, c: MediaSession.ControllerInfo, command: SessionCommand, args: Bundle): ListenableFuture<SessionResult> {
            if (booted) when (command.customAction) { LIKE -> app.player.like(); DISLIKE -> app.player.dislike() }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }
        override fun onAddMediaItems(s: MediaSession, c: MediaSession.ControllerInfo, items: List<MediaItem>): ListenableFuture<List<MediaItem>> = Futures.immediateFuture(items)
        /** «Играть» с гарнитуры, когда приложение закрыто: ядро помнит, что играло. */
        override fun onPlaybackResumption(s: MediaSession, c: MediaSession.ControllerInfo, isForPlayback: Boolean) = async {
            app.whenReady()
            MediaSession.MediaItemsWithStartPosition(listOf(player.currentMediaItem ?: item("wave", t("wave.title"), null, null, false)), C.INDEX_UNSET, C.TIME_UNSET)
        }

        // Полки для машины: волна, любимые, плейлисты, альбомы

        override fun onGetLibraryRoot(s: MediaLibrarySession, c: MediaSession.ControllerInfo, params: LibraryParams?) = Futures.immediateFuture(LibraryResult.ofItem(item("root", "DalyWave", null, null, true), params))
        override fun onGetItem(s: MediaLibrarySession, c: MediaSession.ControllerInfo, id: String) = Futures.immediateFuture(LibraryResult.ofItem(item(id, id, null, null, false), null))
        override fun onGetChildren(s: MediaLibrarySession, c: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?) = async {
            LibraryResult.ofItemList(if (page > 0 || !app.whenReady()) emptyList() else runCatching { children(parentId) }.getOrDefault(emptyList()), params)
        }
        override fun onSearch(s: MediaLibrarySession, c: MediaSession.ControllerInfo, query: String, params: LibraryParams?) = async {
            s.notifySearchResultChanged(c, query, if (app.whenReady()) runCatching { app.find(query) }.getOrDefault(emptyList()).size else 0, params); LibraryResult.ofVoid()
        }
        override fun onGetSearchResult(s: MediaLibrarySession, c: MediaSession.ControllerInfo, query: String, page: Int, pageSize: Int, params: LibraryParams?) = async {
            LibraryResult.ofItemList(runCatching { app.find(query) }.getOrDefault(emptyList()).take(pageSize).map { item("${it.kind}:${it.id}", it.title, it.subtitle, it.image, false) }, params)
        }
    }
    private suspend fun children(id: String): List<MediaItem> = when (id) {
        "root" -> listOf(item("wave", t("wave.title"), null, null, false), item("liked", t("nav.liked"), null, null, false), item("playlists", t("pages.library.filter.playlists"), null, null, true), item("albums", t("pages.library.filter.albums"), null, null, true))
        "playlists" -> { if (!app.library.loaded) app.library.load(); app.library.playlists.items.map { item("playlist:${it.id}", it.name, null, (it.image ?: it.covers.firstOrNull())?.medium, false) } }
        "albums" -> app.core.get<SavedAlbumPage>("/api/library/albums?limit=100").items.map { item("album:${it.album.id}", it.album.title, it.album.artist.name, it.album.image?.medium, false) }
        else -> emptyList()
    }
    private fun item(id: String, title: String, subtitle: String?, image: String?, folder: Boolean): MediaItem = MediaItem.Builder().setMediaId(id).setMediaMetadata(
        MediaMetadata.Builder().setTitle(title).setArtist(subtitle).setArtworkUri(image?.let { Covers.uri(this, app.url(it)) }).setIsBrowsable(folder).setIsPlayable(!folder).setMediaType(if (folder) MediaMetadata.MEDIA_TYPE_FOLDER_MIXED else MediaMetadata.MEDIA_TYPE_PLAYLIST).build(),
    ).build()
    private fun <T> async(f: suspend () -> T): ListenableFuture<T> = SettableFuture.create<T>().also { r -> scope.launch { while (!booted) delay(30); runCatching { f() }.onSuccess { r.set(it) }.onFailure { r.setException(it) } } }

    private companion object { const val LIKE = "rest.daly.wave.LIKE"; const val DISLIKE = "rest.daly.wave.DISLIKE" }
}
