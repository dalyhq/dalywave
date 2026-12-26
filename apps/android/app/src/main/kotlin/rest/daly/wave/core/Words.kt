package rest.daly.wave.core

import android.app.LocaleManager
import android.content.Context
import android.content.SharedPreferences
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import rest.daly.wave.api.element
import rest.daly.wave.api.read
import rest.daly.wave.api.string
import java.text.NumberFormat
import java.util.Locale
import kotlin.math.abs

/** Слова приложения — те же файлы, что у сайта (apps/ui/i18n/locales): новый язык появляется сразу везде. */
object Words {
    private lateinit var app: Context
    private lateinit var prefs: SharedPreferences
    private var table by mutableStateOf(emptyMap<String, String>())
    private var fallback = emptyMap<String, String>()
    var code by mutableStateOf("en"); private set
    val locale: Locale get() = Locale.forLanguageTag(code)

    /** Языки, которые есть в приложении: код и своё название. */
    val available by lazy {
        app.assets.list("words").orEmpty().map { it.substringBefore('.') }.sorted()
            .map { c -> Locale.forLanguageTag(c).let { l -> c to l.getDisplayLanguage(l).replaceFirstChar { x -> x.uppercase(l) } } }
    }

    /** Выбор человека; `null` — как в системе. С Android 13 его же показывает система в настройках приложения. */
    private val system get() = if (Build.VERSION.SDK_INT >= 33) app.getSystemService(LocaleManager::class.java) else null
    var choice: String?
        get() = (if (Build.VERSION.SDK_INT >= 33) system?.applicationLocales?.takeIf { !it.isEmpty }?.get(0)?.toLanguageTag() else null) ?: prefs.getString("dw.locale", null)
        set(v) {
            if (Build.VERSION.SDK_INT >= 33) system?.applicationLocales = LocaleList.forLanguageTags(v.orEmpty()) else prefs.edit { putString("dw.locale", v) }
            use(resolve(v))
        }

    fun start(context: Context, prefs: SharedPreferences) {
        app = context
        this.prefs = prefs
        fallback = load("en")
        // Язык прежнего приложения — из его settings.json, один раз. Совпал с системным — дальше решает система
        if (!prefs.getBoolean("legacy.locale", false)) {
            prefs.edit { putBoolean("legacy.locale", true) }
            val was = runCatching { context.dataDir.resolve("settings.json").readBytes().read<JsonObject>()["locale"].string }.getOrNull()
            if (choice == null && was != null && was != resolve(null) && available.any { it.first == was }) choice = was
        }
        use(resolve(choice))
    }
    /** Сменили язык системы. */
    fun refresh() { val c = resolve(choice); if (c != code) use(c) }
    private fun use(c: String) { code = c; table = if (c == "en") fallback else load(c) }

    private fun resolve(choice: String?): String {
        val codes = available.map { it.first }
        // По-русски читают и те, у кого в системе белорусский или казахский
        val close = mapOf("be" to "ru", "kk" to "ru")
        val system = Resources.getSystem().configuration.locales
        for (want in listOfNotNull(choice) + List(system.size()) { system[it].toLanguageTag() }) {
            val short = want.substringBefore('-').substringBefore('_')
            return codes.firstOrNull { it == want || it == short } ?: close[short] ?: continue
        }
        return "en"
    }
    private fun load(code: String): Map<String, String> = buildMap {
        fun walk(v: JsonElement, path: String) {
            when (v) {
                is JsonObject -> v.forEach { (k, x) -> walk(x, if (path.isEmpty()) k else "$path.$k") }
                is JsonArray -> v.forEachIndexed { i, x -> walk(x, "$path.$i") }
                is JsonPrimitive -> put(path, v.content)
            }
        }
        walk(app.assets.open("words/$code.json").use { it.readBytes() }.read(), "")
    }

    fun has(key: String) = key in table || key in fallback
    fun text(key: String, args: Array<out Pair<String, Any?>>): String = args.fold(table[key] ?: fallback[key] ?: key) { s, (k, v) -> s.replace("{$k}", v.toString()) }

    /** Форма для числа: «трек | трека | треков». */
    fun plural(key: String, n: Int, args: Array<out Pair<String, Any?>>): String {
        val forms = text(key, arrayOf("n" to number(n), *args)).split(" | ")
        return forms[form(abs(n), forms.size, code == "ru" || code == "uk").coerceAtMost(forms.size - 1)]
    }
    fun form(n: Int, count: Int, slavic: Boolean): Int {
        if (!slavic || count < 3) return if (n == 1) 0 else 1
        val ten = n % 10
        val hundred = n % 100
        return if (ten == 1 && hundred != 11) 0 else if (ten in 2..4 && hundred !in 12..14) 1 else 2
    }
    fun number(n: Number): String = NumberFormat.getInstance(locale).format(n)

    /** Подписи, которые нужны ядру: имена миксов и волны переводит оно. */
    val forCore: JsonElement get() = element(
        mapOf("wave" to t("wave.title"), "suggested" to t("player.suggested"), "appName" to "DalyWave") +
            if (code == "ru") emptyMap() else (fallback + table).filterKeys { it.startsWith(MIX) }.mapKeys { "mix." + it.key.removePrefix(MIX) },
    )
    private const val MIX = "utils.mixTitles."
}

fun t(key: String, vararg args: Pair<String, Any?>): String = Words.text(key, args)
fun t(key: String, n: Int, vararg args: Pair<String, Any?>): String = Words.plural(key, n, args)
