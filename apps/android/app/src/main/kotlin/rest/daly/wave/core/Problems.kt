package rest.daly.wave.core

import kotlinx.serialization.Serializable

/** Шаг перед проблемой: вид экрана или отказ сервера. */
@Serializable data class Step(val ago: Int, val kind: String, val what: String)

/** Последние шаги для разбора проблемы. Живут в памяти и уходят только вместе с сообщением или сбоем. */
object Steps {
    private const val KEEP = 30
    private class Mark(val at: Long, val kind: String, val what: String)
    private val marks = ArrayDeque<Mark>()

    fun screen(name: String) = add("screen", name)
    /** Поиск в адресе — это слова человека; номера уберёт сервер. */
    fun api(method: String, path: String, status: Int) = add("api", "$method ${path.substringBefore('?')} $status")
    private fun add(kind: String, what: String) = synchronized(marks) {
        if (marks.lastOrNull()?.let { it.kind == kind && it.what == what } == true) marks.removeLast()
        marks.addLast(Mark(System.nanoTime(), kind, what))
        while (marks.size > KEEP) marks.removeFirst()
    }
    val all: List<Step> get() = synchronized(marks) { val now = System.nanoTime(); marks.map { Step(((now - it.at) / 1_000_000_000).toInt(), it.kind, it.what) } }
    /** Экран, с которого пришли жаловаться. */
    val place: String? get() = synchronized(marks) { marks.lastOrNull { it.kind == "screen" }?.what }

    /** «JoinPlaylist» → «join-playlist»: так же называют экраны остальные приложения. */
    fun word(s: String): String = buildString { for (c in s) { if (c.isUpperCase() && isNotEmpty()) append('-'); append(c.lowercaseChar()) } }
}

/** Тело POST /api/problems. */
@Serializable data class Letter(val text: String, val app: String, val system: String, val screen: String? = null, val trail: List<Step> = emptyList(), val shot: String? = null)

/** Тело POST /api/errors: приложение закрылось само. */
@Serializable data class Crash(val kind: String, val message: String, val frames: List<Frame>, val app: String, val system: String, val screen: String? = null, val trail: List<Step> = emptyList(), val crash: Boolean = true) {
    @Serializable data class Frame(val module: String, val function: String, val file: String? = null, val line: Int? = null)
    companion object {
        /** Причина важнее обёртки: в ней место, где сломалось. */
        fun of(e: Throwable, app: String, system: String): Crash {
            var root = e
            repeat(10) { root = root.cause ?: return@repeat }
            return Crash(root.javaClass.name, root.message.orEmpty().take(500), root.stackTrace.take(100).map { Frame(it.className, it.methodName, it.fileName, it.lineNumber.takeIf { n -> n > 0 }) }, app, system, Steps.place, Steps.all)
        }
    }
}
