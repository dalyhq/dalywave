package rest.daly.wave.system

import android.annotation.SuppressLint
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaRouter2
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import rest.daly.wave.PlaybackService
import rest.daly.wave.api.element
import rest.daly.wave.app.app
import rest.daly.wave.core.t

/** Наушники или колонка, куда идёт звук; `null` — динамик самого устройства. */
object Output {
    var name by mutableStateOf<String?>(null)
    private val own = setOf(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER, AudioDeviceInfo.TYPE_BUILTIN_EARPIECE, AudioDeviceInfo.TYPE_BUILTIN_SPEAKER_SAFE, AudioDeviceInfo.TYPE_TELEPHONY, AudioDeviceInfo.TYPE_REMOTE_SUBMIX, AudioDeviceInfo.TYPE_BUS, AudioDeviceInfo.TYPE_BLUETOOTH_SCO)
    private val wired = setOf(AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_LINE_ANALOG)
    fun current(context: Context): String? = context.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_OUTPUTS).filter { it.type !in own }
        // У проводных имя — это имя самого телефона
        .maxByOrNull { if (it.type in wired) 1 else 2 }?.let { if (it.type in wired) t("devices.wired") else it.productName.toString() }

    /** Системный выбор вывода; у старых версий — экран Bluetooth. */
    fun pick(context: Context) {
        if (Build.VERSION.SDK_INT >= 34 && MediaRouter2.getInstance(context).showSystemOutputSwitcher()) return
        val panel = Intent("com.android.settings.panel.action.MEDIA_OUTPUT").putExtra("com.android.settings.panel.extra.PACKAGE_NAME", context.packageName)
        runCatching { context.startActivity(panel) }.onFailure { runCatching { context.startActivity(Intent(Settings.ACTION_BLUETOOTH_SETTINGS)) } }
    }
}

/** Звук рядом с другими приложениями: фокус, наушники, сон процессора и служба, которая держит музыку в фоне. */
object Sound {
    private lateinit var context: Context
    private val audio by lazy { context.getSystemService(AudioManager::class.java) }
    private var focused = false
    /** Прервал звонок или голосовой помощник — после него продолжим сами. */
    private var resume = false
    private var controller: ListenableFuture<MediaController>? = null
    private val wake by lazy { context.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "dalywave:play").apply { setReferenceCounted(false) } }
    @Suppress("DEPRECATION") private val wifi by lazy { context.applicationContext.getSystemService(WifiManager::class.java).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "dalywave:play").apply { setReferenceCounted(false) } }

    private val request by lazy {
        AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setWillPauseWhenDucked(true).setOnAudioFocusChangeListener { change ->
                when (change) {
                    AudioManager.AUDIOFOCUS_LOSS -> { resume = false; focused = false; app.player.pause() }
                    AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> if (app.player.isPlaying) { resume = true; app.player.pause() }
                    AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> app.core.signal("duck", element(true))
                    AudioManager.AUDIOFOCUS_GAIN -> { app.core.signal("duck", element(false)); if (resume) { resume = false; app.player.play() } }
                }
            }.build()
    }
    private val noisy = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { resume = false; app.player.pause() } }

    fun start(c: Context) {
        context = c
        audio.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(d: Array<out AudioDeviceInfo>) = moved()
            override fun onAudioDevicesRemoved(d: Array<out AudioDeviceInfo>) = moved()
        }, null)
        ContextCompat.registerReceiver(c, noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_EXPORTED)
        app.player.watch(::changed)
    }
    private fun moved() { Output.name = Output.current(context); app.core.signal("route") }

    @SuppressLint("WakelockTimeout")
    private fun changed() {
        val here = app.player.isPlaying && !app.player.now.device.mirrored
        if (here) {
            if (!focused) focused = audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
            wake.acquire(); wifi.acquire()
        } else {
            if (wake.isHeld) wake.release()
            if (wifi.isHeld) wifi.release()
            // Пауза от прерывания: фокус ещё наш, иначе не узнаем, что можно продолжать
            if (focused && !resume && app.player.track == null) { audio.abandonAudioFocusRequest(request); focused = false }
        }
        // Служба с MediaSession живёт, пока приложение за неё держится; на передний план её выводит Media3
        if (app.player.track != null && controller == null) controller = MediaController.Builder(context, SessionToken(context, ComponentName(context, PlaybackService::class.java))).buildAsync()
    }
}
