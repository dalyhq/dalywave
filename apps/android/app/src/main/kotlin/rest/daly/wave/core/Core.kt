package rest.daly.wave.core

import android.content.Context
import android.net.Uri
import android.util.Log
import kotlinx.coroutines.CancellableContinuation
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import rest.daly.wave.api.get
import rest.daly.wave.api.int
import rest.daly.wave.api.obj
import rest.daly.wave.api.read
import rest.daly.wave.api.string
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** Договор с ядром: crates/client/ffi/src/android.rs. */
object Native {
    init { System.loadLibrary("dalywave") }
    @JvmStatic external fun start(context: Context, config: ByteArray, host: NativeHost): Long
    @JvmStatic external fun call(handle: Long, id: Long, name: String, json: ByteArray)
    @JvmStatic external fun signal(handle: Long, name: String, json: ByteArray)
    @JvmStatic external fun close(handle: Long, stop: Boolean)
}
interface NativeHost {
    fun event(name: String, json: ByteArray)
    fun reply(id: Long, ok: Boolean, json: ByteArray)
    fun ask(what: String, json: ByteArray): ByteArray?
}

/** Ошибка ядра: по `code` экран выбирает слова. */
class CoreError(val status: Int = 0, val code: String = "internal", message: String = "") : Exception(message) {
    val isNetwork get() = status == 0
}

/** Ядро приложения (crates/client): вызвать, сообщить, слушать события. Живёт до конца процесса. */
class Core(context: Context, config: JsonObject, private val ask: (String, JsonElement) -> JsonElement?, private val event: (String, ByteArray) -> Unit) : NativeHost {
    private val next = AtomicLong(1)
    private val waiting = ConcurrentHashMap<Long, CancellableContinuation<ByteArray>>()
    val scope = CoroutineScope(Dispatchers.Main.immediate + kotlinx.coroutines.SupervisorJob())
    private val handle = Native.start(context, config.toString().toByteArray(), this).also { if (it == 0L) throw CoreError(500, message = "ядро не запустилось") }

    override fun event(name: String, json: ByteArray) {
        if (name != "log") return event.invoke(name, json)
        val line = json.read<JsonElement>()
        val text = "${line["target"].string}: ${line["message"].string}"
        when (line["level"].string) { "error" -> Log.e(TAG, text); "warn" -> Log.w(TAG, text); else -> Log.i(TAG, text) }
    }
    override fun reply(id: Long, ok: Boolean, json: ByteArray) {
        val c = waiting.remove(id) ?: return
        if (ok) c.resume(json) else c.resumeWithException(runCatching { json.read<JsonElement>() }.getOrNull().let { CoreError(it["status"].int ?: 0, it["code"].string ?: "internal", it["message"].string.orEmpty()) })
    }
    override fun ask(what: String, json: ByteArray): ByteArray? = ask.invoke(what, json.read())?.toString()?.toByteArray()

    suspend fun data(name: String, body: JsonElement = JsonNull): ByteArray = try {
        suspendCancellableCoroutine { c ->
            val id = next.incrementAndGet()
            waiting[id] = c
            Native.call(handle, id, name, body.toString().toByteArray())
        }
    } catch (e: CoreError) {
        // Отказ сервера — шаг для сообщения о проблеме
        body["method"].string?.let { method -> body["path"].string?.let { Steps.api(method, it, e.status) } }
        throw e
    }
    suspend inline fun <reified T> call(name: String, body: JsonElement = JsonNull): T {
        val data = data(name, body)
        return withContext(Dispatchers.Default) {
            runCatching { data.read<T>() }.getOrElse { Log.e(TAG, "$name: ответ не разобран: $it"); throw CoreError(500, "bad_answer", it.message.orEmpty()) }
        }
    }
    /** Команда, ответ которой не нужен; ошибка попадёт в журнал. */
    fun send(name: String, body: JsonElement = JsonNull) {
        scope.launch { runCatching { data(name, body) }.onFailure { Log.e(TAG, "$name: ${it.message}") } }
    }
    fun signal(name: String, body: JsonElement = JsonNull) = Native.signal(handle, name, body.toString().toByteArray())
    /** Досчитать и отправить прослушивания — до 2,5 с. */
    fun close() = Native.close(handle, false)

    // API сервера

    suspend inline fun <reified T> api(method: String, path: String, body: JsonElement = JsonNull): T = call("api", obj("method" to method, "path" to path, "body" to body))
    suspend inline fun <reified T> get(path: String): T = api("GET", path)
    /** Запрос без полезного ответа. */
    suspend fun run(method: String, path: String, body: JsonElement = JsonNull) { data("api", obj("method" to method, "path" to path, "body" to body)) }

    companion object { const val TAG = "DalyWave" }
}

/** Значение для адреса запроса. */
val String.query: String get() = Uri.encode(this)
