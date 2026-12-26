package rest.daly.wave.system

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import rest.daly.wave.BuildConfig
import rest.daly.wave.api.element
import rest.daly.wave.api.get
import rest.daly.wave.api.obj
import rest.daly.wave.api.string
import rest.daly.wave.core.Core
import rest.daly.wave.core.Words
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Ответы системы ядру: сеть, наушники, хранилище ключей. */
class Host(private val context: Context) {
    private val net = context.getSystemService(ConnectivityManager::class.java)

    fun config(legacy: Map<String, String>) = obj(
        // Те же папки, что у прежнего приложения: база и загрузки на месте
        "dataDir" to context.dataDir.path, "configDir" to context.dataDir.path,
        "platform" to "android", "kind" to if (context.resources.configuration.smallestScreenWidthDp >= 600) "tablet" else "phone",
        "version" to BuildConfig.VERSION_NAME, "deviceName" to deviceName,
        "defaultServer" to (Debug.server ?: BuildConfig.SERVER.ifEmpty { null }), "demoServer" to Debug.demo, "strings" to Words.forCore, "locale" to Words.code, "legacy" to legacy, "volumeCap" to Debug.volume,
    ).let { o -> kotlinx.serialization.json.JsonObject(o.filterValues { it != JsonNull }) }

    fun attach(core: Core) = net.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) = core.signal("network")
        override fun onLost(n: Network) = core.signal("network")
    })

    fun ask(what: String, args: JsonElement): JsonElement? = when (what) {
        "network" -> element(network)
        "headphones" -> element(Output.current(context) != null)
        "systemDownloads" -> element(false)
        "secret.load" -> secret { Debug.token ?: load(args["server"].string.orEmpty()) }
        "secret.store" -> secret { store(args["server"].string.orEmpty(), args["token"].string.orEmpty()); null }
        "secret.delete" -> secret { prefs.edit(commit = true) { remove(args["server"].string) }; null }
        else -> null
    }
    private val network: String get() {
        val c = net.getNetworkCapabilities(net.activeNetwork) ?: return "none"
        return if (!c.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) "none" else if (c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || c.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) "wifi" else if (c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)) "cellular" else "unknown"
    }

    // Токен устройства — та же запись и тот же ключ Android Keystore, что у прежнего приложения: вход переживает обновление

    private val prefs = context.getSharedPreferences("dalywave_secure_tokens", Context.MODE_PRIVATE)
    private fun secret(f: () -> String?) = runCatching { obj("ok" to f()) }.getOrElse { obj("error" to (it.message ?: it.toString())) }
    private fun key(create: Boolean): SecretKey? {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(KEY, null) as? SecretKey)?.let { return it }
        if (!create) return null
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build())
            generateKey()
        }
    }
    private fun store(server: String, token: String) {
        val c = Cipher.getInstance(AES).apply { init(Cipher.ENCRYPT_MODE, key(true)) }
        prefs.edit(commit = true) { putString(server, Base64.encodeToString(c.iv + c.doFinal(token.toByteArray()), Base64.NO_WRAP)) }
    }
    private fun load(server: String): String? {
        val all = Base64.decode(prefs.getString(server, null) ?: return null, Base64.NO_WRAP)
        if (all.size <= 12) return null
        val key = key(false) ?: return null
        // Ключ сменился (сброс блокировки экрана) — запись не прочесть уже никогда, проще войти заново
        return runCatching { String(Cipher.getInstance(AES).apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, all, 0, 12)) }.doFinal(all, 12, all.size - 12)) }.getOrNull()
    }

    companion object {
        private const val KEY = "rest.daly.wave.tokens"
        private const val AES = "AES/GCM/NoPadding"
        val deviceName: String get() = Build.MODEL.let { if (it.startsWith(Build.MANUFACTURER, true)) it else "${Build.MANUFACTURER} $it" }.replaceFirstChar { it.uppercase() }
    }
}
