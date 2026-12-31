package rest.daly.wave

import android.annotation.SuppressLint
import android.app.Application
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.content.edit
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.disk.directory
import coil3.intercept.Interceptor
import coil3.memory.MemoryCache
import coil3.request.CachePolicy
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.ImageResult
import coil3.request.SuccessResult
import coil3.request.crossfade
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import rest.daly.wave.api.read
import rest.daly.wave.app.AppModel
import rest.daly.wave.app.Prefs
import rest.daly.wave.app.app
import rest.daly.wave.app.booted
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.Words
import rest.daly.wave.system.Crashes
import rest.daly.wave.system.DownloadService
import rest.daly.wave.system.Host
import rest.daly.wave.system.Push
import rest.daly.wave.system.Sound

class DalyWaveApp : Application(), SingletonImageLoader.Factory {
    override fun onCreate() {
        super.onCreate()
        Crashes.watch(this)
        val prefs = getSharedPreferences("dalywave", MODE_PRIVATE)
        Prefs.store = prefs
        Words.start(this, prefs)
        MainScope().launch {
            val legacy = if (prefs.getBoolean("legacy.done", false)) emptyMap() else legacy().also { if (it.isNotEmpty()) Prefs.adopt(it) }
            val host = Host(this@DalyWaveApp)
            app = AppModel(this@DalyWaveApp, host.config(legacy), host::ask)
            prefs.edit { putBoolean("legacy.done", true) }
            host.attach(app.core)
            Sound.start(this@DalyWaveApp)
            Push.start(this@DalyWaveApp)
            app.library.busy = { if (DownloadService.left() > 0) DownloadService.need(this@DalyWaveApp) }
            app.library.cover = { SingletonImageLoader.get(this@DalyWaveApp).enqueue(ImageRequest.Builder(this@DalyWaveApp).data(app.url(it)).memoryCachePolicy(CachePolicy.DISABLED).build()) }
            app.start()
            booted = true
        }
    }

    /**
     * Настройки прежнего приложения лежат в хранилище его WebView: открываем пустую страницу того же адреса и читаем
     * один раз. Не вышло за две секунды — приложение просто начнёт со своих.
     */
    @SuppressLint("SetJavaScriptEnabled")
    private suspend fun legacy(): Map<String, String> {
        if (!dataDir.resolve("app_webview").exists()) return emptyMap()
        val done = CompletableDeferred<Map<String, String>>()
        val view = runCatching { WebView(this) }.getOrNull() ?: return emptyMap()
        view.settings.javaScriptEnabled = true
        view.settings.domStorageEnabled = true
        val origins = ArrayDeque(listOf("http://tauri.localhost/", "https://tauri.localhost/"))
        fun next() { origins.removeFirstOrNull()?.let { view.loadDataWithBaseURL(it, "<html></html>", "text/html", "utf-8", null) } ?: done.complete(emptyMap()) }
        view.webViewClient = object : WebViewClient() {
            override fun onPageFinished(v: WebView, url: String?) = v.evaluateJavascript("JSON.stringify(Object.fromEntries(Object.entries(localStorage).filter(([k])=>k.startsWith('dw.'))))") { answer ->
                val text = runCatching { answer.toByteArray().read<JsonPrimitive>().content.toByteArray().read<JsonObject>() }.getOrNull()
                if (text.isNullOrEmpty()) next() else done.complete(text.mapValues { (it.value as? JsonPrimitive)?.content.orEmpty() })
            }
        }
        next()
        return withTimeoutOrNull(2000) { done.await() }.orEmpty().also { Handler(Looper.getMainLooper()).post { view.destroy() } }
    }

    /** Нет сети — та же обложка другого размера, если она уже на устройстве. */
    private suspend fun near(chain: Interceptor.Chain): ImageResult {
        val r = chain.proceed()
        val url = chain.request.data as? String ?: return r
        val size = covers.find { "/$it" in url } ?: return r
        if (r is ErrorResult) for (other in covers - size) {
            val x = chain.withRequest(chain.request.newBuilder().data(url.replace("/$size", "/$other")).networkCachePolicy(CachePolicy.DISABLED).build()).proceed()
            if (x is SuccessResult) return x
        }
        return r
    }
    private val covers = listOf("250.jpg", "500.jpg", "1000.jpg")

    /** Адрес картинки содержит версию (`?v=`): скачанное не устаревает и годится без сети. */
    override fun newImageLoader(context: Context) = ImageLoader.Builder(context).crossfade(220)
        .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.2).build() }
        .diskCache { DiskCache.Builder().directory(cacheDir.resolve("covers")).maxSizeBytes(512L shl 20).build() }
        .components { add(::near); add(coil3.network.okhttp.OkHttpNetworkFetcherFactory(callFactory = { okhttp3.OkHttpClient.Builder().dispatcher(okhttp3.Dispatcher().apply { maxRequestsPerHost = 6 }).build() })) }
        .build()
}
