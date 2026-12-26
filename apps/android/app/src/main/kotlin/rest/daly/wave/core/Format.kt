package rest.daly.wave.core

import rest.daly.wave.api.Track
import java.text.NumberFormat
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlin.math.max

object Format {
    /** 3:07, 1:02:07 */
    fun clock(ms: Int): String = max(0, ms / 1000).let { s -> if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60) }
    /** 1 ч 12 мин */
    fun length(ms: Int): String = max(1, ms / 60000).let { m -> if (m >= 60) t("format.duration.hours", "h" to m / 60, "m" to m % 60) else t("format.duration.minutes", "m" to m) }
    fun count(n: Int, noun: String) = "${Words.number(n)} ${t("format.noun.$noun", n)}"

    fun date(iso: String): ZonedDateTime? = runCatching { OffsetDateTime.parse(iso).atZoneSameInstant(ZoneId.systemDefault()) }
        .recoverCatching { LocalDate.parse(iso.take(10)).atStartOfDay(ZoneId.systemDefault()) }.getOrNull()
    /** «только что», «5 мин назад», «вчера», «3 марта» */
    fun ago(iso: String): String {
        val d = date(iso) ?: return ""
        val m = ((Instant.now().epochSecond - d.toEpochSecond()) / 60).toInt()
        val today = LocalDate.now()
        return when {
            m < 1 -> t("format.relative.justNow")
            m < 60 -> t("format.relative.minutes", "n" to m)
            d.toLocalDate() == today -> t("format.relative.hours", "n" to m / 60)
            d.toLocalDate() == today.minusDays(1) -> t("format.relative.yesterday")
            else -> day(d.toLocalDate())
        }
    }
    fun day(d: LocalDate) = t(if (d.year == LocalDate.now().year) "format.date.dayMonth" else "format.date.dayMonthYear", "d" to d.dayOfMonth, "month" to t("format.monthLong.${d.monthValue - 1}"), "y" to d.year)
    fun bytes(n: Long): String {
        var v = n.toDouble()
        var i = 0
        while (v >= 1024 && i < 4) { v /= 1024; i++ }
        val digits = if (v < 10 && i > 1) 1 else 0
        return "${NumberFormat.getInstance(Words.locale).apply { minimumFractionDigits = digits; maximumFractionDigits = digits }.format(v)} ${t("format.bytes.$i")}"
    }
}

/** Исполнители одной строкой. */
val Track.artistLine get() = artists.joinToString { it.name }
val Track.fullTitle get() = if (version.isEmpty()) title else "$title $version"
