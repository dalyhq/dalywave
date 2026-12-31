package rest.daly.wave.core

import kotlinx.serialization.Serializable

/** Ответ `GET /api/updates/android/universal/{версия}`; 204 — новее нет. */
@Serializable data class NewApp(val version: String, val url: String)

/** Собранное приложение: скачанный файл или то, что уже стоит. `signers` — отпечатки ключей, у файла вместе с прежними. */
data class AppBuild(val id: String, val code: Long, val signers: Set<String>)

/** Что решается об обновлении без Android: у кого спрашивать, когда и годится ли скачанное. */
object Updates {
    private const val EVERY = 6 * 3_600_000L
    /** Сервер проекта. Запасной: домашний сервер может быть старым и об обновлениях с GitHub ещё не знать. */
    const val PROJECT = "https://wave.daly.rest"
    private val VERSION = Regex("""\d{1,6}\.\d{1,3}\.\d{1,3}""")

    /** Сначала свой сервер. */
    fun servers(own: String): List<String> = listOf(own.trimEnd('/'), PROJECT).filter { it.startsWith("http") }.distinct()
    /** Из магазина — обновит магазин. */
    fun fromStore(installer: String?) = installer == "com.android.vending"
    /** Часы перевели назад — прежняя отметка не считается. */
    fun due(last: Long, now: Long) = last <= 0 || now < last || now - last >= EVERY

    /** Номер сборки из версии, как в build.gradle.kts; `null` — не версия. */
    fun code(version: String): Long? = version.takeIf(VERSION::matches)?.split('.')?.map(String::toLong)?.let { (a, b, c) -> a * 1_000_000 + b * 1_000 + c }
    fun newer(a: NewApp, mine: Long) = (code(a.version) ?: 0) > mine

    /** Чем плох скачанный файл: только для журнала. */
    enum class Fault { NotApp, OtherApp, NotNewer, OtherKey }
    fun fault(got: AppBuild?, mine: AppBuild): Fault? = when {
        got == null -> Fault.NotApp
        got.id != mine.id -> Fault.OtherApp
        got.code <= mine.code -> Fault.NotNewer
        mine.signers.isEmpty() || !got.signers.containsAll(mine.signers) -> Fault.OtherKey
        else -> null
    }
}
