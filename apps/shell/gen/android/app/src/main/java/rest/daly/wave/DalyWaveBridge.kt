package rest.daly.wave

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.Settings
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.browser.customtabs.CustomTabColorSchemeParams
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.lang.ref.WeakReference
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object DalyWaveBridge {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "rest.daly.wave.tokens"
    private const val PREFS_NAME = "dalywave_secure_tokens"
    private const val GCM_IV_LEN = 12
    private const val GCM_TAG_BITS = 128
    private const val REQ_POST_NOTIFICATIONS = 4102

    @Volatile
    private lateinit var appContext: Context

    @Volatile
    private var activityRef: WeakReference<MainActivity>? = null

    @Volatile
    var currentThemeChoice: Int = 0
        private set

    @Volatile
    private var initialized = false

    @Volatile
    private var pendingPushRequest = false

    @JvmStatic
    external fun nativeInit()

    @JvmStatic
    external fun nativeMediaCommand(action: String, value: Long)

    @JvmStatic
    external fun nativeAudioFocus(state: Int)

    @JvmStatic
    external fun nativeBecomingNoisy()

    @JvmStatic
    external fun nativeRouteChanged()

    @JvmStatic
    external fun nativeAppBackground(background: Boolean)

    @JvmStatic
    external fun nativePushOpen(link: String)

    @JvmStatic
    external fun nativePushToken(token: String)

    fun init(context: Context) {
        appContext = context.applicationContext
        if (initialized) return
        synchronized(this) {
            if (initialized) return
            initialized = true
            runCatching { System.loadLibrary("dalywave_shell_lib") }
            nativeInit()
            registerAudioRouteCallback()
        }
    }

    fun setActivity(activity: MainActivity) {
        activityRef = WeakReference(activity)
    }

    fun clearActivity(activity: MainActivity) {
        val current = activityRef?.get()
        if (current === activity) {
            activityRef = null
        }
    }

    fun onBackground(background: Boolean) {
        if (!initialized) return
        nativeAppBackground(background)
    }

    private fun registerAudioRouteCallback() {
        val am = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
        am.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) {
                if (initialized) nativeRouteChanged()
            }

            override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) {
                if (initialized) nativeRouteChanged()
            }
        }, Handler(Looper.getMainLooper()))
    }

    // ---- AndroidKeyStore AES-GCM хранилище токена ----

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        (ks.getKey(KEY_ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        gen.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    @JvmStatic
    @Synchronized
    fun tokenStore(server: String, token: String): Boolean {
        return try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
            val iv = cipher.iv
            val encrypted = cipher.doFinal(token.toByteArray(Charsets.UTF_8))
            val combined = ByteArray(iv.size + encrypted.size)
            System.arraycopy(iv, 0, combined, 0, iv.size)
            System.arraycopy(encrypted, 0, combined, iv.size, encrypted.size)
            val encoded = Base64.encodeToString(combined, Base64.NO_WRAP)
            appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                .edit()
                .putString(server, encoded)
                .commit()
        } catch (_: Throwable) {
            false
        }
    }

    @JvmStatic
    @Synchronized
    fun tokenLoad(server: String): String? {
        val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val encoded = prefs.getString(server, null) ?: return null
        return try {
            val combined = Base64.decode(encoded, Base64.NO_WRAP)
            if (combined.size <= GCM_IV_LEN) return null
            val iv = combined.copyOfRange(0, GCM_IV_LEN)
            val payload = combined.copyOfRange(GCM_IV_LEN, combined.size)
            val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
            val key = ks.getKey(KEY_ALIAS, null) as? SecretKey ?: return null
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(GCM_TAG_BITS, iv))
            String(cipher.doFinal(payload), Charsets.UTF_8)
        } catch (_: Throwable) {
            null
        }
    }

    @JvmStatic
    @Synchronized
    fun tokenDelete(server: String) {
        appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            .edit()
            .remove(server)
            .commit()
    }

    // ---- Вход, устройство, тема, отклик, сеть ----

    @JvmStatic
    fun openAuthTab(url: String): Boolean {
        val uri = Uri.parse(url)
        val activity = activityRef?.get()
        val colors = CustomTabColorSchemeParams.Builder()
            .setToolbarColor(0xFF08090C.toInt())
            .build()
        val customTabs = CustomTabsIntent.Builder()
            .setDefaultColorSchemeParams(colors)
            .setShowTitle(true)
            .build()
        return try {
            if (activity != null) {
                customTabs.launchUrl(activity, uri)
            } else {
                customTabs.intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                appContext.startActivity(customTabs.intent.setData(uri))
            }
            true
        } catch (_: Throwable) {
            try {
                val fallback = Intent(Intent.ACTION_VIEW, uri).apply {
                    if (activity == null) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                (activity ?: appContext).startActivity(fallback)
                true
            } catch (_: Throwable) {
                false
            }
        }
    }

    @JvmStatic
    fun deviceModel(): String {
        val manufacturer = Build.MANUFACTURER?.trim().orEmpty()
        val model = Build.MODEL?.trim().orEmpty()
        return when {
            model.isEmpty() -> "Android"
            manufacturer.isEmpty() -> model
            model.startsWith(manufacturer, ignoreCase = true) -> model
            else -> "${manufacturer.replaceFirstChar { it.uppercase() }} $model"
        }
    }

    @JvmStatic
    fun applyTheme(choice: Int) {
        currentThemeChoice = choice
        val activity = activityRef?.get() ?: return
        activity.runOnUiThread { activity.applySystemBarsTheme(choice) }
    }

    @JvmStatic
    fun haptic(kind: String) {
        val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            (appContext.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            appContext.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
        } ?: return
        if (!vibrator.hasVibrator()) return

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val effectId = when (kind) {
                "light", "soft", "selection" -> VibrationEffect.EFFECT_TICK
                "heavy", "rigid", "warning", "error" -> VibrationEffect.EFFECT_HEAVY_CLICK
                else -> VibrationEffect.EFFECT_CLICK
            }
            vibrator.vibrate(VibrationEffect.createPredefined(effectId))
        } else {
            val ms = when (kind) {
                "light", "soft", "selection" -> 12L
                "heavy", "rigid", "warning", "error" -> 30L
                else -> 20L
            }
            val amp = when (kind) {
                "light", "soft", "selection" -> 70
                "heavy", "rigid", "warning", "error" -> 180
                else -> 120
            }
            vibrator.vibrate(VibrationEffect.createOneShot(ms, amp))
        }
    }

    @JvmStatic
    fun networkKind(): Int {
        val cm = appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            ?: return 3
        val net = cm.activeNetwork ?: return 0
        val caps = cm.getNetworkCapabilities(net) ?: return 0
        if (!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) return 0
        return when {
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> 1
            caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> 2
            else -> 3
        }
    }

    // ---- Аудио маршруты ----

    @JvmStatic
    fun audioRoutes(): String {
        val am = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return "[]"
        val devices = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        val picked = pickActiveRoute(devices)
        val out = JSONArray()
        if (picked != null) {
            val (kind, name) = picked
            out.put(JSONObject().apply {
                put("id", kind)
                put("name", name)
                put("kind", kind)
            })
        }
        return out.toString()
    }

    private fun pickActiveRoute(devices: Array<AudioDeviceInfo>): Pair<String, String>? {
        val btTypes = buildList {
            add(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                add(AudioDeviceInfo.TYPE_BLE_HEADSET)
                add(AudioDeviceInfo.TYPE_BLE_SPEAKER)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                add(AudioDeviceInfo.TYPE_BLE_BROADCAST)
            }
        }
        val wiredTypes = listOf(AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES)
        val usbTypes = listOf(AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_USB_DEVICE)
        val hdmiTypes = listOf(AudioDeviceInfo.TYPE_HDMI, AudioDeviceInfo.TYPE_HDMI_ARC)

        fun firstOf(types: List<Int>): AudioDeviceInfo? =
            devices.firstOrNull { it.type in types }

        firstOf(btTypes)?.let { return "bluetooth" to (it.productName?.toString()?.takeIf { n -> n.isNotBlank() } ?: "Bluetooth") }
        firstOf(wiredTypes)?.let { return "headphones" to (it.productName?.toString()?.takeIf { n -> n.isNotBlank() } ?: "Наушники") }
        firstOf(usbTypes)?.let { return "usb" to (it.productName?.toString()?.takeIf { n -> n.isNotBlank() } ?: "USB Audio") }
        firstOf(hdmiTypes)?.let { return "hdmi" to (it.productName?.toString()?.takeIf { n -> n.isNotBlank() } ?: "HDMI") }
        devices.firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }?.let {
            return "builtin" to "Динамик телефона"
        }
        return null
    }

    @JvmStatic
    fun showOutputPicker(): Boolean {
        val activity = activityRef?.get()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val panel = Intent(Settings.Panel.ACTION_VOLUME).apply {
                if (activity == null) addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            try {
                (activity ?: appContext).startActivity(panel)
                return true
            } catch (_: Throwable) {
                // Запасной путь — системная панель громкости/вывода ниже
            }
        }
        val am = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return false
        am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_SAME, AudioManager.FLAG_SHOW_UI)
        return true
    }

    // ---- Плеер / MediaSession ----

    @JvmStatic
    fun updateNowPlaying(
        title: String,
        artist: String,
        album: String,
        artworkUrl: String,
        durationMs: Long,
        positionMs: Long,
        playing: Boolean,
        trackChanged: Boolean,
    ) {
        val intent = Intent(appContext, PlaybackService::class.java).apply {
            action = PlaybackService.ACTION_UPDATE
            putExtra(PlaybackService.EXTRA_TITLE, title)
            putExtra(PlaybackService.EXTRA_ARTIST, artist)
            putExtra(PlaybackService.EXTRA_ALBUM, album)
            putExtra(PlaybackService.EXTRA_ARTWORK, artworkUrl)
            putExtra(PlaybackService.EXTRA_DURATION_MS, durationMs)
            putExtra(PlaybackService.EXTRA_POSITION_MS, positionMs)
            putExtra(PlaybackService.EXTRA_PLAYING, playing)
            putExtra(PlaybackService.EXTRA_TRACK_CHANGED, trackChanged)
        }
        try {
            if (playing) {
                ContextCompat.startForegroundService(appContext, intent)
            } else {
                appContext.startService(intent)
            }
        } catch (_: Throwable) {
            // Сервис не может быть запущен в фоне на паузе, если ещё не создан — игнорируем
        }
    }

    @JvmStatic
    fun clearNowPlaying() {
        try {
            appContext.startService(
                Intent(appContext, PlaybackService::class.java).apply {
                    action = PlaybackService.ACTION_CLEAR
                }
            )
        } catch (_: Throwable) {
        }
    }

    @JvmStatic
    fun setMediaModes(shuffle: Boolean, repeatMode: Int) {
        try {
            appContext.startService(
                Intent(appContext, PlaybackService::class.java).apply {
                    action = PlaybackService.ACTION_MODES
                    putExtra(PlaybackService.EXTRA_SHUFFLE, shuffle)
                    putExtra(PlaybackService.EXTRA_REPEAT, repeatMode)
                }
            )
        } catch (_: Throwable) {
        }
    }

    // ---- Push (опциональный Firebase при наличии google-services.json) ----

    @JvmStatic
    fun pushSupported(): Boolean {
        return try {
            val appCls = Class.forName("com.google.firebase.FirebaseApp")
            val apps = appCls.getMethod("getApps", Context::class.java).invoke(null, appContext) as? List<*>
            Class.forName("com.google.firebase.messaging.FirebaseMessaging")
            !apps.isNullOrEmpty()
        } catch (_: Throwable) {
            false
        }
    }

    @JvmStatic
    fun pushPermission(): Int {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return 2
        val granted = ContextCompat.checkSelfPermission(
            appContext,
            Manifest.permission.POST_NOTIFICATIONS
        ) == PackageManager.PERMISSION_GRANTED
        if (granted) return 2
        val activity = activityRef?.get()
        return if (activity != null && ActivityCompat.shouldShowRequestPermissionRationale(activity, Manifest.permission.POST_NOTIFICATIONS)) {
            1
        } else {
            0
        }
    }

    @JvmStatic
    fun pushRequestToken(prompt: Boolean) {
        if (!pushSupported()) {
            nativePushToken("")
            return
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                appContext,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                val activity = activityRef?.get()
                if (!prompt || activity == null) {
                    nativePushToken("")
                    return
                }
                pendingPushRequest = true
                ActivityCompat.requestPermissions(
                    activity,
                    arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                    REQ_POST_NOTIFICATIONS
                )
                return
            }
        }
        fetchFirebaseToken()
    }

    fun onPermissionsResult(requestCode: Int, grantResults: IntArray) {
        if (requestCode != REQ_POST_NOTIFICATIONS || !pendingPushRequest) return
        pendingPushRequest = false
        val granted = grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED
        if (granted) {
            fetchFirebaseToken()
        } else {
            nativePushToken("")
        }
    }

    private fun fetchFirebaseToken() {
        try {
            val fmCls = Class.forName("com.google.firebase.messaging.FirebaseMessaging")
            val fm = fmCls.getMethod("getInstance").invoke(null)
            val task = fmCls.getMethod("getToken").invoke(fm)
            val listenerCls = Class.forName("com.google.android.gms.tasks.OnCompleteListener")
            val proxy = java.lang.reflect.Proxy.newProxyInstance(
                listenerCls.classLoader,
                arrayOf(listenerCls)
            ) { _, method, args ->
                if (method.name == "onComplete" && args != null && args.isNotEmpty()) {
                    val t = args[0]
                    val ok = t.javaClass.getMethod("isSuccessful").invoke(t) as? Boolean ?: false
                    val token = if (ok) t.javaClass.getMethod("getResult").invoke(t) as? String else null
                    nativePushToken(token.orEmpty())
                }
                null
            }
            task.javaClass.getMethod("addOnCompleteListener", listenerCls).invoke(task, proxy)
        } catch (_: Throwable) {
            nativePushToken("")
        }
    }
}
