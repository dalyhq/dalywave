package rest.daly.wave.app

import android.util.LruCache
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import kotlinx.coroutines.launch
import rest.daly.wave.core.CoreError
import rest.daly.wave.ui.Bar
import rest.daly.wave.ui.ErrorView
import rest.daly.wave.ui.Spinner

/** Последние ответы сервера: вернулись на экран — он уже нарисован. */
object RemoteCache : LruCache<String, Any>(80)

/** Ответ сервера на экране: сперва то, что уже показывали, потом свежее. */
class Remote<T : Any>(private val get: suspend (String) -> T) {
    var value by mutableStateOf<T?>(null); private set
    var error by mutableStateOf<CoreError?>(null); private set
    private var path = ""

    @Suppress("UNCHECKED_CAST")
    fun show(path: String) {
        if (path == this.path) return
        this.path = path
        value = RemoteCache.get(path) as T?
        error = null
    }
    suspend fun load(path: String = this.path) {
        show(path)
        try {
            val fresh = get(path)
            if (path != this.path) return
            RemoteCache.put(path, fresh)
            value = fresh; error = null
        } catch (e: CoreError) { if (path == this.path) error = e }
    }
    fun edit(change: (T) -> T) { value = value?.let(change)?.also { RemoteCache.put(path, it) } }
}

/** Ответ сервера для части экрана: `null`, пока его нет. */
@Composable inline fun <reified T : Any> remote(path: String?, vararg keys: Any?): Remote<T> {
    val r = remember { Remote<T> { app.core.get(it) } }
    if (path != null) r.show(path)
    LaunchedEffect(path, *keys) { path?.let { r.load(it) } }
    return r
}

/** Экран, который показывает один ответ сервера: загрузка, ошибка с повтором, обновление потянув. */
@Composable inline fun <reified T : Any> RemoteView(path: String, vararg keys: Any?, crossinline content: @Composable BoxScope.(T, Remote<T>) -> Unit) {
    val r = remote<T>(path, *keys)
    Pull({ r.load() }) {
        r.value?.let { content(it, r) } ?: Column(Modifier.fillMaxSize().statusBarsPadding()) { Bar(null); Box(Modifier.fillMaxSize(), Alignment.Center) { r.error?.let { ErrorView(it) { r.load() } } ?: Spinner() } }
    }
}

@Composable fun Pull(load: suspend () -> Unit, content: @Composable BoxScope.() -> Unit) {
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    PullToRefreshBox(busy, { busy = true; scope.launch { load(); busy = false } }, Modifier.fillMaxSize(), content = content)
}
