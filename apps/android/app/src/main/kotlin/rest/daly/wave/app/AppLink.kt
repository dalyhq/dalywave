package rest.daly.wave.app

import android.net.Uri
import rest.daly.wave.api.*

/** Ссылка `dalywave://…` из DalyHub, браузера, уведомления. Формат один на все платформы: docs/app-links.md */
class AppLink(private val uri: Uri) {
    /** Включить, а не показать: `play?type=album&id=…&track=…`; без type — то, что играло. */
    data class Play(val type: String? = null, val id: String = "", val track: String? = null)

    val host = uri.host.orEmpty()
    operator fun get(name: String): String? = uri.getQueryParameter(name)
    val path: String get() {
        val rest = uri.encodedQuery?.split('&')?.filter { it.isNotEmpty() && !it.startsWith("server=") }.orEmpty()
        return "/" + host + uri.encodedPath.orEmpty() + if (rest.isEmpty()) "" else rest.joinToString("&", "?")
    }

    val play: Play? get() {
        if (host != "play") return null
        val type = this["type"] ?: return Play()
        if (type == "liked") return Play(type, track = this["track"])
        val id = this["id"]
        return if (type in kinds && id != null && plain.matches(id)) Play(type, id, this["track"]) else null
    }
    /** Настройки волны; null — с прежними. */
    val wave: WaveSettings? get() {
        if (listOf("mood", "activity", "character", "language").all { this[it] == null }) return null
        return WaveSettings(
            activity = WaveActivity.entries.find { it.raw == this["activity"] && it != WaveActivity.Unknown } ?: WaveActivity.Any,
            character = WaveCharacter.entries.find { it.raw == this["character"] && it != WaveCharacter.Unknown } ?: WaveCharacter.Mix,
            language = WaveLanguage.entries.find { it.raw == this["language"] && it != WaveLanguage.Unknown } ?: WaveLanguage.Any,
            mood = WaveMood.entries.find { it.raw == this["mood"] && it != WaveMood.Unknown } ?: WaveMood.Any,
        )
    }
    /** По какому адресу проверить, что это музыка нашего сервера. null — по ссылке не понять. */
    val probe: String? get() {
        play?.let { p -> return if (p.type in kinds) "/api/${p.type}s/${p.id}" else null }
        val id = uri.pathSegments.singleOrNull()
        return if (host in kinds && id != null && plain.matches(id)) "/api/${host}s/$id" else null
    }
    /** Ссылка названа для другого адреса. Это ещё не чужой сервер: дома к своему ходят и по домашнему адресу. */
    fun elsewhere(base: String): Boolean {
        val server = this["server"] ?: return false
        // Порт по умолчанию — не порт: http и https одного сервера — один и тот же сервер
        fun place(s: String) = Uri.parse(s).let { u -> u.host?.let { it.lowercase() to u.port.takeIf { p -> p != -1 && p != (if (u.scheme.equals("http", true)) 80 else 443) } } }
        return place(server).let { it == null || it != place(base) }
    }

    private companion object {
        val kinds = setOf("album", "artist", "playlist", "track")
        // Прислать ссылку может кто угодно, а id уходит в адреса сервера
        val plain = Regex("[A-Za-z0-9_-]+")
    }
}
