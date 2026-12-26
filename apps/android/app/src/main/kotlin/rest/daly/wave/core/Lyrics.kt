package rest.daly.wave.core

import rest.daly.wave.api.LyricsLine

/**
 * Текст песни для показа: строки, проигрыши и оценка слов (apps/ui/app/utils/lyrics.ts).
 * Сервер знает только начало каждой строки; конец строки и время слов — оценка по слогам.
 */
data class LyricItem(val kind: Kind, val start: Double, val end: Double, val main: String = "", val backing: String = "", val words: List<Word> = emptyList()) {
    enum class Kind { Line, Pause, End }
    data class Word(val text: String, val start: Double, val end: Double) { fun progress(ms: Double) = ((ms - start) / maxOf(120.0, end - start)).coerceIn(0.0, 1.0).toFloat() }

    companion object {
        /** Строка загорается чуть раньше: глаз успевает к началу пения. */
        const val LEAD = 250
        private const val VOWELS = "аеёиоуыэюяєіїaeiouyäöüéèáíóúàùâêîôûæøå"
        fun syllables(word: String) = word.lowercase().count { it in VOWELS }.coerceAtLeast(1)
        private fun sing(text: String) = (text.split(" ").sumOf(::syllables) * 240.0 + 500).coerceIn(1300.0, 7000.0)

        fun build(source: List<LyricsLine>, durationMs: Int): List<LyricItem> {
            val lines = source.map { it.tMs.coerceAtLeast(0).toDouble() to it.text.trim() }.sortedBy { it.first }
            val first = lines.firstOrNull { it.second.isNotEmpty() }?.first ?: return emptyList()
            val total = maxOf(durationMs.toDouble(), lines.last().first + 1)
            val out = mutableListOf<LyricItem>()
            if (first >= 4000) out += LyricItem(Kind.Pause, 0.0, first)
            lines.forEachIndexed { k, (at, text) ->
                val next = lines.getOrNull(k + 1)
                if (text.isEmpty()) {
                    // Пустая строка — проигрыш; короткий вдох не показываем
                    if (at < first || out.lastOrNull()?.kind != Kind.Line) return@forEachIndexed
                    val after = lines.drop(k + 1).firstOrNull { it.second.isNotEmpty() }?.first
                    val end = after ?: total
                    if (end - at >= 3000) out += LyricItem(if (after == null) Kind.End else Kind.Pause, at, end)
                    return@forEachIndexed
                }
                var backing = Regex("""\(([^)]*)\)""").findAll(text).map { it.groupValues[1].trim() }.filter { it.isNotEmpty() }.joinToString(" ")
                var main = text.replace(Regex("""\([^)]*\)"""), "").replace(Regex("""\s+"""), " ").trim()
                if (main.isEmpty()) { main = backing; backing = "" }
                if (main.isEmpty()) return@forEachIndexed
                val estimate = sing(main)
                val slot = (next?.first ?: total) - at
                var end = next?.first ?: total
                var tail: LyricItem? = null
                if (next != null && next.second.isNotEmpty() && slot > estimate + 5000) { end = at + estimate; tail = LyricItem(Kind.Pause, end, next.first) }
                else if (next == null && slot > estimate + 3000) { end = at + estimate; tail = LyricItem(Kind.End, end, total) }
                // Слова по очереди — только когда конец строки известен и темп похож на пение
                val parts = main.split(" ")
                val sum = parts.sumOf(::syllables)
                val words = mutableListOf<Word>()
                if (tail == null && next != null && next.second.isNotEmpty() && sum > 1 && (end - at) / sum in 120.0..600.0) {
                    val span = (end - at) * if (backing.isEmpty()) 0.9 else 0.7
                    var done = 0
                    for (w in parts) { val a = at + span * done / sum; done += syllables(w); words += Word(w, a, at + span * done / sum) }
                }
                out += LyricItem(Kind.Line, at, end, main, backing, words)
                tail?.let { out += it }
            }
            return out
        }
    }
}
