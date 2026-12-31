package rest.daly.wave.system

import android.content.Intent
import android.util.Log
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import rest.daly.wave.api.get
import rest.daly.wave.api.number
import rest.daly.wave.api.read
import rest.daly.wave.api.string
import rest.daly.wave.app.*
import rest.daly.wave.core.Words
import rest.daly.wave.ui.slides
import java.io.File

/**
 * Проверки: `files/dev.json` подменяет вход, сервер и громкость, а строка `drive` в запуске открывает нужный экран.
 * `adb shell am start -n rest.daly.wave/.MainActivity --es drive "lyrics"`
 */
object Debug {
    private val dev: JsonElement? by lazy { runCatching { File("/data/data/rest.daly.wave/files/dev.json").readBytes().read<JsonObject>() }.getOrNull() }
    val token get() = dev["token"].string
    val server get() = dev["server"].string
    val demo get() = dev["demo"].string
    val volume get() = dev["volume"].number

    fun run(i: Intent): Boolean {
        val line = i.getStringExtra("drive") ?: return false
        i.removeExtra("drive")
        val word = line.substringBefore(' ')
        val rest = line.substringAfter(' ', "")
        val r = app.router
        val x = app.player.track
        when (word) {
            "player", "lyrics", "queue" -> { r.sheet = null; r.pane = when (word) { "lyrics" -> PlayerPane.lyrics; "queue" -> PlayerPane.queue; else -> PlayerPane.cover }; r.player = true }
            "about" -> { r.pane = PlayerPane.about; r.player = true }
            "find" -> { r.player = false; r.tab = Tab.search; r.query = rest }
            "sheet" -> r.sheet = when (rest) {
                "devices" -> Sheet.Devices; "wave" -> Sheet.Wave; "playlist" -> Sheet.NewPlaylist; "invite" -> Sheet.Invite; "jam" -> Sheet.Jam; "sleep" -> Sheet.Sleep; "problem" -> Sheet.Problem
                "add" -> x?.let { Sheet.AddToPlaylist(listOf(it)) }; "why" -> x?.let(Sheet::Why); "story" -> x?.let(Sheet::Story); "report" -> x?.let(Sheet::Report); "credits" -> x?.let(Sheet::Credits); "menu" -> x?.let { Sheet.Menu(it, true) }
                else -> null
            }
            "settings" -> { r.player = false; r.stack().let { it.removeRange(1, it.size) }; r.go(Route.Settings(SettingsPage.entries.find { it.name == rest })) }
            "theme" -> Prefs.theme = ThemeChoice.valueOf(rest)
            "update" -> app.updates.force()
            "locale" -> Words.choice = rest.ifEmpty { null }
            // Вход без окна браузера: адрес уходит в журнал, ответ возвращают ссылкой dalywave://auth
            "nobrowser" -> app.browse = { Log.i("DW_URL", it) }
            "slide" -> slides(rest.toInt())
            "link" -> r.sheet = Sheet.Link(rest)
            "call" -> app.core.send(rest.substringBefore(' '), rest.substringAfter(' ', "").ifEmpty { null }?.toByteArray()?.read<JsonElement>() ?: JsonNull)
            "state" -> app.player.now.let { n -> Log.i("DW_STATE", "phase=${app.phase} track=${x?.title} playing=${n.playing} buffering=${n.buffering} pos=${app.player.positionMs()} dur=${app.player.duration} manual=${app.player.queue.manual.size} upcoming=${app.player.queue.upcomingTotal} liked=${x?.let(app.library::isLiked)} online=${app.library.offline.online} offlineFile=${n.file?.offline} shuffle=${n.shuffle} repeat=${n.repeat} server=${app.server.url} toasts=${app.toasts.map { it.key }}") }
            else -> { r.stack().let { it.removeRange(1, it.size) }; r.open(word) }
        }
        return true
    }
}
