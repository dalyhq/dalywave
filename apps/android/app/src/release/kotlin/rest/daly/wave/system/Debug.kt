package rest.daly.wave.system

import android.content.Intent

/** Подмены для проверок живут только в отладочной сборке. */
object Debug {
    val token: String? = null
    val server: String? = null
    val demo: String? = null
    val volume: Double? = null
    fun run(i: Intent) = false
}
