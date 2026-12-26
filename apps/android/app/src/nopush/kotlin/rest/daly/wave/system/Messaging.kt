package rest.daly.wave.system

/** Без google-services.json Google-уведомлений нет: приложение собирается и работает без них. */
object Messaging {
    const val available = false
    fun token(got: (String) -> Unit) {}
    fun forget() {}
}
