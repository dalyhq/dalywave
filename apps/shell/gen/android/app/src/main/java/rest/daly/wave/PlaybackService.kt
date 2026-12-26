package rest.daly.wave

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.media.app.NotificationCompat.MediaStyle
import androidx.media.session.MediaButtonReceiver
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

class PlaybackService : Service() {
    companion object {
        const val CHANNEL_ID = "dalywave_playback"
        const val NOTIF_ID = 1001

        const val ACTION_UPDATE = "rest.daly.wave.action.UPDATE"
        const val ACTION_CLEAR = "rest.daly.wave.action.CLEAR"
        const val ACTION_MODES = "rest.daly.wave.action.MODES"
        const val ACTION_PLAY_PAUSE = "rest.daly.wave.action.PLAY_PAUSE"
        const val ACTION_NEXT = "rest.daly.wave.action.NEXT"
        const val ACTION_PREV = "rest.daly.wave.action.PREV"
        const val ACTION_STOP = "rest.daly.wave.action.STOP"

        const val EXTRA_TITLE = "title"
        const val EXTRA_ARTIST = "artist"
        const val EXTRA_ALBUM = "album"
        const val EXTRA_ARTWORK = "artwork"
        const val EXTRA_DURATION_MS = "duration_ms"
        const val EXTRA_POSITION_MS = "position_ms"
        const val EXTRA_PLAYING = "playing"
        const val EXTRA_TRACK_CHANGED = "track_changed"
        const val EXTRA_SHUFFLE = "shuffle"
        const val EXTRA_REPEAT = "repeat"
        const val EXTRA_PUSH_LINK = "dalywave_link"
    }

    private lateinit var mediaSession: MediaSessionCompat
    private lateinit var audioManager: AudioManager
    private lateinit var notificationManager: NotificationManager
    private var wakeLock: PowerManager.WakeLock? = null
    private var audioFocusRequest: AudioFocusRequest? = null
    private var hasAudioFocus = false
    private var noisyRegistered = false
    private var foregroundActive = false

    private var currentTitle = "DalyWave"
    private var currentArtist = ""
    private var currentAlbum = ""
    private var currentArtworkUrl = ""
    private var currentArtwork: Bitmap? = null
    private var currentDurationMs = 0L
    private var currentPositionMs = 0L
    private var isPlaying = false

    private val artExecutor = Executors.newSingleThreadExecutor()

    private val noisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                DalyWaveBridge.nativeBecomingNoisy()
            }
        }
    }

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        val state = when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> 0
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> 1
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> 2
            AudioManager.AUDIOFOCUS_GAIN -> 3
            else -> return@OnAudioFocusChangeListener
        }
        DalyWaveBridge.nativeAudioFocus(state)
    }

    override fun onCreate() {
        super.onCreate()
        DalyWaveBridge.init(applicationContext)
        audioManager = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        notificationManager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        ensureChannel()

        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "DalyWave:Playback").apply {
            setReferenceCounted(false)
        }

        val sessionIntent = packageManager.getLaunchIntentForPackage(packageName)
            ?: Intent(this, MainActivity::class.java)
        val contentPending = PendingIntent.getActivity(
            this,
            0,
            sessionIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        mediaSession = MediaSessionCompat(this, "DalyWave").apply {
            setSessionActivity(contentPending)
            setCallback(object : MediaSessionCompat.Callback() {
                override fun onPlay() = DalyWaveBridge.nativeMediaCommand("play", 0)
                override fun onPause() = DalyWaveBridge.nativeMediaCommand("pause", 0)
                override fun onSkipToNext() = DalyWaveBridge.nativeMediaCommand("next", 0)
                override fun onSkipToPrevious() = DalyWaveBridge.nativeMediaCommand("previous", 0)
                override fun onStop() = DalyWaveBridge.nativeMediaCommand("stop", 0)
                override fun onSeekTo(pos: Long) = DalyWaveBridge.nativeMediaCommand("seek", pos)
                override fun onSetShuffleMode(shuffleMode: Int) {
                    DalyWaveBridge.nativeMediaCommand(
                        "setShuffle",
                        if (shuffleMode != PlaybackStateCompat.SHUFFLE_MODE_NONE) 1L else 0L
                    )
                }

                override fun onSetRepeatMode(repeatMode: Int) {
                    val mode = when (repeatMode) {
                        PlaybackStateCompat.REPEAT_MODE_ONE -> 1L
                        PlaybackStateCompat.REPEAT_MODE_ALL,
                        PlaybackStateCompat.REPEAT_MODE_GROUP -> 2L
                        else -> 0L
                    }
                    DalyWaveBridge.nativeMediaCommand("setRepeat", mode)
                }
            })
            isActive = true
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent != null && intent.action == Intent.ACTION_MEDIA_BUTTON) {
            MediaButtonReceiver.handleIntent(mediaSession, intent)
            return START_NOT_STICKY
        }

        when (intent?.action) {
            ACTION_UPDATE -> {
                val title = intent.getStringExtra(EXTRA_TITLE).orEmpty()
                val artist = intent.getStringExtra(EXTRA_ARTIST).orEmpty()
                val album = intent.getStringExtra(EXTRA_ALBUM).orEmpty()
                val artwork = intent.getStringExtra(EXTRA_ARTWORK).orEmpty()
                val duration = intent.getLongExtra(EXTRA_DURATION_MS, 0L)
                val position = intent.getLongExtra(EXTRA_POSITION_MS, 0L)
                val playing = intent.getBooleanExtra(EXTRA_PLAYING, false)
                val trackChanged = intent.getBooleanExtra(EXTRA_TRACK_CHANGED, false)

                currentTitle = title.ifBlank { "DalyWave" }
                currentArtist = artist
                currentAlbum = album
                currentDurationMs = duration.coerceAtLeast(0L)
                currentPositionMs = position.coerceAtLeast(0L)
                isPlaying = playing

                if (artwork != currentArtworkUrl) {
                    currentArtworkUrl = artwork
                    currentArtwork = null
                    if (artwork.isNotBlank()) {
                        fetchArtwork(artwork)
                    }
                } else if (trackChanged && artwork.isBlank()) {
                    currentArtworkUrl = ""
                    currentArtwork = null
                }

                if (playing) {
                    requestFocus()
                    registerNoisy()
                    acquireWakeLock()
                    promoteForeground()
                } else {
                    unregisterNoisy()
                    releaseWakeLock()
                    publishStateAndNotification()
                    if (foregroundActive) {
                        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_DETACH)
                        foregroundActive = false
                    }
                }
            }
            ACTION_MODES -> {
                val shuffle = intent.getBooleanExtra(EXTRA_SHUFFLE, false)
                val repeat = intent.getIntExtra(EXTRA_REPEAT, 0)
                mediaSession.setShuffleMode(
                    if (shuffle) PlaybackStateCompat.SHUFFLE_MODE_ALL else PlaybackStateCompat.SHUFFLE_MODE_NONE
                )
                mediaSession.setRepeatMode(
                    when (repeat) {
                        1 -> PlaybackStateCompat.REPEAT_MODE_ONE
                        2 -> PlaybackStateCompat.REPEAT_MODE_ALL
                        else -> PlaybackStateCompat.REPEAT_MODE_NONE
                    }
                )
            }
            ACTION_PLAY_PAUSE -> DalyWaveBridge.nativeMediaCommand("toggle", 0)
            ACTION_NEXT -> DalyWaveBridge.nativeMediaCommand("next", 0)
            ACTION_PREV -> DalyWaveBridge.nativeMediaCommand("previous", 0)
            ACTION_STOP, ACTION_CLEAR -> {
                clearSession()
                stopSelf()
            }
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Если воспроизведение на паузе и задачу смахнули — убираем уведомление и останавливаем сервис
        if (!isPlaying) {
            clearSession()
            stopSelf()
        }
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        clearSession()
        mediaSession.release()
        artExecutor.shutdownNow()
        super.onDestroy()
    }

    private fun clearSession() {
        isPlaying = false
        currentArtworkUrl = ""
        currentArtwork = null
        unregisterNoisy()
        abandonFocus()
        releaseWakeLock()
        mediaSession.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setState(PlaybackStateCompat.STATE_STOPPED, 0L, 0f)
                .build()
        )
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        foregroundActive = false
        notificationManager.cancel(NOTIF_ID)
    }

    private fun promoteForeground() {
        val notification = buildNotification()
        updateSessionMetadata()
        updateSessionPlaybackState()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIF_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(NOTIF_ID, notification)
        }
        foregroundActive = true
    }

    private fun publishStateAndNotification() {
        updateSessionMetadata()
        updateSessionPlaybackState()
        notificationManager.notify(NOTIF_ID, buildNotification())
    }

    private fun updateSessionMetadata() {
        val meta = MediaMetadataCompat.Builder()
            .putString(MediaMetadataCompat.METADATA_KEY_TITLE, currentTitle)
            .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, currentArtist)
            .putString(MediaMetadataCompat.METADATA_KEY_ALBUM, currentAlbum)
            .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, currentDurationMs)
            .apply {
                currentArtwork?.let {
                    putBitmap(MediaMetadataCompat.METADATA_KEY_ALBUM_ART, it)
                    putBitmap(MediaMetadataCompat.METADATA_KEY_DISPLAY_ICON, it)
                }
            }
            .build()
        mediaSession.setMetadata(meta)
    }

    private fun updateSessionPlaybackState() {
        val state = if (isPlaying) PlaybackStateCompat.STATE_PLAYING else PlaybackStateCompat.STATE_PAUSED
        val actions = PlaybackStateCompat.ACTION_PLAY or
            PlaybackStateCompat.ACTION_PAUSE or
            PlaybackStateCompat.ACTION_PLAY_PAUSE or
            PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
            PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
            PlaybackStateCompat.ACTION_SEEK_TO or
            PlaybackStateCompat.ACTION_STOP
        mediaSession.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setActions(actions)
                .setState(state, currentPositionMs, if (isPlaying) 1.0f else 0.0f, SystemClock.elapsedRealtime())
                .build()
        )
    }

    private fun buildNotification(): Notification {
        val launchIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val contentIntent = PendingIntent.getActivity(
            this,
            1,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val prevAction = NotificationCompat.Action(
            android.R.drawable.ic_media_previous,
            "Предыдущий",
            servicePendingIntent(ACTION_PREV, 10)
        )
        val playPauseAction = NotificationCompat.Action(
            if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
            if (isPlaying) "Пауза" else "Играть",
            servicePendingIntent(ACTION_PLAY_PAUSE, 11)
        )
        val nextAction = NotificationCompat.Action(
            android.R.drawable.ic_media_next,
            "Следующий",
            servicePendingIntent(ACTION_NEXT, 12)
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_stat_dalywave)
            .setContentTitle(currentTitle)
            .setContentText(currentArtist)
            .setSubText(currentAlbum.takeIf { it.isNotBlank() })
            .setLargeIcon(currentArtwork)
            .setContentIntent(contentIntent)
            .setDeleteIntent(servicePendingIntent(ACTION_STOP, 13))
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setOnlyAlertOnce(true)
            .setOngoing(isPlaying)
            .addAction(prevAction)
            .addAction(playPauseAction)
            .addAction(nextAction)
            .setStyle(
                MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )
            .build()
    }

    private fun servicePendingIntent(action: String, code: Int): PendingIntent {
        val intent = Intent(this, PlaybackService::class.java).apply { this.action = action }
        return PendingIntent.getService(
            this,
            code,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val existing = notificationManager.getNotificationChannel(CHANNEL_ID)
        if (existing != null) return
        val ch = NotificationChannel(CHANNEL_ID, "Воспроизведение", NotificationManager.IMPORTANCE_LOW).apply {
            description = "Управление плеером DalyWave"
            setShowBadge(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        notificationManager.createNotificationChannel(ch)
    }

    private fun requestFocus() {
        if (hasAudioFocus) return
        val attrs = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        val req = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attrs)
            .setOnAudioFocusChangeListener(focusListener)
            .build()
        audioFocusRequest = req
        hasAudioFocus = audioManager.requestAudioFocus(req) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
    }

    private fun abandonFocus() {
        if (!hasAudioFocus) return
        audioFocusRequest?.let { audioManager.abandonAudioFocusRequest(it) }
        audioFocusRequest = null
        hasAudioFocus = false
    }

    private fun registerNoisy() {
        if (noisyRegistered) return
        registerReceiver(noisyReceiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
        noisyRegistered = true
    }

    private fun unregisterNoisy() {
        if (!noisyRegistered) return
        runCatching { unregisterReceiver(noisyReceiver) }
        noisyRegistered = false
    }

    private fun acquireWakeLock() {
        wakeLock?.let {
            if (!it.isHeld) {
                // Ограничиваем 4 часами как страховка, при обновлении трека перезахватывается
                it.acquire(4 * 60 * 60 * 1000L)
            }
        }
    }

    private fun releaseWakeLock() {
        wakeLock?.let {
            if (it.isHeld) runCatching { it.release() }
        }
    }

    private fun fetchArtwork(url: String) {
        artExecutor.execute {
            val bmp = downloadScaledBitmap(url) ?: return@execute
            if (currentArtworkUrl != url) return@execute
            currentArtwork = bmp
            android.os.Handler(mainLooper).post {
                if (currentArtworkUrl == url) {
                    publishStateAndNotification()
                }
            }
        }
    }

    private fun downloadScaledBitmap(rawUrl: String): Bitmap? {
        return try {
            val conn = (URL(rawUrl).openConnection() as HttpURLConnection).apply {
                connectTimeout = 5000
                readTimeout = 8000
                instanceFollowRedirects = true
            }
            val bytes = conn.inputStream.use { it.readBytes() }
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            var sample = 1
            while (bounds.outWidth / sample > 512 || bounds.outHeight / sample > 512) {
                sample *= 2
            }
            val opts = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
        } catch (_: Throwable) {
            null
        }
    }
}
