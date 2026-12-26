package rest.daly.wave.app

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import rest.daly.wave.api.bool
import rest.daly.wave.api.element
import rest.daly.wave.api.get
import rest.daly.wave.api.json
import rest.daly.wave.api.read
import rest.daly.wave.api.string
import rest.daly.wave.ui.GenreArt
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

enum class ThemeChoice { dark, light, system }
enum class ScrubberKind { wave, line }
enum class ClipStyle { square, wide, backdrop, cinema, off }

/** Настройки этого устройства. То, что следует за человеком, хранит сервер (`AppModel.account`). */
object Prefs {
    lateinit var store: SharedPreferences

    var theme by choice("theme", ThemeChoice.dark, ThemeChoice.entries)
    var scrubber by choice("scrubber", ScrubberKind.wave, ScrubberKind.entries)
    /** Живые обложки и клипы вместо картинки. */
    var motion by flag("motion", true)
    var clip by choice("clip", ClipStyle.square, ClipStyle.entries)
    var motionWifi by flag("motionWifi", false)
    /** Планшет горизонтально: «Сейчас играет» колонкой справа. */
    var sidePlayer by flag("sidePlayer", true)
    /** Медиатека сеткой: на телефоне и на широком экране — отдельно. */
    var grid by flag("library.grid", false)
    var gridWide by flag("library.grid.wide", true)
    /** Плашка для стрима: вид, сторона и размер (параметры ссылки). */
    var overlay by Saved("overlay", { store.getString(it, null) ?: "card left m" }) { k, v: String -> putString(k, v) }
    /** Человек сам выключил уведомления: больше не предлагать. */
    var pushOff by flag("pushOff", false)
    /** Недавние поиски: новые первыми. */
    var searches by Saved("searches", { store.getString(it, null)?.let { s -> (s.toByteArray().read<JsonElement>() as? JsonArray)?.mapNotNull { x -> x.string } } ?: emptyList() }) { k, v: List<String> -> putString(k, element(v).toString()) }
    var genreArt by Saved("search.genreArt", { k -> runCatching { store.getString(k, null)?.toByteArray()?.read<GenreArt>() }.getOrNull() ?: GenreArt() }) { k, v: GenreArt -> putString(k, v.json().toString()) }

    private fun <T : Enum<T>> choice(key: String, default: T, all: List<T>) = Saved(key, { k -> all.firstOrNull { it.name == store.getString(k, null) } ?: default }) { k, v -> putString(k, v.name) }
    private fun flag(key: String, default: Boolean) = Saved(key, { store.getBoolean(it, default) }) { k, v -> putBoolean(k, v) }

    private class Saved<T>(key: String, read: (String) -> T, private val write: SharedPreferences.Editor.(String, T) -> Unit) : ReadWriteProperty<Any?, T> {
        private val name = "dw.$key"
        private val state by lazy { mutableStateOf(read(name)) }
        override fun getValue(thisRef: Any?, property: KProperty<*>) = state.value
        override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) { state.value = value; store.edit { write(name, value) } }
    }

    /** Хранилище WebView прежнего приложения: вид экрана берём сами, остальное разбирает ядро. */
    fun adopt(legacy: Map<String, String>) {
        val p = runCatching { legacy["dw.prefs"]?.toByteArray()?.read<JsonElement>() }.getOrNull()
        p["theme"].string?.let { s -> ThemeChoice.entries.find { it.name == s }?.let { theme = it } }
        p["scrubber"].string?.let { s -> ScrubberKind.entries.find { it.name == s }?.let { scrubber = it } }
        p["clipStyle"].string?.let { s -> ClipStyle.entries.find { it.name == s }?.let { clip = it } }
        p["motion"].bool?.let { motion = it }
        p["motionWifiOnly"].bool?.let { motionWifi = it }
        p["sidePlayer"].bool?.let { sidePlayer = it }
        if (legacy["dw.push.appOff"] in listOf("1", "true")) pushOff = true
        legacy["dw.locale"]?.let { rest.daly.wave.core.Words.choice = it }
        runCatching { legacy["dw.search.history"]?.toByteArray()?.read<JsonArray>()?.mapNotNull { it["title"].string }?.distinct() }.getOrNull()?.let { searches = it }
    }
}
