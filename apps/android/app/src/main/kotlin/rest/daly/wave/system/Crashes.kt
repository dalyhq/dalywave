package rest.daly.wave.system

import android.content.Context
import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import rest.daly.wave.BuildConfig
import rest.daly.wave.api.json
import rest.daly.wave.api.read
import rest.daly.wave.app.AppModel
import rest.daly.wave.core.CoreError
import rest.daly.wave.core.Crash
import java.io.File

/** Сбой записывается на устройстве и уходит своему серверу при следующем запуске — если это включил администратор и не выключил человек. */
object Crashes {
    private lateinit var file: File

    fun watch(context: Context) {
        file = File(context.filesDir, "crash.json")
        val before = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->
            // Приложение и так закрывается: второй сбой здесь только спрятал бы первый
            runCatching { file.writeText(Crash.of(e, About.version, About.system).json().toString()) }
            before?.uncaughtException(t, e)
        }
    }

    suspend fun send(app: AppModel) {
        val me = app.me ?: return
        val crash = withContext(Dispatchers.IO) { runCatching { file.readBytes() }.getOrNull().also { file.delete() } } ?: return
        if (me.errors != true || app.account?.shareProblems == false) return
        val body = runCatching { crash.read<Crash>().json() }.getOrNull() ?: return
        try { app.core.run("POST", "/api/errors", body) } catch (_: CoreError) {}
    }
}

/** Приложение и система — для сообщения о проблеме. */
object About {
    val version = "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})"
    val system = "Android ${Build.VERSION.RELEASE}"
}
